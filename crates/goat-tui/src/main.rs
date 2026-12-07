//! goat-tui — text-mode renderer for the GOAT simulation.
//!
//! Structure: read state → render → read input → build intent → call reduce().
//! Zero simulation logic, zero randomness, zero game rules here.

use std::cmp::Reverse;
use std::io::{self, BufRead, Write};

use goat_core::{
    attrs::{
        AttrId, ATTR_NAMES, DEFENDING_ATTRS, DRIBBLING_ATTRS, PACE_ATTRS, PASSING_ATTRS,
        PHYSICAL_ATTRS, SHOOTING_ATTRS,
    },
    calendar_loop::{
        CONTINENTAL_CHAMPIONSHIP_COMPETITION_ID, CONTINENTAL_TIER1_COMPETITION_ID,
        CONTINENTAL_TIER2_COMPETITION_ID, CONTINENTAL_TIER3_COMPETITION_ID,
        DOMESTIC_CUP_COMPETITION_ID, LEAGUE_COMPETITION_ID, WORLD_CUP_COMPETITION_ID,
    },
    derive::{derive_attrs, ovr, role_rating},
    generation::{generate_player, CreationChoices},
    player::PlayerView,
    positions::PrimaryPosition,
    roles::RoleId,
    state::{reduce, should_retire, Intent, WorldState},
    week::{DevelopmentEvent, Intensity, Routine},
};
use goat_fixed::Fixed;
use goat_match::{
    beats::ScoreEvent,
    discipline::RefPersonality,
    sim::{
        advance_beat, auto_play_match_unified, is_clutch, is_decisive, start_match_unified,
        ActiveMatchState, BeatLibrary, MatchResult, MatchSetup,
    },
};
use goat_meta::{
    all_rankings, compute_axes, compute_golden_boot, compute_player_of_year, compute_reputation,
    pundit_comment, update_club_fan_rep, update_sporting_rep, LegacyEvidence, PunditContext,
    AXIS_NAMES, PUNDITS, SCHOOLS,
};
use goat_rng::{GoatRng, RngSource};
use goat_save::save::{
    from_world_state_with_session, list_slots, load_from_file, save_to_file, session_from_save,
    slot_path, to_world_state, SaveSlotSummary,
};
use goat_traits::PlayerTraits;
use goat_world::{
    continental::ContinentalTier,
    domestic_cup::break_tie,
    fixture_for_round, format_week_header,
    national_tournament::national_team_strength,
    population::Population,
    promotion::{
        apply_season_end_for_nation, overlay_nation_membership, sim_league_season_with_scores,
        PromoRelegationEvent, TransitionType,
    },
    round_fixtures, round_to_week, sim_team_match_shared,
    world::{NationId, WorldGenesis},
    Table, CLUBS_PER_DIV, NUM_NATIONS, PRE_SEASON_WEEKS, ROUNDS_PER_SEASON, TIERS_PER_NATION,
};

#[path = "orbit_fixtures.rs"]
mod orbit_fixtures;
use orbit_fixtures::build_season_orbit_fixtures;

#[path = "cup_dispatch.rs"]
mod cup_dispatch;
use cup_dispatch::cup_fixture_due;

#[path = "continental_dispatch.rs"]
mod continental_dispatch;
use continental_dispatch::{qualified_tier, ContinentalPhase, ContinentalRun};

#[path = "national_dispatch.rs"]
mod national_dispatch;
use national_dispatch::{QualifyingCampaign, TournamentKind, TournamentPhase, TournamentRun};

const SAVE_DIR: &str = "saves";
const BEATS_JSON: &str = include_str!("../../../beats.json");
const NUM_SLOTS: u8 = 9;

mod career_trial;
mod match_trial;

/// `MatchSetup::opp_name` is `&'static str`, but generated club names are
/// owned `String`s. Leak one copy per match — bounded by matches played in a
/// session, so the cost is a few KB over a whole career.
fn static_name(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// Position-family encoding (0=Defender, 1=Midfielder, 2=Forward) for the
/// population/selection columns, from the persisted `PrimaryPosition as u8`.
fn pc_position_family(pc_position: u8) -> u8 {
    use goat_core::roles::PositionFamily;
    match PrimaryPosition::from_u8(pc_position)
        .unwrap_or(PrimaryPosition::ST)
        .family()
    {
        PositionFamily::Defender => 0,
        PositionFamily::Midfielder => 1,
        PositionFamily::Forward => 2,
    }
}

fn main() {
    // RAM-only trials must exit before opening the career save directory.
    let mut args = std::env::args().skip(1);
    match args.next().as_deref() {
        Some("--match-trial") => {
            if let Err(error) = match_trial::run(args) {
                eprintln!("{error}");
                std::process::exit(2);
            }
            return;
        }
        Some("--promise-trial") => {
            career_trial::run();
            return;
        }
        _ => {}
    }
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut out = io::BufWriter::new(stdout.lock());
    let mut lines = stdin.lock().lines();

    std::fs::create_dir_all(SAVE_DIR).ok();

    let beats_json =
        std::fs::read_to_string("beats.json").unwrap_or_else(|_| BEATS_JSON.to_string());
    let beat_lib = match BeatLibrary::load(&beats_json) {
        Ok(lib) => lib,
        Err(e) => {
            eprintln!("Failed to load beat library: {e}");
            std::process::exit(1);
        }
    };

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(out, "║         BECOME THE GOAT — v0.3 (TUI)        ║").unwrap();
    writeln!(out, "╚══════════════════════════════════════════════╝\n").unwrap();

    loop {
        writeln!(out, "  [N] New game   [L] Load   [Q] Quit").unwrap();
        write!(out, "  > ").unwrap();
        out.flush().unwrap();

        match lines.next() {
            Some(Ok(l)) => match l.trim().to_ascii_uppercase().as_str() {
                "Q" | "QUIT" => break,
                "N" | "NEW" => run_new_game(&mut lines, &mut out, &beat_lib),
                "L" | "LOAD" => {
                    let slots = list_slots(SAVE_DIR, NUM_SLOTS);
                    render_slot_picker(&mut out, &slots);
                    match prompt_slot_choice(&mut lines, &mut out) {
                        Some(slot) => {
                            if !slots[(slot - 1) as usize].occupied {
                                writeln!(out, "  Slot {slot} is empty.").unwrap();
                            } else {
                                match load_from_file(slot_path(SAVE_DIR, slot)) {
                                    Ok(data) => {
                                        writeln!(out, "  Save loaded.").unwrap();
                                        let mut world = WorldGenesis::generate(data.world_seed);
                                        let mut state = to_world_state(&data, &world);
                                        // A3.3: restore the promotion-advanced
                                        // membership — the save's pc_nation_membership
                                        // overlays genesis-static league composition
                                        // (empty for pre-v18 saves = static already).
                                        let loaded_nation =
                                            world.leagues[state.pc_div_idx as usize].nation;
                                        overlay_nation_membership(
                                            &mut world,
                                            loaded_nation,
                                            &state.pc_nation_membership,
                                        );
                                        // pc_season_fixtures is "generated but
                                        // consistent" (like WorldGenesis itself) — not
                                        // persisted in the save, rebuilt here from the
                                        // loaded world_seed/season/club/division.
                                        if !state.dated_calendar {
                                            state.pc_season_fixtures = build_career_fixtures(
                                                &state,
                                                state.world_seed,
                                                state.season_number,
                                                state.pc_div_idx as usize,
                                                &world.leagues[state.pc_div_idx as usize].clubs,
                                                state.pc_club_idx as usize,
                                            );
                                        }
                                        let simulation_session = session_from_save(&data, &state);
                                        drop(data);
                                        run_game_loop(
                                            &mut lines,
                                            &mut out,
                                            state,
                                            &beat_lib,
                                            PlayerTraits::default(),
                                            world,
                                            simulation_session,
                                        );
                                    }
                                    Err(e) => writeln!(out, "  Load failed: {e}").unwrap(),
                                }
                            }
                        }
                        None => writeln!(out, "  Load cancelled.").unwrap(),
                    }
                }
                _ => writeln!(out, "  Unknown command.").unwrap(),
            },
            _ => break,
        }
    }
    writeln!(out, "Goodbye.").unwrap();
}

// ── New game flow ─────────────────────────────────────────────────────────────

fn run_new_game(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    beat_lib: &BeatLibrary,
) {
    writeln!(out, "\n--- CREATE YOUR PLAYER ---").unwrap();
    let name = {
        let s = prompt_or_exit(lines, out, "Player name");
        if s.trim().is_empty() {
            "Unnamed Legend".to_string()
        } else {
            s
        }
    };

    writeln!(out, "\nPick a position:").unwrap();
    for (i, p) in PrimaryPosition::ALL.iter().enumerate() {
        writeln!(out, "  {}. {}", i + 1, p.name()).unwrap();
    }
    let primary_position = loop {
        let s = prompt_or_exit(
            lines,
            out,
            &format!("Choice [1-{}]", PrimaryPosition::ALL.len()),
        );
        if let Ok(n) = s.trim().parse::<usize>() {
            if (1..=PrimaryPosition::ALL.len()).contains(&n) {
                break PrimaryPosition::ALL[n - 1];
            }
        }
        writeln!(
            out,
            "  Please enter a number between 1 and {}.",
            PrimaryPosition::ALL.len()
        )
        .unwrap();
    };

    // The seed must be picked before nation/club selection: club/nation identity is
    // generated from `world_seed` (Design round 2, Doc A), so the world has to exist
    // before the player can browse it.
    let seed = loop {
        let s = prompt_or_exit(lines, out, "Seed (Enter = random)");
        if s.trim().is_empty() {
            use std::time::{SystemTime, UNIX_EPOCH};
            break SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(12345);
        }
        if let Ok(n) = s.trim().parse::<u64>() {
            break n;
        }
        writeln!(out, "  Enter a number or press Enter.").unwrap();
    };

    let world = WorldGenesis::generate(seed);

    // Pick nation
    writeln!(out, "\nPick a nation:").unwrap();
    for (i, n) in world.nations.iter().enumerate() {
        writeln!(out, "  {:2}. {:<16} (stature {})", i + 1, n.name, n.stature).unwrap();
    }
    let nation_idx: usize = loop {
        let s = prompt_or_exit(lines, out, &format!("Choice [1-{NUM_NATIONS}]"));
        if let Ok(n) = s.trim().parse::<usize>() {
            if (1..=NUM_NATIONS).contains(&n) {
                break n - 1;
            }
        }
        writeln!(out, "  Please enter a number between 1 and {NUM_NATIONS}.").unwrap();
    };

    // Pick tier (every nation has TIERS_PER_NATION tiers this round — uniform pyramids).
    writeln!(out, "\nPick a division:").unwrap();
    for tier_idx in 0..TIERS_PER_NATION {
        let league_id = nation_idx * TIERS_PER_NATION + tier_idx;
        writeln!(out, "  {}. {}", tier_idx + 1, world.leagues[league_id].name).unwrap();
    }
    let div_idx: usize = loop {
        let s = prompt_or_exit(lines, out, &format!("Choice [1-{TIERS_PER_NATION}]"));
        if let Ok(n) = s.trim().parse::<usize>() {
            if (1..=TIERS_PER_NATION).contains(&n) {
                break nation_idx * TIERS_PER_NATION + (n - 1);
            }
        }
        writeln!(
            out,
            "  Please enter a number between 1 and {TIERS_PER_NATION}."
        )
        .unwrap();
    };

    // Pick club from that division
    writeln!(out, "\nPick a club:").unwrap();
    let div_club_ids = world.leagues[div_idx].clubs.clone();
    for (i, &cid) in div_club_ids.iter().enumerate() {
        let club = &world.clubs[cid];
        let stars = "*".repeat(((club.strength as usize).div_ceil(20)).clamp(1, 5));
        writeln!(out, "  {:2}. {:<22} {}", i + 1, club.name, stars).unwrap();
    }
    let club_pos: usize = loop {
        let s = prompt_or_exit(lines, out, &format!("Choice [1-{}]", CLUBS_PER_DIV));
        if let Ok(n) = s.trim().parse::<usize>() {
            if (1..=CLUBS_PER_DIV).contains(&n) {
                break n - 1;
            }
        }
        writeln!(out, "  Invalid choice.").unwrap();
    };
    let club_id = div_club_ids[club_pos];

    // Phase B: optional academy (U21) start — default is a straight first-team
    // debut (design B.3).
    writeln!(
        out,
        "\nStart in {}'s academy (U21)? Break through to the first team by performing. [y/N]",
        world.clubs[club_id].name
    )
    .unwrap();
    let academy = matches!(
        prompt_or_exit(lines, out, ">")
            .trim()
            .to_ascii_lowercase()
            .as_str(),
        "y" | "yes"
    );

    let nationality = world.nation_name(world.clubs[club_id].nation).to_string();
    let club_name = world.clubs[club_id].name.clone();
    let choices = CreationChoices {
        name,
        primary_position,
        primary_role: None,
        nationality: nationality.clone(),
        club: club_name,
    };

    let mut effective_seed = seed;
    loop {
        // Re-roll regenerates the *player* from a new identity seed but keeps the
        // already-chosen world/nation/club (the world itself only ever regenerates
        // from `world_seed`, which the player picked above and does not re-roll).
        let player = generate_player(effective_seed, &choices);
        // Lifestyle is not yet determined at creation time (every career starts
        // Balanced) — pass the default tier for the preview sheet.
        render_player_sheet(out, &player, &choices, effective_seed, 1);
        writeln!(out, "\n  [S] Start game   [R] Re-roll   [Q] Back").unwrap();
        write!(out, "  > ").unwrap();
        out.flush().unwrap();

        match lines.next() {
            Some(Ok(l)) => match l.trim().to_ascii_uppercase().as_str() {
                "S" | "START" => {
                    // Lifestyle is no longer picked here (bible §8.6) — it emerges over
                    // the career from training intensity, dev investment and sponsor
                    // choices. Every career starts Balanced (score 0).
                    let mut state = WorldState::new();
                    state = reduce(
                        state,
                        Intent::CreatePlayer {
                            seed: effective_seed,
                            choices,
                        },
                        &mut GoatRng::new(0),
                    );
                    state = reduce(
                        state,
                        Intent::InitWorld {
                            // The *world's* seed — must stay `seed` (what `world` was
                            // generated from above), not `effective_seed` (which a re-roll
                            // may have changed): the world was already displayed/chosen
                            // from `seed`, so persisting anything else would regenerate a
                            // different world on next load.
                            world_seed: seed,
                            pc_club_idx: club_id as u16,
                            pc_div_idx: div_idx as u8,
                            facilities_mult: world.clubs[club_id].facilities_mult(),
                            staff_mods: goat_world::staff::club_staff_mods(
                                world.clubs[club_id].strength,
                            ),
                            initial_table: Box::new([0u32; 100]),
                        },
                        &mut GoatRng::new(0),
                    );
                    state.pc_in_academy = academy;

                    // PA2 M1.5: derive the club's manager and set the
                    // trust/favor baseline for the PC's arrival.
                    {
                        let mgr = goat_world::manager::manager_for_club(
                            seed,
                            club_id,
                            world.clubs[club_id].nation as u8,
                        );
                        let pc_age = state
                            .players
                            .snapshot(state.pc_player_id.unwrap())
                            .age_weeks
                            / 52;
                        let (trust, favor) =
                            manager_relation_base(&mgr, &state, &nationality, pc_age);
                        state = reduce(
                            state,
                            Intent::SetManagerRelation { trust, favor },
                            &mut GoatRng::new(0),
                        );
                        writeln!(
                            out,
                            "  Manager: {} ({}) — trust {}, favor {}",
                            mgr.name,
                            mgr.personality.name(),
                            state.pc_manager_trust,
                            state.pc_manager_favor
                        )
                        .unwrap();
                    }

                    // Seed peer cohort (Phase 9).
                    let peers = build_peer_cohort(effective_seed, &world, div_idx);
                    state = reduce(state, Intent::InitPeers { peers }, &mut GoatRng::new(0));

                    // Roll hidden trait ceilings from creation seed (§A.3 aptitude).
                    // XOR with a domain tag so trait rolls don't alias attribute rolls.
                    let pc_traits = PlayerTraits::roll_from_seed(
                        effective_seed,
                        &mut GoatRng::new(effective_seed ^ 0x7261_6974_0000_0001),
                    );

                    if !std::env::args().any(|a| a == "--legacy-calendar") {
                        state = reduce(
                            state,
                            Intent::EnableDatedCalendar {
                                base_year: current_year(),
                            },
                            &mut GoatRng::new(0),
                        );
                        state = reduce(state, Intent::EnableRealisticNpc, &mut GoatRng::new(0));
                    }
                    let fixtures = build_career_fixtures(
                        &state,
                        seed,
                        1,
                        div_idx,
                        &world.leagues[div_idx].clubs,
                        club_id,
                    );
                    state = reduce(
                        state,
                        Intent::StartSeason { fixtures },
                        &mut GoatRng::new(0),
                    );
                    if std::env::args().any(|a| a == "--dated-competitions") {
                        state =
                            reduce(state, Intent::EnableDatedCompetitions, &mut GoatRng::new(0));
                    }
                    // Career epoch: the real-world year, read from wall-clock HERE
                    // (renderer layer) exactly once at new-game — never inside the
                    // core (§9 determinism). Persisted in the save (v19+).
                    if !state.dated_calendar {
                        state.career_base_year = current_year();
                    }
                    run_game_loop(
                        lines,
                        out,
                        state,
                        beat_lib,
                        pc_traits,
                        world,
                        goat_world::session::SimulationSession::new(),
                    );
                    return;
                }
                "R" | "REROLL" | "RE-ROLL" => {
                    let mut rng = GoatRng::new(effective_seed);
                    effective_seed = rng.next_u64();
                }
                "Q" | "QUIT" => return,
                // Only an explicit Q/QUIT discards the in-progress character — a
                // blank Enter or any other stray input reprompts instead of
                // silently dropping back to the title screen.
                _ => writeln!(out, "  Please choose S, R, or Q.").unwrap(),
            },
            _ => return,
        }
    }
}

/// The current grid week of the season, derived from the PC's age: the
/// `StartSeason` back-fill pins age to START_AGE + (N−1)·52 at every season
/// start, and every in-season week ticks exactly one age-week, so the
/// difference IS the current grid week — pre-season weeks included.
fn build_career_fixtures(
    state: &WorldState,
    seed: u64,
    season: u32,
    league: usize,
    clubs: &[usize],
    pc: usize,
) -> Vec<goat_calendar::Fixture> {
    if state.dated_calendar {
        orbit_fixtures::build_season_orbit_fixtures_dated(
            seed,
            state.career_base_year,
            season,
            league,
            clubs,
            pc,
        )
    } else {
        build_season_orbit_fixtures(seed, season, league, clubs, pc)
    }
}
fn training_intent(state: &WorldState, n: u32, gated: bool) -> Intent {
    if state.dated_calendar {
        let target = state.pc_epoch_day.saturating_add(n.saturating_mul(7));
        let limit = state
            .next_dated_fixture()
            .map(|(_, f)| f.scheduled_day)
            .or_else(|| {
                state
                    .chronology()
                    .map(|c| c.frame(state.season_number).end_day)
            });
        Intent::AdvanceToDate {
            epoch_day: limit.map_or(state.pc_epoch_day, |day| {
                target.min(day.max(state.pc_epoch_day))
            }),
            train: true,
        }
    } else if gated {
        Intent::AdvanceWeek
    } else {
        Intent::AdvanceWeeks { n }
    }
}

fn season_week(state: &WorldState) -> u32 {
    if let Some(c) = state.chronology() {
        return state
            .pc_epoch_day
            .saturating_sub(c.frame(state.season_number).preparation_start)
            / 7;
    }
    match state.pc_player_id {
        Some(id) => {
            let start = goat_core::tuning::START_AGE_WEEKS + (state.season_number - 1) * 52;
            state.players.get_age_weeks(id).saturating_sub(start)
        }
        None => 0,
    }
}

/// True during the 7-week pre-season lead (before the first league round's week).
fn in_pre_season(state: &WorldState) -> bool {
    if state.dated_calendar {
        return state.season_number > 0
            && state.season_round == 0
            && state
                .next_dated_fixture()
                .is_some_and(|(_, f)| state.pc_epoch_day < f.scheduled_day);
    }
    state.season_number > 0
        && state.season_round == 0
        && season_week(state) < PRE_SEASON_WEEKS as u32
}

/// A pre-season friendly: an ad-hoc beat match against a deterministic
/// same-nation opponent (the same-table-slot club of a sibling tier, rotating
/// by week). NOT a calendar fixture — no `Fixture` entity, nothing scheduled —
/// and by design it never touches the league table, season stats, or
/// discipline: only development flows through `ApplyMatchResult`
/// (familiarity XP + energy cost), exactly like a played league match.
fn run_friendly(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    play_interactive: bool,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    world: &WorldGenesis,
) -> WorldState {
    let _pc_id = state.pc_player_id.unwrap();
    let pc_club_id = state.pc_club_idx as usize;
    let week = season_week(&state);

    let pc_league_id = state.pc_div_idx as usize;
    let nation = world.leagues[pc_league_id].nation;
    let mut tiers: Vec<usize> = world
        .leagues
        .iter()
        .filter(|l| l.nation == nation)
        .map(|l| l.id)
        .collect();
    tiers.sort_by_key(|&id| world.leagues[id].tier as usize);
    let pos = tiers.iter().position(|&id| id == pc_league_id).unwrap_or(0);
    let sibling_tiers: Vec<usize> = (0..tiers.len()).filter(|&i| i != pos).collect();
    let opp_league = tiers[sibling_tiers[week as usize % sibling_tiers.len()]];
    let slot = world.club_league_pos(pc_club_id);
    let opp_id = world.leagues[opp_league].clubs[slot % CLUBS_PER_DIV];
    let opp = &world.clubs[opp_id];

    writeln!(
        out,
        "\n--- FRIENDLY (pre-season) · {} vs {} ---",
        state.pc_club, opp.name
    )
    .unwrap();

    let view = state.pc_display_view();
    let match_seed =
        state.world_seed ^ ((state.season_number as u64) << 32) ^ (week as u64) ^ 0xF21E_5A17;
    let mut match_rng = GoatRng::new(match_seed);
    let ref_personality = {
        let mut rp_rng = GoatRng::new(match_seed ^ 0xBADCAFE);
        RefPersonality::from_rng(&mut rp_rng)
    };
    let own_str = world.clubs[pc_club_id].strength;
    let make_setup = |view: &goat_core::player::PlayerView| MatchSetup {
        player_role: PrimaryPosition::from_u8(state.pc_position)
            .unwrap_or(PrimaryPosition::ST)
            .default_role(),
        player_attrs: view.current,
        player_familiarity: view.familiarity,
        own_profile: goat_core::tactical::TacticalProfile::derive(
            own_str,
            pc_club_id as u32,
            state.world_seed,
        ),
        opp_profile: goat_core::tactical::TacticalProfile::derive(
            opp.strength,
            opp_id as u32,
            state.world_seed,
        ),
        opp_name: static_name(&opp.name),
        form: state.pc_form,
        player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
            .to_int()
            .clamp(1, 99) as u8,
        ref_personality,
        dirty_rep: state.pc_discipline_rep,
        player_traits: pc_traits,
        staff_mods: state.pc_staff_mods,
        // Friendlies: synthetic sheets (no real-squad stakes in pre-season).
        own_squad: goat_match::squad::SquadSheet::stub(
            own_str,
            match_seed ^ 0x5A06_0001,
            (4, 3, 3),
        ),
        opp_squad: goat_match::squad::SquadSheet::stub(
            opp.strength,
            match_seed ^ 0x5A06_0002,
            (4, 3, 3),
        ),
        sub_context: None,
    };

    let result = if play_interactive {
        let mut ms = start_match_unified(beat_lib, make_setup(&view), &mut match_rng);
        while !ms.is_complete {
            render_beat(out, &ms);
            if ms.final_result.is_some() {
                break;
            }
            let choice_idx = read_choice(
                lines,
                out,
                ms.current_beat().map(|b| b.choices.len()).unwrap_or(1),
            );
            ms = advance_beat(ms, choice_idx, beat_lib, &mut match_rng);
            if let Some(moment) = ms.moments.last() {
                writeln!(out, " {}′ {}", moment.minute, moment.outcome_text).unwrap();
            }
        }
        ms.final_result.unwrap_or_else(|| {
            auto_play_match_unified(beat_lib, make_setup(&view), &mut GoatRng::new(match_seed))
        })
    } else {
        auto_play_match_unified(beat_lib, make_setup(&view), &mut match_rng)
    };

    render_match_result(out, &result, &opp.name);
    if result.red_card || result.yellow_cards > 0 {
        writeln!(
            out,
            "  (cards in a friendly don't count toward suspensions)"
        )
        .unwrap();
    }

    // Development only: familiarity XP + energy cost. No ApplyRoundResult (no
    // table/stats), no ApplyCardResult (no suspensions from a friendly).
    state = reduce(
        state,
        Intent::ApplyMatchResult {
            familiarity_xp: result.familiarity_xp,
            energy_cost: Fixed::from_int(25),
            injury_weeks: None,
        },
        &mut GoatRng::new(0),
    );
    state
}

// ── Main game loop ────────────────────────────────────────────────────────────

/// A3.3: resolve promotion/relegation for the PC's nation at a season boundary.
/// The PC's league uses the REAL played table (`state.table_raw`); the nation's
/// two sibling leagues are batch-simmed from static club strengths. Mutates the
/// session `world`'s league membership, persists the flattened membership into
/// `state.pc_nation_membership`, and updates `state.pc_div_idx` if the PC's club
/// moved tiers. Returns the events (for display).
fn resolve_pc_nation_promotion(
    world: &mut WorldGenesis,
    state: &mut WorldState,
    season: u32,
    simulation_session: &mut goat_world::session::SimulationSession,
) -> Vec<PromoRelegationEvent> {
    if state.dated_calendar {
        let nation = world.leagues[state.pc_div_idx as usize].nation;
        let Some(close) = simulation_session.finish_deep_season(state) else {
            return Vec::new();
        };
        for (league, clubs) in world.leagues.iter_mut().zip(close.membership) {
            league.clubs = clubs;
        }
        state.pc_nation_membership = world
            .leagues
            .iter()
            .filter(|l| l.nation == nation)
            .flat_map(|l| l.clubs.iter().map(|&id| id as u32))
            .collect();
        if let Some(league) = world
            .leagues
            .iter()
            .find(|l| l.clubs.contains(&(state.pc_club_idx as usize)))
        {
            state.pc_div_idx = league.id as u8;
        }
        return close
            .events
            .into_iter()
            .filter(|e| world.leagues[e.from_league].nation == nation)
            .collect();
    }
    let pc_league_id = state.pc_div_idx as usize;
    let nation = world.leagues[pc_league_id].nation;
    let mut nation_leagues: Vec<usize> = world
        .leagues
        .iter()
        .filter(|l| l.nation == nation)
        .map(|l| l.id)
        .collect();
    nation_leagues.sort_by_key(|&id| world.leagues[id].tier as usize);

    // Tables for the nation's leagues: real for the PC's, batch-simmed for the
    // two siblings. Other entries are placeholders — apply_season_end_for_nation
    // never reads outside the nation.
    let mut tables: Vec<Table> = world.leagues.iter().map(|l| Table::new(&l.clubs)).collect();
    for &id in &nation_leagues {
        tables[id] = if id == pc_league_id {
            Table::from_raw(&state.table_raw, &world.leagues[id].clubs)
        } else {
            sim_league_season_with_scores(
                world,
                id,
                &world.leagues[id].clubs,
                state.world_seed,
                season,
                &state.deep_results,
            )
        };
    }

    let mut membership = world.static_league_clubs();
    let events = apply_season_end_for_nation(world, &mut membership, nation, season, &tables);

    // Write back: overlay the nation's leagues in the session world, persist the
    // flattened membership, and re-resolve the PC's own league assignment.
    for &id in &nation_leagues {
        world.leagues[id].clubs = membership[id].clone();
    }
    state.pc_nation_membership = nation_leagues
        .iter()
        .flat_map(|&id| membership[id].iter().map(|&c| c as u32))
        .collect();
    state.pc_div_idx = world.club_league(state.pc_club_idx as usize) as u8;

    events
}

fn run_game_loop(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    mut world: WorldGenesis,
    mut simulation_session: goat_world::session::SimulationSession,
) {
    if state.competition_calendar.is_some() {
        run_dated_competition_loop(
            lines,
            out,
            state,
            beat_lib,
            pc_traits,
            world,
            simulation_session,
        );
        return;
    }
    // Season number for which the season-end pipeline (wage collection, awards,
    // legacy accrual, peer batch-tick, transfer window, contract renewal, retirement
    // suggestion) has already run. The end-of-season gate below re-enters every loop
    // iteration while `season_round` stays at the cap (e.g. after a `G` Legacy view,
    // which must be a read-only side trip) — this guard keeps the pipeline itself to
    // exactly one run per season boundary while still letting the post-pipeline menu
    // (and read-only views from it) redisplay freely.
    let mut season_end_done_for = state.pc_season_banked.then_some(state.season_number);
    // Session-local: whether the PC's club is still alive in this season's domestic
    // cup run (Design round 4, Slice 5's playable-gate dispatcher — see
    // `cup_dispatch.rs`'s doc comment for why this is deliberately not persisted in
    // `WorldState`/the save format).
    let mut pc_cup_alive = true;
    // Session-local: the PC's continental campaign, if their club qualified for one
    // this season (Design round 4, Slice 5 follow-up — see `continental_dispatch.rs`'s
    // doc comment for why this mirrors `cup_dispatch.rs`'s not-persisted rationale).
    // `None` until qualification is checked at the first season boundary (season 1 has
    // no prior season to qualify from), and again whenever the current run finishes.
    let mut pc_continental: Option<ContinentalRun> = None;
    // Session-local: the PC's national-team tournament cycle for the current season,
    // if it's a World Cup / continental-championship year (Design round 4, Slice 5
    // follow-up — see `national_dispatch.rs`'s doc comment). Both fields are reset to
    // `None` at every `StartSeason` boundary; `qualifying` is populated at that
    // season's own `InternationalBreak` flashpoint, `tournament` only if `qualifying`
    // concludes with the PC's nation in the top 2 of its group.
    let mut pc_qualifying: Option<QualifyingCampaign> = None;
    let mut pc_tournament: Option<TournamentRun> = None;

    loop {
        state = simulation_session.advance_deep(state, &world);
        let _pc_id = match state.pc_player_id {
            Some(id) => id,
            None => return,
        };

        // Retirement screen (Phase 10).
        if state.pc_retired {
            let view = state.pc_display_view();
            render_retirement_screen(out, &state, &view);
            return;
        }

        // Phase 10: hard retirement enforcement. `should_retire` already encodes the
        // full rule (bible §8.6) — nobody plays past RETIRE_AGE_HARD, full stop,
        // regardless of form. This is unconditional (no [C] to continue), unlike the
        // softer low-form suggestion further below, which still lets the player choose.
        if should_retire(&state) {
            state = reduce(state, Intent::Retire, &mut GoatRng::new(0));
            continue;
        }

        // End-of-season gate
        if state.season_number > 0 && state.season_round >= ROUNDS_PER_SEASON as u32 {
            // Run the season-end pipeline itself at most once per season boundary —
            // re-entering this branch (e.g. via a `G` Legacy read from the menu below)
            // must not re-collect wages, re-roll transfer/contract offers, or
            // double-credit career legacy stats.
            if season_end_done_for != Some(state.season_number) {
                if let Some(c) = state.chronology() {
                    let target = c.frame(state.season_number).next_preparation_start;
                    state = reduce(
                        state,
                        Intent::AdvanceToDate {
                            epoch_day: target,
                            train: false,
                        },
                        &mut GoatRng::new(0),
                    );
                }
                state = simulation_session.advance_deep(state, &world);
                let view = state.pc_display_view();
                render_season_review(out, &state, &view, &world);

                // Collect annual wage.
                state = reduce(state, Intent::CollectWage, &mut GoatRng::new(0));

                // Awards night + pundit reactions + legacy update.
                state = run_awards_and_pundits(out, state, &view, &world);

                // Phase 9: batch-tick peers and check rival crystallisation.
                let season = state.season_number;
                state = reduce(
                    state,
                    Intent::BatchTickPeers { season },
                    &mut GoatRng::new(0),
                );
                if season >= 5 && state.pc_rival_idx.is_none() {
                    if let Some(rival_idx) = find_rival_candidate(&state) {
                        writeln!(out, "\n  *** RIVALRY CRYSTALLISES ***").unwrap();
                        writeln!(
                            out,
                            "  The media has finally named your generation's great debate: {} vs {}.",
                            view.name, state.pc_peers[rival_idx].name
                        )
                        .unwrap();
                        state = reduce(
                            state,
                            Intent::DeclareRival {
                                peer_idx: rival_idx,
                                season,
                            },
                            &mut GoatRng::new(0),
                        );
                    }
                }

                // Phase 8: transfer window and contract renewal.
                state = run_transfer_window(lines, out, state, &view, &world);
                if state.pc_contract_seasons_left == 0 {
                    state = run_contract_negotiation(lines, out, state, &view);
                }

                // Phase 10: auto-retirement suggestion.
                let view2 = state.pc_display_view();
                let age_years = view2.age_weeks / 52;
                if age_years >= 35 && state.pc_form.to_int() < 40 {
                    writeln!(
                        out,
                        "\n  At {age_years} years old with form {}, the end may be near.",
                        state.pc_form.to_int()
                    )
                    .unwrap();
                    writeln!(out, "  [R] Retire now   [C] Continue playing").unwrap();
                    write!(out, "  > ").unwrap();
                    out.flush().unwrap();
                    if let Some(Ok(l)) = lines.next() {
                        if l.trim().eq_ignore_ascii_case("R") {
                            state = reduce(state, Intent::Retire, &mut GoatRng::new(0));
                            continue;
                        }
                    }
                }

                season_end_done_for = Some(state.season_number);
            }

            writeln!(
                out,
                "\n  [Y] Next season   [G] Legacy   [Z] Save & quit   [Q] Quit"
            )
            .unwrap();
            write!(out, "  > ").unwrap();
            out.flush().unwrap();
            let command = loop {
                match lines.next() {
                    Some(Ok(l))
                        if !matches!(
                            l.trim().to_ascii_uppercase().as_str(),
                            "Y" | "G" | "Z" | "Q"
                        ) =>
                    {
                        write!(out, "  Choose Y, G, Z or Q > ").unwrap();
                        out.flush().unwrap();
                    }
                    input => break input,
                }
            };
            match command {
                Some(Ok(l)) => match l.trim().to_ascii_uppercase().as_str() {
                    "Y" => {
                        pc_cup_alive = true; // fresh domestic-cup run each season
                        let next_div_idx = state.pc_div_idx as usize;
                        let next_club_id = state.pc_club_idx as usize;

                        // Continental qualification (Design round 4, Slice 5
                        // follow-up): reuses the season that just ended's real final
                        // table (still live in `state.table_raw` — `StartSeason`
                        // below resets it) against the real per-nation taper table.
                        let league = &world.leagues[next_div_idx];
                        let final_table = Table::from_raw(&state.table_raw, &league.clubs);
                        pc_continental = qualified_tier(
                            &world,
                            league.nation,
                            league.tier,
                            &final_table,
                            next_club_id,
                        )
                        .map(|tier| {
                            writeln!(
                                out,
                                "\n  *** Continental qualification! {} will play in {:?} this season. ***",
                                state.pc_club, tier
                            )
                            .unwrap();
                            ContinentalRun::start(
                                &world,
                                state.world_seed,
                                state.season_number + 1,
                                next_club_id,
                                tier,
                            )
                        });

                        // A3.3: promotion/relegation for the PC's nation — resolved
                        // at the [Y] boundary, NOT in the gated pipeline block: a
                        // save made at the post-pipeline menu reloads into the gated
                        // block re-running (pre-existing behavior), which would
                        // double-apply membership changes. At [Y] the computation is
                        // idempotent by construction — it reads the concluded
                        // season's table_raw + deterministic batch sims, and the
                        // resulting membership is persisted.
                        let concluded_season = state.season_number;
                        let promo_events = resolve_pc_nation_promotion(
                            &mut world,
                            &mut state,
                            concluded_season,
                            &mut simulation_session,
                        );
                        if !promo_events.is_empty() {
                            writeln!(out, "\n  --- PROMOTION & RELEGATION ---").unwrap();
                            for e in &promo_events {
                                let verb = match e.transition {
                                    TransitionType::DirectPromotion => "promoted to",
                                    TransitionType::DirectRelegation => "relegated to",
                                };
                                let marker = if e.club == next_club_id {
                                    "   *** YOUR CLUB ***"
                                } else {
                                    ""
                                };
                                writeln!(
                                    out,
                                    "  {} {} {}{}",
                                    world.clubs[e.club].name,
                                    verb,
                                    world.leagues[e.to_league].name,
                                    marker
                                )
                                .unwrap();
                            }
                        }

                        // Fixtures for the NEW season come from the post-promotion
                        // membership and the PC's (possibly new) league.
                        let new_div_idx = state.pc_div_idx as usize;
                        let fixtures = build_career_fixtures(
                            &state,
                            state.world_seed,
                            state.season_number + 1,
                            new_div_idx,
                            &world.leagues[new_div_idx].clubs,
                            next_club_id,
                        );
                        state = reduce(
                            state,
                            Intent::StartSeason { fixtures },
                            &mut GoatRng::new(0),
                        );

                        // `StartSeason`'s off-season back-fill (goat-core) just
                        // elapsed the calendar through the season that JUST ENDED's
                        // remaining weeks — including its `OffSeason` window if it
                        // was a tournament season — accumulating any flashpoints
                        // into `state.last_week_flashpoints`. Dispatch those (the
                        // PC's tournament-proper run, if their nation qualified)
                        // using the STILL-current `pc_qualifying`/`pc_tournament`
                        // from that season, before resetting them for the new one.
                        state = dispatch_national_flashpoints(
                            out,
                            state,
                            &world,
                            beat_lib,
                            pc_traits,
                            &mut pc_qualifying,
                            &mut pc_tournament,
                        );
                        // An unfinished national tournament survives the club boundary.
                        if !state.dated_calendar
                            || pc_tournament.as_ref().is_none_or(|run| {
                                run.phase == national_dispatch::TournamentPhase::Done
                            })
                        {
                            pc_qualifying = None;
                            pc_tournament = None;
                        }
                        continue;
                    }
                    "G" => {
                        let ev = build_legacy_evidence(&state);
                        render_legacy_screen(out, &ev, &state);
                        continue;
                    }
                    "Z" => {
                        run_save(lines, out, &state, &mut simulation_session);
                        return;
                    }
                    _ => return,
                },
                _ => return,
            }
        }

        let view = state.pc_display_view();
        render_game_sheet(out, &view, &state);

        let has_season = state.season_number > 0;
        if has_season {
            if in_pre_season(&state) {
                if state.dated_calendar {
                    writeln!(
                        out,
                        "  Summer preparation — club season: 15 August to 30 June."
                    )
                    .unwrap();
                } else {
                    writeln!(
                    out,
                    "  (Pre-season week {}/{} — training and friendlies only; the league starts in week {})",
                    season_week(&state) + 1,
                    PRE_SEASON_WEEKS,
                    PRE_SEASON_WEEKS + 1,
                )
                .unwrap();
                }
            }
            writeln!(
                out,
                "\n  [C] Continue  [W] Train  [F] Fast-fwd  [S] Routine  [P] Play match  [K] Skip match"
            )
            .unwrap();
            writeln!(
                out,
                "  [T] Table  [G] Legacy  [U] World  [V] Sheet  [H] Staff  [Z] Save  [Q] Quit"
            )
            .unwrap();
        } else {
            writeln!(
                out,
                "\n  [W] Train  [F] Fast-fwd  [S] Routine  [U] World  [V] Sheet  [Q] Quit"
            )
            .unwrap();
        }
        write!(out, "  > ").unwrap();
        out.flush().unwrap();

        let week_rng_seed = (view.age_weeks as u64).wrapping_mul(6364136223846793005);

        match lines.next() {
            Some(Ok(l)) => match l.trim().to_ascii_uppercase().as_str() {
                "Q" | "QUIT" => return,
                "C" => {
                    // Manage-by-exception default (tasks/TASK-AUTO-ADVANCE-TRAINING.md):
                    // one key trains the current week via the exact [W] path, then stops
                    // at the next decision — a due match, a noteworthy event, or a
                    // flashpoint. Break weeks never surface here: ApplyRoundResult
                    // already elapses them as rest weeks, so the menu week always has a
                    // match due; the only auto-step is this week's training.
                    if in_pre_season(&state) {
                        // Pre-season week (Jul-1 anchor, 7-week lead): a real,
                        // ticked week — train (or not) and optionally play a
                        // friendly. `AdvanceWeeks` deliberately, not `AdvanceWeek`:
                        // each pre-season week is a fresh week, and the per-week
                        // training flag only resets on round boundaries.
                        let intent = training_intent(&state, 1, false);
                        state = reduce(state, intent, &mut GoatRng::new(week_rng_seed));
                        display_events(out, &state.last_week_events);
                        display_flashpoints(out, &state.last_week_flashpoints);
                        state = dispatch_national_flashpoints(
                            out,
                            state,
                            &world,
                            beat_lib,
                            pc_traits,
                            &mut pc_qualifying,
                            &mut pc_tournament,
                        );
                        if !state.last_week_events.is_empty() {
                            continue;
                        }
                        if in_pre_season(&state) {
                            if state.dated_calendar {
                                writeln!(out,"  Summer preparation — [P] Play friendly  (anything else: back to menu)").unwrap();
                            } else {
                                writeln!(
                                out,
                                "  Pre-season week {}/{} done — [P] Play friendly  (anything else: back to menu)",
                                season_week(&state),
                                PRE_SEASON_WEEKS
                            )
                            .unwrap();
                            }
                            write!(out, "  > ").unwrap();
                            out.flush().unwrap();
                            if let Some(Ok(l)) = lines.next() {
                                if l.trim().eq_ignore_ascii_case("P") {
                                    state = run_friendly(
                                        lines, out, state, true, beat_lib, pc_traits, &world,
                                    );
                                }
                            }
                        } else {
                            // Crossing into the first competition week: it opens
                            // fresh, so round 1's week is still trainable.
                            state.pc_week_training_done = false;
                            writeln!(
                                out,
                                "  Pre-season complete — the league campaign opens this week."
                            )
                            .unwrap();
                        }
                        continue;
                    }
                    if !state.pc_week_training_done {
                        let intent = training_intent(&state, 1, true);
                        state = reduce(state, intent, &mut GoatRng::new(week_rng_seed));
                        display_events(out, &state.last_week_events);
                        display_flashpoints(out, &state.last_week_flashpoints);
                        state = dispatch_national_flashpoints(
                            out,
                            state,
                            &world,
                            beat_lib,
                            pc_traits,
                            &mut pc_qualifying,
                            &mut pc_tournament,
                        );
                        if !state.last_week_events.is_empty() {
                            // A noteworthy event (injury, breakthrough, ...) is a stop
                            // of its own — the due match is offered on the next [C].
                            continue;
                        }
                    }
                    if !has_season {
                        continue;
                    }
                    // Offer the due match — same Play/Skip as the manual [P]/[K] keys.
                    writeln!(
                        out,
                        "  Round {}/{} due this week — [P] Play  [K] Skip  (anything else: back to menu)",
                        state.next_dated_fixture().map_or(state.season_round+1,|(round,_)| round as u32+1),
                        ROUNDS_PER_SEASON
                    )
                    .unwrap();
                    write!(out, "  > ").unwrap();
                    out.flush().unwrap();
                    match lines.next() {
                        Some(Ok(l)) => match l.trim().to_ascii_uppercase().as_str() {
                            "P" => {
                                state = run_next_round(
                                    lines,
                                    out,
                                    state,
                                    true,
                                    beat_lib,
                                    pc_traits,
                                    &world,
                                    &mut pc_cup_alive,
                                    &mut pc_continental,
                                    &mut pc_qualifying,
                                    &mut pc_tournament,
                                    &mut simulation_session,
                                )
                            }
                            "K" => {
                                state = run_next_round(
                                    lines,
                                    out,
                                    state,
                                    false,
                                    beat_lib,
                                    pc_traits,
                                    &world,
                                    &mut pc_cup_alive,
                                    &mut pc_continental,
                                    &mut pc_qualifying,
                                    &mut pc_tournament,
                                    &mut simulation_session,
                                )
                            }
                            _ => {} // defer — back to the menu, match offered again next [C]
                        },
                        _ => return,
                    }
                }
                "W" => {
                    if in_pre_season(&state) {
                        // Pre-season week: one fresh training week each press
                        // (AdvanceWeeks — see the [C] branch for why not AdvanceWeek).
                        let intent = training_intent(&state, 1, false);
                        state = reduce(state, intent, &mut GoatRng::new(week_rng_seed));
                        display_events(out, &state.last_week_events);
                        display_flashpoints(out, &state.last_week_flashpoints);
                        state = dispatch_national_flashpoints(
                            out,
                            state,
                            &world,
                            beat_lib,
                            pc_traits,
                            &mut pc_qualifying,
                            &mut pc_tournament,
                        );
                        if !in_pre_season(&state) {
                            // The first competition week opens fresh.
                            state.pc_week_training_done = false;
                        }
                        continue;
                    }
                    // The reducer no-ops a second `W` in the same fixture round
                    // (`pc_week_training_done` gate) — snapshot the flag first so we
                    // can tell the player instead of silently redrawing the same state.
                    let already_trained = state.pc_week_training_done;
                    let intent = training_intent(&state, 1, true);
                    state = reduce(state, intent, &mut GoatRng::new(week_rng_seed));
                    if already_trained {
                        writeln!(
                            out,
                            "  You've already trained this week — Play or Skip this round's match to continue."
                        )
                        .unwrap();
                    } else {
                        display_events(out, &state.last_week_events);
                        display_flashpoints(out, &state.last_week_flashpoints);
                        state = dispatch_national_flashpoints(
                            out,
                            state,
                            &world,
                            beat_lib,
                            pc_traits,
                            &mut pc_qualifying,
                            &mut pc_tournament,
                        );
                    }
                }
                "F" => {
                    let n = loop {
                        let s = prompt_or_exit(lines, out, "Advance how many weeks?");
                        if let Ok(n) = s.trim().parse::<u32>() {
                            break n;
                        }
                        writeln!(out, "  Enter a number.").unwrap();
                    };
                    let intent = training_intent(&state, n, false);
                    state = reduce(state, intent, &mut GoatRng::new(week_rng_seed));
                    display_events(out, &state.last_week_events);
                    display_flashpoints(out, &state.last_week_flashpoints);
                    state = dispatch_national_flashpoints(
                        out,
                        state,
                        &world,
                        beat_lib,
                        pc_traits,
                        &mut pc_qualifying,
                        &mut pc_tournament,
                    );
                }
                "S" => state = run_set_routine(lines, out, state),
                "P" if has_season && in_pre_season(&state) => {
                    state = run_friendly(lines, out, state, true, beat_lib, pc_traits, &world)
                }
                "K" if has_season && in_pre_season(&state) => {
                    // Skipping a friendly just declines it — friendlies are
                    // optional, and no league fixture exists to skip yet.
                    writeln!(
                        out,
                        "  No league fixture yet — pre-season friendlies are optional ([P] plays one)."
                    )
                    .unwrap();
                }
                "P" if has_season => {
                    state = run_next_round(
                        lines,
                        out,
                        state,
                        true,
                        beat_lib,
                        pc_traits,
                        &world,
                        &mut pc_cup_alive,
                        &mut pc_continental,
                        &mut pc_qualifying,
                        &mut pc_tournament,
                        &mut simulation_session,
                    )
                }
                "K" if has_season => {
                    state = run_next_round(
                        lines,
                        out,
                        state,
                        false,
                        beat_lib,
                        pc_traits,
                        &world,
                        &mut pc_cup_alive,
                        &mut pc_continental,
                        &mut pc_qualifying,
                        &mut pc_tournament,
                        &mut simulation_session,
                    )
                }
                "T" if has_season => render_table(out, &state, &world),
                "U" => render_world_screen(out, &state, &world),
                "H" => state = run_staff_menu(lines, out, state),
                "G" if has_season => {
                    let ev = build_legacy_evidence(&state);
                    render_legacy_screen(out, &ev, &state);
                }
                "Z" => {
                    run_save(lines, out, &state, &mut simulation_session);
                }
                "V" => {
                    let choices = CreationChoices {
                        name: view.name.clone(),
                        primary_position: PrimaryPosition::from_u8(state.pc_position)
                            .unwrap_or(PrimaryPosition::ST),
                        primary_role: None,
                        nationality: state.pc_nationality.clone(),
                        club: state.pc_club.clone(),
                    };
                    render_player_sheet(out, &view, &choices, 0, state.pc_lifestyle);
                }
                _ => writeln!(out, "  Unrecognized command.").unwrap(),
            },
            _ => return,
        }
    }
}

// ── Season round ─────────────────────────────────────────────────────────────

#[allow(clippy::too_many_arguments)]
fn run_next_round(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    play_interactive: bool,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    world: &WorldGenesis,
    pc_cup_alive: &mut bool,
    pc_continental: &mut Option<ContinentalRun>,
    pc_qualifying: &mut Option<QualifyingCampaign>,
    pc_tournament: &mut Option<TournamentRun>,
    simulation_session: &mut goat_world::session::SimulationSession,
) -> WorldState {
    let _pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return state,
    };
    if state.season_round >= ROUNDS_PER_SEASON as u32 {
        writeln!(out, "  Season is over. Start a new season.").unwrap();
        return state;
    }

    let mut round = state.season_round as usize;
    if state.dated_calendar {
        loop {
            let Some((_, fixture)) = state.next_dated_fixture() else {
                return state;
            };
            let target = fixture.scheduled_day;
            if target < state.pc_epoch_day {
                return state;
            }
            state = reduce(
                state,
                Intent::AdvanceToDate {
                    epoch_day: target,
                    train: true,
                },
                &mut GoatRng::new(target as u64),
            );
            let Some((selected, fixture)) = state.next_dated_fixture() else {
                return state;
            };
            if fixture.scheduled_day > state.pc_epoch_day {
                continue;
            }
            round = selected;
            let id = fixture.id;
            state = reduce(
                state,
                Intent::BeginDatedFixture { fixture_id: id },
                &mut GoatRng::new(0),
            );
            break;
        }
    }
    state = simulation_session.advance_deep(state, world);
    let season = state.season_number;
    let div_idx = state.pc_div_idx as usize;
    let pc_club_id = state.pc_club_idx as usize;
    let world_seed = state.world_seed;
    let div_clubs = world.leagues[div_idx].clubs.clone();

    let week_label = if let Some(c) = state.chronology() {
        let date = c.date(state.pc_epoch_day);
        format!("{:02}/{:02}/{}", date.day, date.month, date.year)
    } else {
        format_week_header(state.career_base_year + season - 1, round_to_week(round))
    };
    writeln!(
        out,
        "\n--- ROUND {} / {} · {} ---",
        round + 1,
        ROUNDS_PER_SEASON,
        week_label
    )
    .unwrap();

    // Suspension check: serve ban, auto-skip. `reduce(ApplyRoundResult)` below
    // is the one that actually decrements the ban (bible AC-06) — this branch
    // only skips the PC's personal match participation.
    if state.pc_suspension_matches_remaining(LEAGUE_COMPETITION_ID) > 0 {
        writeln!(
            out,
            "  You are SUSPENDED. {} match(es) remaining after this.",
            state.pc_suspension_matches_remaining(LEAGUE_COMPETITION_ID) - 1
        )
        .unwrap();
        state = simulation_session.advance_deep_without_pc(state, world, round);
        // Still need to sim other matches and advance the round.
        let all_fixtures = round_fixtures(world_seed, season, div_idx, &div_clubs, round);
        let sim_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xfeed;
        let mut sim_rng = GoatRng::new(sim_seed);
        let mut round_results: Vec<(u8, u8, u32, u32)> = Vec::new();
        for f in &all_fixtures {
            let legacy = sim_team_match_shared(
                world.clubs[f.home].strength,
                world.clubs[f.away].strength,
                &mut sim_rng,
            );
            let (gf, ga) = state
                .deep_results
                .iter()
                .find(|r| {
                    r.season == season
                        && r.round == round as u32
                        && r.league == div_idx as u32
                        && r.home == f.home as u32
                        && r.away == f.away as u32
                })
                .map_or(legacy, |r| (r.home_goals, r.away_goals));
            let h_pos = club_div_pos_in(&div_clubs, f.home) as u8;
            let a_pos = club_div_pos_in(&div_clubs, f.away) as u8;
            round_results.push((h_pos, a_pos, gf, ga));
        }
        state = reduce(
            state,
            Intent::ApplyRoundResult {
                competition_id: LEAGUE_COMPETITION_ID,
                pc_goals: 0,
                pc_assists: 0,
                pc_decisive_count: 0,
                pc_clutch_count: 0,
                fixture_importance: goat_calendar::FixtureImportance::League,
                pc_output: 0,
                pc_result: 0,
                round_results,
                rest_weeks: goat_world::rest_weeks_after_round(round),
                week_ends: goat_world::week_ends_after_round(round),
            },
            &mut GoatRng::new(0),
        );
        state = maybe_play_cup_fixture(
            out,
            state,
            world,
            beat_lib,
            pc_traits,
            round,
            season,
            div_idx,
            pc_club_id,
            world_seed,
            pc_cup_alive,
        );
        state = maybe_play_continental_fixture(
            out,
            state,
            world,
            beat_lib,
            pc_traits,
            round,
            season,
            pc_club_id,
            world_seed,
            pc_continental,
        );
        return dispatch_national_flashpoints(
            out,
            state,
            world,
            beat_lib,
            pc_traits,
            pc_qualifying,
            pc_tournament,
        );
    }

    // Phase B: academy (U21) weeks replace the league fixture until promotion.
    if state.pc_in_academy {
        state = simulation_session.advance_deep_without_pc(state, world, round);
        return run_academy_round(
            lines,
            out,
            state,
            play_interactive,
            beat_lib,
            pc_traits,
            world,
        );
    }

    // Find PC's fixture this round.
    let pc_fixture = fixture_for_round(world_seed, season, div_idx, &div_clubs, pc_club_id, round);

    let (pc_goals, pc_assists, pc_decisive, pc_clutch, pc_output, pc_result, match_result_opt) =
        match pc_fixture {
            Some(f) => {
                let is_home = f.home == pc_club_id;
                let opp_id = if is_home { f.away } else { f.home };
                let opp = &world.clubs[opp_id];
                let own_str = world.clubs[pc_club_id].strength;
                let view = state.pc_display_view();

                let match_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xc0ffee;
                let mut match_rng = GoatRng::new(match_seed);

                // PA2 M1: profiles from the real squads, not the static club scalar.
                // Retain the light world and incrementally apply deep-orbit journals.
                let elapsed_weeks = state.pc_epoch_day / 7;
                let pop = if state.dated_calendar {
                    simulation_session.population_deep(&state)
                } else {
                    simulation_session.population(
                        world_seed,
                        season,
                        &state.orbit_records,
                        &state.npc_match_loads,
                    )
                };

                // PA2 M1.5: the club's manager (seed-derived) picks a formation by
                // club style and a lineup by the multi-factor selection score — the
                // PC can be benched for the whole match. The opponent stays simple
                // top-11 OVR (locked).
                let mgr = goat_world::manager::manager_for_club(
                    world_seed,
                    pc_club_id,
                    world.clubs[pc_club_id].nation as u8,
                );
                let mgr_nat = mgr_nation_name(world, &mgr);
                let slots =
                    goat_core::tactical::TacticalProfile::derive(50, pc_club_id as u32, world_seed)
                        .formation_slots();
                let week_seed = match_seed ^ 0x5E1E_C710_A11C_E701u64;
                let pc_role = PrimaryPosition::from_u8(state.pc_position)
                    .unwrap_or(PrimaryPosition::ST)
                    .default_role();
                let pc_fam = view.familiarity[pc_role as usize];
                let pc_family = pc_position_family(state.pc_position);
                let sel_input = goat_world::population::PcSelectionInput {
                    position: pc_family,
                    role_rating: role_rating(&view.current, pc_role, pc_fam).to_int(),
                    familiarity_tier: pc_fam as u8,
                    form: state.pc_form.to_int(),
                    trust: state.pc_manager_trust,
                    favor: state.pc_manager_favor,
                    academy_hype: state.pc_academy_hype,
                    first_season_at_club: state.pc_seasons_played == 0,
                    wage_annual: state.pc_wage_annual,
                    club_strength: own_str,
                    fan_rep: state.pc_club_fan_rep,
                    marketability: state.pc_marketability,
                    power_ladder: state.pc_power_ladder,
                    energy: view.energy.to_int().clamp(0, 100),
                    unavailable: view.injury_weeks > 0,
                };
                let pc_group_slots = [slots.0, slots.1, slots.2][(pc_family as usize).min(2)];
                let pc_starts = pop.select_pc(
                    pc_club_id,
                    elapsed_weeks,
                    pc_group_slots,
                    &sel_input,
                    week_seed,
                ) == goat_world::population::SelectionOutcome::Starts;

                // Own profile is formation-aware; a starting PC holds one slot in his
                // position group, so his real attrs lift his team's profile (M1).
                let own_profile = pop
                    .squad_avg_attrs_formation(
                        pc_club_id,
                        elapsed_weeks,
                        world,
                        slots,
                        if pc_starts {
                            Some((pc_family, &view.current))
                        } else {
                            None
                        },
                    )
                    .map(|avg| {
                        goat_core::tactical::TacticalProfile::from_squad(
                            &avg,
                            pc_club_id as u32,
                            world_seed,
                        )
                    })
                    .unwrap_or_else(|| {
                        goat_core::tactical::TacticalProfile::derive(
                            own_str,
                            pc_club_id as u32,
                            world_seed,
                        )
                    });
                let opp_profile = pop
                    .squad_avg_attrs(opp_id, elapsed_weeks, world, None)
                    .map(|avg| {
                        goat_core::tactical::TacticalProfile::from_squad(
                            &avg,
                            opp_id as u32,
                            world_seed,
                        )
                    })
                    .unwrap_or_else(|| {
                        goat_core::tactical::TacticalProfile::derive(
                            opp.strength,
                            opp_id as u32,
                            world_seed,
                        )
                    });

                // PA2 M2: the 22 real individuals on the pitch — names + full
                // attribute sets for contest matchups (A.5) and real-name
                // commentary. Own sheet = the M1.5 formation lineup (PC flagged
                // when he starts); opp sheet = top-11 OVR (locked simple).
                let npc_slots = if pc_starts {
                    let mut s = slots;
                    match pc_family {
                        0 => s.0 = s.0.saturating_sub(1),
                        1 => s.1 = s.1.saturating_sub(1),
                        _ => s.2 = s.2.saturating_sub(1),
                    }
                    s
                } else {
                    slots
                };
                let build_sheet = |lineup: &[usize],
                                   bench: &[usize],
                                   pc: Option<&goat_core::player::PlayerView>|
                 -> goat_match::squad::SquadSheet {
                    let to_player = |idx: usize| {
                        pop.promote(
                            idx,
                            elapsed_weeks,
                            goat_world::history::name_from_seed(pop.seed[idx]),
                            world,
                        )
                        .map(|v| goat_match::squad::SquadPlayer {
                            name: v.name.clone(),
                            position: pop.position[idx],
                            attrs: v.current,
                            is_pc: false,
                            id: Some(idx as u32),
                            form: pop.form[idx] as i32,
                        })
                    };
                    let mut players: Vec<_> = lineup.iter().filter_map(|&i| to_player(i)).collect();
                    if let Some(v) = pc {
                        players.push(goat_match::squad::SquadPlayer {
                            name: v.name.clone(),
                            position: pc_family,
                            attrs: v.current,
                            is_pc: true,
                            id: None,
                            form: state.pc_form.to_int(),
                        });
                    }
                    // Opposition bench (M4 follow-up): the next-best OVR names at
                    // the club, there for the chasing-game substitution rule. The
                    // PC's own team needs no bench — HE is the substitute.
                    let bench = bench.iter().filter_map(|&i| to_player(i)).collect();
                    goat_match::squad::SquadSheet { players, bench }
                };
                let own_lineup = pop.lineup_indices_formation(pc_club_id, elapsed_weeks, npc_slots);
                let own_squad =
                    build_sheet(&own_lineup, &[], if pc_starts { Some(&view) } else { None });
                let opp_indices = pop.lineup_indices(opp_id, elapsed_weeks, 16);
                let opp_lineup = &opp_indices[..opp_indices.len().min(11)];
                let opp_squad = build_sheet(opp_lineup, &opp_indices[opp_lineup.len()..], None);

                // Ref personality: seeded from match seed (deterministic, not consuming match RNG).
                let ref_personality = {
                    let mut rp_rng = GoatRng::new(match_seed ^ 0xBADCAFE);
                    RefPersonality::from_rng(&mut rp_rng)
                };

                // PA2 M4: benched or starting, the week now runs through the real
                // engine — a benched PC watches (interactive: commentary only) and
                // can be subbed on. The manager's sub decisions ride a side-stream
                // RNG (never the match RNG).
                if pc_starts {
                    writeln!(
                        out,
                        "  {} ({}) picks you in a {}-{}-{}. (trust {}, favor {})",
                        mgr.name,
                        mgr.personality.name(),
                        slots.0,
                        slots.1,
                        slots.2,
                        state.pc_manager_trust,
                        state.pc_manager_favor
                    )
                    .unwrap();
                } else {
                    writeln!(
                        out,
                        "  {} ({}) names the XI — you're on the BENCH. (trust {}, favor {})",
                        mgr.name,
                        mgr.personality.name(),
                        state.pc_manager_trust,
                        state.pc_manager_favor
                    )
                    .unwrap();
                }
                let returning_from_injury = matches!(
                    state.pc_medical_status().map(|s| s.phase),
                    Some(goat_core::medical::RecoveryPhase::Returning { .. })
                );
                let sub_context = goat_match::sim::SubContext {
                    seed: match_seed ^ 0x5DB5_5EED_5EED_5EED,
                    pc_starts_on_bench: !pc_starts,
                    manager_trust: state.pc_manager_trust,
                    manager_patience: mgr.personality.patience(),
                    pc_returning_from_injury: returning_from_injury && !pc_starts,
                };

                let make_setup = |view: &goat_core::player::PlayerView| MatchSetup {
                    player_role: PrimaryPosition::from_u8(state.pc_position)
                        .unwrap_or(PrimaryPosition::ST)
                        .default_role(),
                    player_attrs: view.current,
                    player_familiarity: view.familiarity,
                    own_profile,
                    opp_profile,
                    opp_name: static_name(&opp.name),
                    form: state.pc_form,
                    player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
                        .to_int()
                        .clamp(1, 99) as u8,
                    ref_personality,
                    dirty_rep: state.pc_discipline_rep,
                    player_traits: pc_traits,
                    staff_mods: goat_world::staff::club_staff_mods(own_str),
                    own_squad: own_squad.clone(),
                    opp_squad: opp_squad.clone(),
                    sub_context: Some(sub_context),
                };

                let result = if play_interactive {
                    let mut ms = start_match_unified(beat_lib, make_setup(&view), &mut match_rng);
                    let mut shown_moments = 0usize;
                    while !ms.is_complete {
                        // Commentary feed: auto-flow moments since the last decision.
                        for m in ms
                            .moments
                            .iter()
                            .skip(shown_moments)
                            .filter(|m| !m.is_action)
                        {
                            writeln!(out, " {:>2}'  {}", m.minute, m.outcome_text).unwrap();
                        }
                        shown_moments = ms.moments.len();
                        if ms.final_result.is_some() {
                            break;
                        }
                        if ms.current_beat().is_some() {
                            render_beat(out, &ms);
                            let choice_idx = read_choice(
                                lines,
                                out,
                                ms.current_beat().map(|b| b.choices.len()).unwrap_or(1),
                            );
                            ms = advance_beat(ms, choice_idx, beat_lib, &mut match_rng);
                        } else {
                            // PA2 M4 watching-from-the-bench: no decision to
                            // make — the flow runs on until he's subbed on (or
                            // full time).
                            ms = advance_beat(ms, 0, beat_lib, &mut match_rng);
                        }
                    }
                    ms.final_result.unwrap_or_else(|| {
                        auto_play_match_unified(
                            beat_lib,
                            make_setup(&view),
                            &mut GoatRng::new(match_seed),
                        )
                    })
                } else {
                    auto_play_match_unified(beat_lib, make_setup(&view), &mut match_rng)
                };

                render_match_result(out, &result, &opp.name);
                if result.minutes_played < 90 {
                    writeln!(out, "  ({} minutes on the pitch)", result.minutes_played).unwrap();
                }

                // Show discipline outcome.
                if result.red_card {
                    writeln!(out, "  🟥 RED CARD! You'll serve a suspension.").unwrap();
                } else if result.yellow_cards > 0 {
                    writeln!(
                        out,
                        "  🟨 Yellow card ({} this season).",
                        state.pc_yellow_cards_season + result.yellow_cards as u32
                    )
                    .unwrap();
                }

                // Danger-man duels: the per-match recognition line (display +
                // a light form nudge below — nothing else reads it).
                let danger_duels = result.danger_duels_won as u32 + result.danger_duels_lost as u32;
                if danger_duels > 0 {
                    let name = result
                        .danger_man_name
                        .as_deref()
                        .unwrap_or("their danger man");
                    if result.danger_duels_won >= result.danger_duels_lost {
                        writeln!(
                            out,
                            "  You kept {name} quiet — won {} of {danger_duels} duels against the danger man.",
                            result.danger_duels_won
                        )
                        .unwrap();
                    } else {
                        writeln!(
                            out,
                            "  {name} had your number — lost {} of {danger_duels} duels to the danger man.",
                            result.danger_duels_lost
                        )
                        .unwrap();
                    }
                }

                // PA2 M3: the PC's goals are the credits marked Pc — team goals
                // finished by a named teammate (incl. off the PC's delivery) no
                // longer inflate his tally. Assists count his deliveries
                // finished by teammates (BL5.1 split, via the credit record).
                let pc_goals = result
                    .goal_credits
                    .iter()
                    .filter(|c| {
                        c.event == ScoreEvent::GoalFor
                            && c.scorer == goat_match::beats::GoalActor::Pc
                    })
                    .count() as u32;
                let pc_assists = result
                    .goal_credits
                    .iter()
                    .filter(|c| {
                        c.event == ScoreEvent::GoalFor
                            && c.assist == Some(goat_match::beats::GoalActor::Pc)
                    })
                    .count() as u32;
                let pc_decisive = result.moments.iter().filter(|m| is_decisive(m)).count() as u32;
                let pc_clutch = result.moments.iter().filter(|m| is_clutch(m)).count() as u32;
                let pc_result: i8 = if result.goals_for > result.goals_against {
                    1
                } else if result.goals_for < result.goals_against {
                    -1
                } else {
                    0
                };

                // PA2 M3: persist the individual residue of this match — every
                // starter's appearance, the real scorers' goals, and the form
                // update that feeds next week's selection.
                state = reduce(
                    state,
                    Intent::RecordOrbitMatch {
                        record: build_orbit_record(
                            season,
                            round as u32,
                            div_idx,
                            &own_lineup,
                            opp_lineup,
                            &result.opp_subs_on,
                            &result.goal_credits,
                            pc_result,
                        ),
                    },
                    &mut GoatRng::new(0),
                );

                let calendar_week = goat_world::round_to_week(round);
                let slot = round - goat_world::week_to_rounds(calendar_week).start;
                let fallback_id =
                    goat_world::workload::league_fixture_id(world_seed, season, round, slot);
                let (fixture_id, day) = state
                    .pc_season_fixtures
                    .iter()
                    .find(|f| f.id == fallback_id)
                    .map(|f| (f.id, f.scheduled_day))
                    .unwrap_or((
                        fallback_id,
                        goat_world::week_day_offset(calendar_week, slot),
                    ));
                let epoch_day = if state.dated_calendar {
                    day
                } else {
                    (season - 1) * 364 + day
                };
                let loads = result
                    .npc_minutes
                    .iter()
                    .map(|m| goat_core::history::NpcMatchLoad {
                        competition_id: LEAGUE_COMPETITION_ID,
                        pop_idx: m.pop_idx,
                        fixture_id,
                        epoch_day,
                        minutes: m.minutes,
                    })
                    .collect();
                state = reduce(
                    state,
                    Intent::RecordNpcMatchLoads { loads },
                    &mut GoatRng::new(0),
                );

                // PA2 M4: match effects scale with minutes. A DNP (benched all
                // game) keeps M1.5 semantics: no form/stat gain, no match
                // counted, no energy cost, trust untouched (favor still drifts).
                if result.minutes_played > 0 {
                    // Apply match effects (familiarity XP + energy cost).
                    let energy_cost = Fixed::from_int(25 * result.minutes_played as i32 / 90);
                    state = reduce(
                        state,
                        Intent::ApplyMatchResult {
                            familiarity_xp: result.familiarity_xp,
                            energy_cost,
                            injury_weeks: None,
                        },
                        &mut GoatRng::new(0),
                    );

                    // Apply card result (updates suspensions and discipline rep).
                    if result.yellow_cards > 0 || result.red_card {
                        state = reduce(
                            state,
                            Intent::ApplyCardResult {
                                competition_id: LEAGUE_COMPETITION_ID,
                                yellow_cards: result.yellow_cards as u32,
                                red_card: result.red_card,
                            },
                            &mut GoatRng::new(0),
                        );
                    } else {
                        // Clean match: slowly recover dirty rep.
                        state.pc_discipline_rep = (state.pc_discipline_rep - 1).max(0);
                    }
                }

                // PA2 M1.5: after a red card the press demands a reaction — this
                // finally wires the previously orphaned RespondToMedia intent.
                // Auto-sim weeks (play_interactive == false) skip the prompt.
                if result.red_card && play_interactive {
                    writeln!(out, "  The press wants a reaction to the red card.").unwrap();
                    writeln!(out, "  [C] Contrite   [D] Defiant").unwrap();
                    write!(out, "  > ").unwrap();
                    out.flush().unwrap();
                    let contrite =
                        !matches!(lines.next(), Some(Ok(l)) if l.trim().eq_ignore_ascii_case("D"));
                    state = reduce(
                        state,
                        Intent::RespondToMedia { contrite },
                        &mut GoatRng::new(0),
                    );
                    if contrite {
                        writeln!(out, "  You apologise and take responsibility.").unwrap();
                    } else {
                        writeln!(out, "  You stand your ground. The manager notes it.").unwrap();
                        let shock = goat_world::manager::media_defiant_favor_delta(&mgr);
                        if shock != 0 {
                            state = reduce(
                                state,
                                Intent::ApplyManagerRelation {
                                    trust_delta: 0,
                                    favor_delta: shock,
                                },
                                &mut GoatRng::new(0),
                            );
                        }
                    }
                }

                // Manager reacts to the week: output + training attitude move trust;
                // favor drifts toward its recomputed base. The output here is the
                // minutes-normalised rating (PA2 M4), so a short cameo barely moves
                // him — and a DNP passes None (trust frozen, locked M1.5 rule).
                let output_seen = (result.minutes_played > 0).then_some(result.player_output);
                let (trust_delta, favor_delta) =
                    manager_round_drift(&mgr, &state, &mgr_nat, output_seen);
                if trust_delta != 0 || favor_delta != 0 {
                    state = reduce(
                        state,
                        Intent::ApplyManagerRelation {
                            trust_delta,
                            favor_delta,
                        },
                        &mut GoatRng::new(0),
                    );
                }

                // M4: DNP weeks report output 0 so ApplyRoundResult skips the
                // form EMA and the appearance count (M1.5 bench semantics).
                // Danger-man duels nudge the form input (Tùng-locked): keeping
                // the danger man quiet in a defeat still gains a little form;
                // being run ragged by him costs a little extra. ±6 max on the
                // 0–100 input (≤0.9 form points after the 0.15 EMA).
                let pc_output = if result.minutes_played > 0 {
                    (result.player_output
                        + goat_match::sim::danger_form_delta(
                            result.danger_duels_won,
                            result.danger_duels_lost,
                        ))
                    .clamp(0, 100)
                } else {
                    0
                };
                (
                    pc_goals,
                    pc_assists,
                    pc_decisive,
                    pc_clutch,
                    pc_output,
                    pc_result,
                    Some(result),
                )
            }
            None => (0, 0, 0, 0, 0, 0i8, None),
        };

    if state.dated_calendar {
        if let (Some(f), Some(result)) = (pc_fixture, match_result_opt.as_ref()) {
            let (gf, ga) = if f.home == pc_club_id {
                (result.goals_for, result.goals_against)
            } else {
                (result.goals_against, result.goals_for)
            };
            state = goat_world::deep::record_pc_score(state, round, f.home, f.away, gf, ga);
        }
    }

    // Simulate all other matches in this round.
    let all_fixtures = round_fixtures(world_seed, season, div_idx, &div_clubs, round);
    let sim_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xfeed;
    let mut sim_rng = GoatRng::new(sim_seed);

    let mut round_results: Vec<(u8, u8, u32, u32)> = Vec::new();
    for f in &all_fixtures {
        let is_pc_match = f.home == pc_club_id || f.away == pc_club_id;
        let (gf, ga) = if is_pc_match {
            if let Some(ref r) = match_result_opt {
                if f.home == pc_club_id {
                    (r.goals_for, r.goals_against)
                } else {
                    (r.goals_against, r.goals_for)
                }
            } else {
                (0, 0)
            }
        } else {
            state
                .deep_results
                .iter()
                .find(|r| {
                    r.season == season
                        && r.round == round as u32
                        && r.league == div_idx as u32
                        && r.home == f.home as u32
                        && r.away == f.away as u32
                })
                .map(|r| (r.home_goals, r.away_goals))
                .unwrap_or_else(|| {
                    sim_team_match_shared(
                        world.clubs[f.home].strength,
                        world.clubs[f.away].strength,
                        &mut sim_rng,
                    )
                })
        };
        let h_pos = club_div_pos_in(&div_clubs, f.home) as u8;
        let a_pos = club_div_pos_in(&div_clubs, f.away) as u8;
        round_results.push((h_pos, a_pos, gf, ga));
    }

    // Show this round's results.
    writeln!(out, "\n  Round {} results:", round + 1).unwrap();
    for f in &all_fixtures {
        let is_pc = f.home == pc_club_id || f.away == pc_club_id;
        if is_pc {
            continue; // already shown by render_match_result
        }
        let (gf, ga) = round_results
            .iter()
            .find(|&&(h, a, _, _)| {
                h == club_div_pos_in(&div_clubs, f.home) as u8
                    && a == club_div_pos_in(&div_clubs, f.away) as u8
            })
            .map(|&(_, _, gf, ga)| (gf, ga))
            .unwrap_or((0, 0));
        writeln!(
            out,
            "  {:20} {:1}–{:1}  {}",
            world.clubs[f.home].name, gf, ga, world.clubs[f.away].name
        )
        .unwrap();
    }

    // Importance comes from the season fixture list built by `orbit_fixtures`
    // (the single source of per-fixture importance); league rounds are always
    // `League` there today (BL5.2 §3: cup/continental fixtures aren't built as
    // calendar Fixtures yet). Captured before `state` moves into `reduce`.
    let fixture_importance = state
        .pc_season_fixtures
        .get(round)
        .map(|f| f.importance)
        .unwrap_or(goat_calendar::FixtureImportance::League);
    state = reduce(
        state,
        Intent::ApplyRoundResult {
            competition_id: LEAGUE_COMPETITION_ID,
            pc_goals,
            pc_assists,
            pc_decisive_count: pc_decisive,
            pc_clutch_count: pc_clutch,
            fixture_importance,
            pc_output,
            pc_result,
            round_results,
            rest_weeks: goat_world::rest_weeks_after_round(round),
            week_ends: goat_world::week_ends_after_round(round),
        },
        &mut GoatRng::new(0),
    );

    state = maybe_play_cup_fixture(
        out,
        state,
        world,
        beat_lib,
        pc_traits,
        round,
        season,
        div_idx,
        pc_club_id,
        world_seed,
        pc_cup_alive,
    );
    state = maybe_play_continental_fixture(
        out,
        state,
        world,
        beat_lib,
        pc_traits,
        round,
        season,
        pc_club_id,
        world_seed,
        pc_continental,
    );
    dispatch_national_flashpoints(
        out,
        state,
        world,
        beat_lib,
        pc_traits,
        pc_qualifying,
        pc_tournament,
    )
}

/// If the PC's club has a domestic-cup tie due this league round (Design round 4,
/// Slice 5's playable-gate dispatcher — see `cup_dispatch.rs`), play it: a red/yellow
/// card here suspends the PC from the CUP only (`DOMESTIC_CUP_COMPETITION_ID`), never
/// the league, and vice versa — the whole point of `SuspensionLedger` (§5.1).
///
/// Deliberately simplified (auto-simmed, no interactive beat-by-beat choice loop) —
/// see `cup_dispatch.rs`'s doc comment for what's scoped out and why.
#[allow(clippy::too_many_arguments)]
fn maybe_play_cup_fixture(
    out: &mut impl Write,
    mut state: WorldState,
    world: &WorldGenesis,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    league_round: usize,
    season: u32,
    div_idx: usize,
    pc_club_id: usize,
    world_seed: u64,
    pc_cup_alive: &mut bool,
) -> WorldState {
    let _pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return state,
    };
    let league = &world.leagues[div_idx];
    let fixture = match cup_fixture_due(
        world,
        world_seed,
        season,
        league.nation,
        pc_club_id,
        league.tier,
        league_round,
        *pc_cup_alive,
    ) {
        Some(f) => f,
        None => return state,
    };

    let opp = &world.clubs[fixture.opponent];
    let own_str = world.clubs[pc_club_id].strength;
    let round_label = if fixture.is_final {
        "FINAL".to_string()
    } else {
        format!("Round {}", fixture.cup_round + 1)
    };
    writeln!(
        out,
        "\n--- DOMESTIC CUP {round_label}: {} vs {} ---",
        if fixture.pc_is_home {
            &state.pc_club
        } else {
            &opp.name
        },
        if fixture.pc_is_home {
            &opp.name
        } else {
            &state.pc_club
        },
    )
    .unwrap();

    let cup_seed = world_seed
        ^ ((season as u64) << 40)
        ^ ((fixture.cup_round as u64) << 8)
        ^ 0x0000_0000_0000_0CA1;

    let (pc_goals, pc_result, red_card, yellow_cards, familiarity_xp, pc_survives);
    if state.pc_suspension_matches_remaining(DOMESTIC_CUP_COMPETITION_ID) > 0 {
        writeln!(
            out,
            "  You are SUSPENDED from the cup ({} match(es) remaining after this) — the \
             club plays on without you.",
            state.pc_suspension_matches_remaining(DOMESTIC_CUP_COMPETITION_ID) - 1
        )
        .unwrap();
        let mut sim_rng = GoatRng::new(cup_seed);
        let (gf, ga) = sim_team_match_shared(own_str, opp.strength, &mut sim_rng);
        let winner = if gf == ga {
            let mut tiebreak_rng = GoatRng::new(cup_seed ^ 0xBEEF);
            break_tie(pc_club_id, fixture.opponent, gf, ga, &mut tiebreak_rng)
        } else if gf > ga {
            pc_club_id
        } else {
            fixture.opponent
        };
        writeln!(out, "  {} {}–{} {}", state.pc_club, gf, ga, opp.name).unwrap();
        pc_goals = 0;
        pc_result = 0i8;
        red_card = false;
        yellow_cards = 0u32;
        familiarity_xp = [Fixed::ZERO; goat_core::roles::NUM_ROLES];
        pc_survives = winner == pc_club_id;
    } else {
        let mut match_rng = GoatRng::new(cup_seed);
        let ref_personality = {
            let mut rp_rng = GoatRng::new(cup_seed ^ 0xBADCAFE);
            RefPersonality::from_rng(&mut rp_rng)
        };
        let view = state.pc_display_view();
        let setup = MatchSetup {
            player_role: PrimaryPosition::from_u8(state.pc_position)
                .unwrap_or(PrimaryPosition::ST)
                .default_role(),
            player_attrs: view.current,
            player_familiarity: view.familiarity,
            own_profile: goat_core::tactical::TacticalProfile::derive(
                own_str,
                pc_club_id as u32,
                cup_seed,
            ),
            opp_profile: goat_core::tactical::TacticalProfile::derive(
                opp.strength,
                fixture.opponent as u32,
                cup_seed,
            ),
            opp_name: static_name(&opp.name),
            form: state.pc_form,
            player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
                .to_int()
                .clamp(1, 99) as u8,
            ref_personality,
            dirty_rep: state.pc_discipline_rep,
            player_traits: pc_traits,
            staff_mods: state.pc_staff_mods,
            own_squad: goat_match::squad::SquadSheet::stub(
                own_str,
                cup_seed ^ 0x5A06_0001,
                (4, 3, 3),
            ),
            opp_squad: goat_match::squad::SquadSheet::stub(
                opp.strength,
                cup_seed ^ 0x5A06_0002,
                (4, 3, 3),
            ),
            sub_context: None,
        };
        let result = auto_play_match_unified(beat_lib, setup, &mut match_rng);
        render_match_result(out, &result, &opp.name);
        let goals = result
            .moments
            .iter()
            .filter(|m| matches!(m.goal_event, Some(ScoreEvent::GoalFor)))
            .count() as u32;
        let winner = if result.goals_for == result.goals_against {
            let mut tiebreak_rng = GoatRng::new(cup_seed ^ 0xBEEF);
            break_tie(
                pc_club_id,
                fixture.opponent,
                result.goals_for,
                result.goals_against,
                &mut tiebreak_rng,
            )
        } else if result.goals_for > result.goals_against {
            pc_club_id
        } else {
            fixture.opponent
        };
        pc_goals = goals;
        pc_result = if result.goals_for > result.goals_against {
            1
        } else if result.goals_for < result.goals_against {
            -1
        } else {
            0
        };
        red_card = result.red_card;
        yellow_cards = result.yellow_cards as u32;
        familiarity_xp = result.familiarity_xp;
        pc_survives = winner == pc_club_id;
    }
    let _ = (pc_goals, pc_result);

    state = reduce(
        state,
        Intent::ApplyMatchResult {
            familiarity_xp,
            energy_cost: Fixed::from_int(25),
            injury_weeks: None,
        },
        &mut GoatRng::new(0),
    );
    if yellow_cards > 0 || red_card {
        if red_card {
            writeln!(out, "  🟥 RED CARD (cup)! You'll serve a cup suspension.").unwrap();
        }
        state = reduce(
            state,
            Intent::ApplyCardResult {
                competition_id: DOMESTIC_CUP_COMPETITION_ID,
                yellow_cards,
                red_card,
            },
            &mut GoatRng::new(0),
        );
    }
    state = reduce(
        state,
        Intent::ApplyOrbitMatchResult {
            competition_id: DOMESTIC_CUP_COMPETITION_ID,
        },
        &mut GoatRng::new(0),
    );

    *pc_cup_alive = pc_survives;
    if pc_survives {
        writeln!(out, "  You advance in the cup!").unwrap();
    } else {
        writeln!(out, "  Knocked out of the cup.").unwrap();
    }

    state
}

/// Play one live-or-suspended orbit match for `competition_id` (suspension-gated the
/// same way `maybe_play_cup_fixture` is), applying `ApplyMatchResult`/`ApplyCardResult`/
/// `ApplyOrbitMatchResult` and returning the PC's own goals-for/against. Shared by
/// `maybe_play_continental_fixture`'s group and knockout legs — unlike the cup
/// dispatcher (one call site, so it inlines this), continental needs the same shape
/// twice (group matchday, each knockout leg), so it's factored out here instead of
/// duplicated a third time.
#[allow(clippy::too_many_arguments)]
fn play_orbit_match(
    out: &mut impl Write,
    mut state: WorldState,
    _pc_id: goat_core::player::PlayerId,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    own_str: u8,
    opp_strength: u8,
    opp_name: &str,
    competition_id: goat_calendar::CompetitionId,
    seed: u64,
) -> (WorldState, u32, u32) {
    let (gf, ga, red_card, yellow_cards, familiarity_xp);
    if state.pc_suspension_matches_remaining(competition_id) > 0 {
        writeln!(
            out,
            "  You are SUSPENDED from {} ({} match(es) remaining after this) — the club \
             plays on without you.",
            competition_label(competition_id),
            state.pc_suspension_matches_remaining(competition_id) - 1
        )
        .unwrap();
        let mut sim_rng = GoatRng::new(seed);
        let (g_for, g_against) = sim_team_match_shared(own_str, opp_strength, &mut sim_rng);
        writeln!(
            out,
            "  {} {}–{} {}",
            state.pc_club, g_for, g_against, opp_name
        )
        .unwrap();
        gf = g_for;
        ga = g_against;
        red_card = false;
        yellow_cards = 0u32;
        familiarity_xp = [Fixed::ZERO; goat_core::roles::NUM_ROLES];
    } else {
        let mut match_rng = GoatRng::new(seed);
        let ref_personality = {
            let mut rp_rng = GoatRng::new(seed ^ 0xBADCAFE);
            RefPersonality::from_rng(&mut rp_rng)
        };
        let view = state.pc_display_view();
        let setup = MatchSetup {
            player_role: PrimaryPosition::from_u8(state.pc_position)
                .unwrap_or(PrimaryPosition::ST)
                .default_role(),
            player_attrs: view.current,
            player_familiarity: view.familiarity,
            own_profile: goat_core::tactical::TacticalProfile::derive(
                own_str,
                0xCA11_0401, // national-team orbit match: no club id in scope
                seed,
            ),
            opp_profile: goat_core::tactical::TacticalProfile::derive(opp_strength, 0xA17, seed),
            opp_name: static_name(opp_name),
            form: state.pc_form,
            player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
                .to_int()
                .clamp(1, 99) as u8,
            ref_personality,
            dirty_rep: state.pc_discipline_rep,
            player_traits: pc_traits,
            staff_mods: state.pc_staff_mods,
            own_squad: goat_match::squad::SquadSheet::stub(own_str, seed ^ 0x5A06_0001, (4, 3, 3)),
            opp_squad: goat_match::squad::SquadSheet::stub(
                opp_strength,
                seed ^ 0x5A06_0002,
                (4, 3, 3),
            ),
            sub_context: None,
        };
        let result = auto_play_match_unified(beat_lib, setup, &mut match_rng);
        render_match_result(out, &result, opp_name);
        gf = result.goals_for;
        ga = result.goals_against;
        red_card = result.red_card;
        yellow_cards = result.yellow_cards as u32;
        familiarity_xp = result.familiarity_xp;
    }

    state = reduce(
        state,
        Intent::ApplyMatchResult {
            familiarity_xp,
            energy_cost: Fixed::from_int(25),
            injury_weeks: None,
        },
        &mut GoatRng::new(0),
    );
    if yellow_cards > 0 || red_card {
        if red_card {
            writeln!(
                out,
                "  🟥 RED CARD ({})! You'll serve a suspension there.",
                competition_label(competition_id)
            )
            .unwrap();
        }
        state = reduce(
            state,
            Intent::ApplyCardResult {
                competition_id,
                yellow_cards,
                red_card,
            },
            &mut GoatRng::new(0),
        );
    }
    state = reduce(
        state,
        Intent::ApplyOrbitMatchResult { competition_id },
        &mut GoatRng::new(0),
    );
    (state, gf, ga)
}

/// If the PC's club has a continental fixture due this league round (Design round 4,
/// Slice 5 follow-up — see `continental_dispatch.rs`'s doc comment), play it. Mirrors
/// `maybe_play_cup_fixture`'s shape: a red/yellow card here suspends the PC from that
/// TIER only (`CONTINENTAL_TIERn_COMPETITION_ID`), never the league/cup or another
/// tier, proving `SuspensionLedger` scoping composes for continental too.
#[allow(clippy::too_many_arguments)]
fn maybe_play_continental_fixture(
    out: &mut impl Write,
    mut state: WorldState,
    world: &WorldGenesis,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    league_round: usize,
    season: u32,
    pc_club_id: usize,
    world_seed: u64,
    pc_continental: &mut Option<ContinentalRun>,
) -> WorldState {
    let pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return state,
    };
    let is_due = pc_continental
        .as_ref()
        .is_some_and(|run| run.fixture_due(league_round));
    if !is_due {
        return state;
    }
    let tier = pc_continental.as_ref().unwrap().tier;
    let competition_id = match tier {
        ContinentalTier::Tier1 => CONTINENTAL_TIER1_COMPETITION_ID,
        ContinentalTier::Tier2 => CONTINENTAL_TIER2_COMPETITION_ID,
        ContinentalTier::Tier3 => CONTINENTAL_TIER3_COMPETITION_ID,
    };
    let own_str = world.clubs[pc_club_id].strength;
    let phase = pc_continental.as_ref().unwrap().phase;

    match phase {
        ContinentalPhase::GroupMatchday(md) => {
            {
                let run = pc_continental.as_mut().unwrap();
                run.sim_other_pair(world, world_seed, season, md);
            }
            let opp_id = pc_continental.as_ref().unwrap().group_opponent(md);
            let opp = world.clubs[opp_id].clone();
            writeln!(
                out,
                "\n--- CONTINENTAL {:?} — GROUP MATCHDAY {}: {} vs {} ---",
                tier,
                md + 1,
                state.pc_club,
                opp.name
            )
            .unwrap();
            let seed = world_seed
                ^ ((season as u64) << 36)
                ^ ((md as u64) << 4)
                ^ (competition_id as u64).rotate_left(13)
                ^ 0x0000_0000_0000_C701;
            let (new_state, gf, ga) = play_orbit_match(
                out,
                state,
                pc_id,
                beat_lib,
                pc_traits,
                own_str,
                opp.strength,
                &opp.name,
                competition_id,
                seed,
            );
            state = new_state;

            let run = pc_continental.as_mut().unwrap();
            run.record_pc_group_result(gf, ga);
            render_continental_group_table(out, &state, world, run);
            run.advance(world, world_seed, season, pc_club_id);
            if matches!(run.phase, ContinentalPhase::Done) {
                writeln!(out, "  Eliminated at the group stage.").unwrap();
                *pc_continental = None;
            }
        }
        ContinentalPhase::KnockoutLeg { round, leg } => {
            let is_final = pc_continental.as_ref().unwrap().is_final_round();
            let opp_id = pc_continental.as_ref().unwrap().knockout_opponent.unwrap();
            let opp = world.clubs[opp_id].clone();
            let round_label = if is_final {
                "FINAL".to_string()
            } else {
                format!("Knockout Round {} Leg {}", round + 1, leg + 1)
            };
            writeln!(
                out,
                "\n--- CONTINENTAL {tier:?} {round_label}: {} vs {} ---",
                state.pc_club, opp.name
            )
            .unwrap();
            let seed = world_seed
                ^ ((season as u64) << 36)
                ^ ((round as u64) << 8)
                ^ ((leg as u64) << 2)
                ^ (competition_id as u64).rotate_left(17)
                ^ 0x0000_0000_0000_C702;
            let (new_state, gf, ga) = play_orbit_match(
                out,
                state,
                pc_id,
                beat_lib,
                pc_traits,
                own_str,
                opp.strength,
                &opp.name,
                competition_id,
                seed,
            );
            state = new_state;

            let run = pc_continental.as_mut().unwrap();
            run.accumulate_knockout_leg(gf, ga);
            if leg == 0 && !is_final {
                run.advance(world, world_seed, season, pc_club_id);
            } else {
                let mut tiebreak_rng = GoatRng::new(seed ^ 0xBEEF);
                let pc_wins = run.resolve_knockout_tie(
                    world,
                    world_seed,
                    season,
                    pc_club_id,
                    &mut tiebreak_rng,
                );
                let (agg_pc, agg_opp) = run.knockout_agg;
                writeln!(
                    out,
                    "  Aggregate: {} {}–{} {}",
                    state.pc_club, agg_pc, agg_opp, opp.name
                )
                .unwrap();
                if pc_wins && is_final {
                    writeln!(
                        out,
                        "  *** {} ARE CROWNED CONTINENTAL {:?} CHAMPIONS! ***",
                        state.pc_club, tier
                    )
                    .unwrap();
                    *pc_continental = None;
                } else if pc_wins {
                    writeln!(out, "  You advance in the continental knockout!").unwrap();
                } else if is_final {
                    writeln!(
                        out,
                        "  Runners-up. {} are crowned continental {:?} champions.",
                        opp.name, tier
                    )
                    .unwrap();
                    *pc_continental = None;
                } else {
                    writeln!(out, "  Knocked out of the continental {tier:?}.").unwrap();
                    *pc_continental = None;
                }
            }
        }
        ContinentalPhase::Done => {}
    }

    state
}

/// Print the PC's continental group's live standings (points/goal-diff/gf sorted).
fn render_continental_group_table(
    out: &mut impl Write,
    state: &WorldState,
    world: &WorldGenesis,
    run: &ContinentalRun,
) {
    let mut order: Vec<usize> = (0..4).collect();
    order.sort_by(|&a, &b| {
        run.standings[b]
            .points()
            .cmp(&run.standings[a].points())
            .then(
                run.standings[b]
                    .goal_diff()
                    .cmp(&run.standings[a].goal_diff()),
            )
            .then(run.standings[b].gf.cmp(&run.standings[a].gf))
    });
    writeln!(out, "  --- Group table ---").unwrap();
    for &i in &order {
        let s = &run.standings[i];
        let name = if i == 0 {
            state.pc_club.as_str()
        } else {
            world.clubs[s.club].name.as_str()
        };
        writeln!(
            out,
            "  {:<20} P{} W{} D{} L{} GD{:+} Pts{}",
            name,
            s.w + s.d + s.l,
            s.w,
            s.d,
            s.l,
            s.goal_diff(),
            s.points()
        )
        .unwrap();
    }
}

/// Roll the PC's national-team call-up chance for one fixture (Design round 2, Doc
/// B §B.3's call-up layer, finally wired to a live trigger — see `national_dispatch.rs`'s
/// doc comment for why club-tier `team_fit`'s tiered odds don't apply here: there's no
/// national-squad tactical-identity concept, so this uses the PC's own OVR directly as
/// a percent chance, floored/ceilinged so neither a bench player nor a legend is ever
/// fully guaranteed or fully excluded).
fn national_call_up_roll(state: &WorldState, seed: u64) -> bool {
    let pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return false,
    };
    let view = state.pc_display_view();
    let position = state.players.get_primary_position(pc_id);
    let pct = ovr(&view.current, position).to_int().clamp(10, 95) as u32;
    let mut rng = GoatRng::new(seed);
    rng.next_range_u32(0, 99) < pct
}

/// Play one national-team fixture: suspension-gated and call-up-gated. A card here
/// suspends the PC from `competition_id` (World Cup or continental championship) only
/// — never a club competition, and vice versa. Fires `Intent::NationalTeamCallUp` every
/// time (Design round 2, Doc B §B.3), including a `called_up: false` no-op when the PC
/// wasn't selected, so `pc_season_caps`/`pc_season_international_goals` stay accurate.
#[allow(clippy::too_many_arguments)]
fn play_national_fixture(
    out: &mut impl Write,
    mut state: WorldState,
    world: &WorldGenesis,
    pop: &Population,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    pc_nation: NationId,
    opp_nation: NationId,
    elapsed_weeks: u32,
    competition_id: goat_calendar::CompetitionId,
    seed: u64,
) -> (WorldState, u32, u32) {
    let pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return (state, 0, 0),
    };
    let own_str = national_team_strength(
        pop,
        world.nations[pc_nation].stature,
        pc_nation,
        elapsed_weeks,
    );
    let opp_str = national_team_strength(
        pop,
        world.nations[opp_nation].stature,
        opp_nation,
        elapsed_weeks,
    );
    let opp_name = world.nation_name(opp_nation).to_string();
    let suspended = state.pc_suspension_matches_remaining(competition_id) > 0;
    let called_up = !suspended && national_call_up_roll(&state, seed ^ 0x0000_0000_0000_CA11);

    if !suspended && !called_up {
        writeln!(
            out,
            "  Not called up this window ({}) — {} play on without you.",
            competition_label(competition_id),
            world.nation_name(pc_nation)
        )
        .unwrap();
        let mut rng = GoatRng::new(seed);
        let (gf, ga) = sim_team_match_shared(own_str, opp_str, &mut rng);
        writeln!(
            out,
            "  {} {}–{} {}",
            world.nation_name(pc_nation),
            gf,
            ga,
            opp_name
        )
        .unwrap();
        state = reduce(
            state,
            Intent::NationalTeamCallUp {
                called_up: false,
                started: false,
                goals: 0,
            },
            &mut GoatRng::new(0),
        );
        return (state, gf, ga);
    }

    if called_up {
        writeln!(
            out,
            "  *** Called up for {}! ***",
            competition_label(competition_id)
        )
        .unwrap();
    }
    let (new_state, gf, ga) = play_orbit_match(
        out,
        state,
        pc_id,
        beat_lib,
        pc_traits,
        own_str,
        opp_str,
        &opp_name,
        competition_id,
        seed,
    );
    state = new_state;
    state = reduce(
        state,
        Intent::NationalTeamCallUp {
            called_up,
            started: called_up,
            goals: if called_up { gf } else { 0 },
        },
        &mut GoatRng::new(0),
    );
    (state, gf, ga)
}

/// If an `InternationalBreak` or `OffSeason` flashpoint fired this week, dispatch the
/// PC's national-team tournament cycle (Design round 4, Slice 4/5 follow-up — see
/// `national_dispatch.rs`'s doc comment for why an entire cycle — qualifying, group
/// stage, knockout — resolves within one tournament season rather than spread across
/// several real seasons like the engine's own doc comment describes).
#[allow(clippy::too_many_arguments)]
fn dispatch_national_flashpoints(
    out: &mut impl Write,
    mut state: WorldState,
    world: &WorldGenesis,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    pc_qualifying: &mut Option<QualifyingCampaign>,
    pc_tournament: &mut Option<TournamentRun>,
) -> WorldState {
    let flashpoints = state.last_week_flashpoints.clone();
    for fp in flashpoints {
        match fp.window {
            goat_calendar::WindowKind::InternationalBreak => {
                state = maybe_run_qualifying_campaign(
                    out,
                    state,
                    world,
                    beat_lib,
                    pc_traits,
                    pc_qualifying,
                    pc_tournament,
                );
            }
            goat_calendar::WindowKind::OffSeason => {
                state =
                    maybe_play_tournament(out, state, world, beat_lib, pc_traits, pc_tournament);
            }
            _ => {}
        }
    }
    state
}

/// Resolve the PC's entire qualifying campaign (all 5 rounds) at this tournament
/// season's `InternationalBreak` flashpoint, if one is due and hasn't already run this
/// season.
#[allow(clippy::too_many_arguments)]
fn maybe_run_qualifying_campaign(
    out: &mut impl Write,
    mut state: WorldState,
    world: &WorldGenesis,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    pc_qualifying: &mut Option<QualifyingCampaign>,
    pc_tournament: &mut Option<TournamentRun>,
) -> WorldState {
    if pc_qualifying.is_some() {
        return state; // already resolved this season
    }
    let season = state.season_number;
    let kind = match TournamentKind::for_season(season) {
        Some(k) => k,
        None => return state,
    };
    let pc_nation = match world
        .nations
        .iter()
        .find(|n| n.name == state.pc_nationality)
    {
        Some(n) => n.id,
        None => return state,
    };

    writeln!(out, "\n*** {} QUALIFYING CAMPAIGN ***", kind.label()).unwrap();
    let pop = if state.dated_calendar {
        goat_world::orbit::rebuild_population_deep(
            state.world_seed,
            state.career_base_year,
            state.season_number,
            &state.orbit_records,
            &state.npc_match_loads,
            &state.deep_results,
        )
    } else {
        goat_world::population::genesis_scheduled(state.world_seed, world)
    };
    let competition_id = if kind.is_world_cup() {
        WORLD_CUP_COMPETITION_ID
    } else {
        CONTINENTAL_CHAMPIONSHIP_COMPETITION_ID
    };
    let elapsed_weeks = if state.dated_calendar {
        state.pc_epoch_day / 7
    } else {
        national_dispatch::elapsed_weeks_for(season)
    };
    let mut campaign = QualifyingCampaign::start(state.world_seed, season, pc_nation);

    while !campaign.is_complete() {
        let seed = state.world_seed
            ^ ((season as u64) << 40)
            ^ ((campaign.round as u64) << 4)
            ^ 0x0000_0000_0000_FB01;
        if let Some(opp_nation) = campaign.play_round(world, &pop, seed) {
            writeln!(
                out,
                "\n--- {} QUALIFYING: {} vs {} ---",
                kind.label(),
                world.nation_name(pc_nation),
                world.nation_name(opp_nation)
            )
            .unwrap();
            let (new_state, gf, ga) = play_national_fixture(
                out,
                state,
                world,
                &pop,
                beat_lib,
                pc_traits,
                pc_nation,
                opp_nation,
                elapsed_weeks,
                competition_id,
                seed,
            );
            state = new_state;
            campaign.record_pc_result(gf, ga);
        }
        campaign.advance_round();
    }

    let tiebreak_seed = state.world_seed ^ (season as u64).rotate_left(31) ^ 0x0000_0000_0000_FB02;
    if campaign.pc_qualifies(tiebreak_seed) {
        writeln!(
            out,
            "  *** {} qualify for the {}! ***",
            world.nation_name(pc_nation),
            kind.label()
        )
        .unwrap();
        *pc_tournament = Some(TournamentRun::start(
            state.world_seed,
            kind,
            season,
            pc_nation,
        ));
    } else {
        writeln!(
            out,
            "  {} fail to qualify for the {}.",
            world.nation_name(pc_nation),
            kind.label()
        )
        .unwrap();
    }
    *pc_qualifying = Some(campaign);
    state
}

/// Resolve the PC's entire tournament-proper run (group stage + knockout) at this
/// tournament season's `OffSeason` flashpoint, if their nation qualified.
fn maybe_play_tournament(
    out: &mut impl Write,
    mut state: WorldState,
    world: &WorldGenesis,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    pc_tournament: &mut Option<TournamentRun>,
) -> WorldState {
    let mut run = match pc_tournament.take() {
        Some(r) => r,
        None => return state,
    };
    let pc_nation = run.standings[0].nation;
    let kind = run.kind;
    let season = run.tournament_season;
    let competition_id = if kind.is_world_cup() {
        WORLD_CUP_COMPETITION_ID
    } else {
        CONTINENTAL_CHAMPIONSHIP_COMPETITION_ID
    };
    let pop = if state.dated_calendar {
        goat_world::orbit::rebuild_population_deep(
            state.world_seed,
            state.career_base_year,
            state.season_number,
            &state.orbit_records,
            &state.npc_match_loads,
            &state.deep_results,
        )
    } else {
        goat_world::population::genesis_scheduled(state.world_seed, world)
    };
    let elapsed_weeks = if state.dated_calendar {
        state.pc_epoch_day / 7
    } else {
        national_dispatch::elapsed_weeks_for(season)
    };
    writeln!(out, "\n*** THE {} BEGINS ***", kind.label()).unwrap();

    loop {
        match run.phase {
            TournamentPhase::GroupMatchday(md) => {
                run.sim_other_pair(world, &pop, state.world_seed ^ ((season as u64) << 44), md);
                let opp_nation = run.group_opponent(md);
                let seed = state.world_seed
                    ^ ((season as u64) << 40)
                    ^ ((md as u64) << 4)
                    ^ 0x0000_0000_0000_FB03;
                writeln!(
                    out,
                    "\n--- {} GROUP MATCHDAY {}: {} vs {} ---",
                    kind.label(),
                    md + 1,
                    world.nation_name(pc_nation),
                    world.nation_name(opp_nation)
                )
                .unwrap();
                let (new_state, gf, ga) = play_national_fixture(
                    out,
                    state,
                    world,
                    &pop,
                    beat_lib,
                    pc_traits,
                    pc_nation,
                    opp_nation,
                    elapsed_weeks,
                    competition_id,
                    seed,
                );
                state = new_state;
                run.record_pc_group_result(gf, ga);
                run.advance_group(state.world_seed);
            }
            TournamentPhase::Semifinal | TournamentPhase::Final => {
                let is_final = matches!(run.phase, TournamentPhase::Final);
                let round_label = if is_final { "FINAL" } else { "SEMIFINAL" };
                let opp_nation = run.knockout_opponent.unwrap();
                let seed = state.world_seed
                    ^ ((season as u64) << 40)
                    ^ (is_final as u64)
                    ^ 0x0000_0000_0000_FB04;
                writeln!(
                    out,
                    "\n--- {} {round_label}: {} vs {} ---",
                    kind.label(),
                    world.nation_name(pc_nation),
                    world.nation_name(opp_nation)
                )
                .unwrap();
                let (new_state, gf, ga) = play_national_fixture(
                    out,
                    state,
                    world,
                    &pop,
                    beat_lib,
                    pc_traits,
                    pc_nation,
                    opp_nation,
                    elapsed_weeks,
                    competition_id,
                    seed,
                );
                state = new_state;
                let mut tiebreak_rng = GoatRng::new(seed ^ 0xBEEF);
                let pc_wins = run.resolve_knockout_match(
                    state.world_seed,
                    pc_nation,
                    gf,
                    ga,
                    &mut tiebreak_rng,
                );
                if pc_wins && is_final {
                    writeln!(
                        out,
                        "  *** {} ARE CROWNED {} CHAMPIONS! ***",
                        world.nation_name(pc_nation),
                        kind.label()
                    )
                    .unwrap();
                    state = reduce(
                        state,
                        Intent::ApplyNationalTournamentWin {
                            is_world_cup: kind.is_world_cup(),
                        },
                        &mut GoatRng::new(0),
                    );
                } else if pc_wins {
                    writeln!(
                        out,
                        "  {} advance to the final!",
                        world.nation_name(pc_nation)
                    )
                    .unwrap();
                } else if is_final {
                    writeln!(
                        out,
                        "  Runners-up. {} are crowned {} champions.",
                        world.nation_name(opp_nation),
                        kind.label()
                    )
                    .unwrap();
                } else {
                    writeln!(
                        out,
                        "  {} are eliminated in the semifinal.",
                        world.nation_name(pc_nation)
                    )
                    .unwrap();
                }
            }
            TournamentPhase::Done => break,
        }
        if matches!(run.phase, TournamentPhase::Done) {
            break;
        }
    }
    state
}

fn club_div_pos_in(div_clubs: &[usize], club_id: usize) -> usize {
    div_clubs
        .iter()
        .position(|&c| c == club_id)
        .expect("club in division")
}

/// Human-readable competition name for suspension display (Design round 4, Slice 5).
fn competition_label(competition_id: goat_calendar::CompetitionId) -> &'static str {
    if competition_id == LEAGUE_COMPETITION_ID {
        "League"
    } else if competition_id == DOMESTIC_CUP_COMPETITION_ID {
        "Domestic Cup"
    } else if competition_id == CONTINENTAL_TIER1_COMPETITION_ID {
        "Continental Tier 1"
    } else if competition_id == CONTINENTAL_TIER2_COMPETITION_ID {
        "Continental Tier 2"
    } else if competition_id == CONTINENTAL_TIER3_COMPETITION_ID {
        "Continental Tier 3"
    } else if competition_id == WORLD_CUP_COMPETITION_ID {
        "World Cup"
    } else if competition_id == CONTINENTAL_CHAMPIONSHIP_COMPETITION_ID {
        "Continental Championship"
    } else {
        "Competition"
    }
}

/// Assemble the individual residue of one deep-simmed PC match — one credit
/// line per starter on each side (an appearance + result for the form EMA),
/// with goals/assists mapped off the engine's goal credits. `own_result` is
/// from the PC's club's perspective; the opponent's lines get the mirror.
#[allow(clippy::too_many_arguments)]
fn build_orbit_record(
    season: u32,
    round: u32,
    div_idx: usize,
    own_lineup: &[usize],
    opp_lineup: &[usize],
    opp_subs_on: &[u32],
    goal_credits: &[goat_match::beats::GoalCredit],
    own_result: i8,
) -> goat_core::state::OrbitMatchRecord {
    use goat_match::beats::GoalActor;
    let mut contributions: std::collections::HashMap<u32, (u8, u8)> =
        std::collections::HashMap::new();
    for gc in goal_credits {
        if let GoalActor::Npc(Some(id)) = gc.scorer {
            contributions.entry(id).or_insert((0, 0)).0 += 1;
        }
        if let Some(GoalActor::Npc(Some(id))) = gc.assist {
            contributions.entry(id).or_insert((0, 0)).1 += 1;
        }
    }
    let mut credits = Vec::with_capacity(own_lineup.len() + opp_lineup.len() + opp_subs_on.len());
    for (&idx, result) in own_lineup
        .iter()
        .map(|i| (i, own_result))
        .chain(opp_lineup.iter().map(|i| (i, -own_result)))
    {
        let (goals, assists) = contributions.get(&(idx as u32)).copied().unwrap_or((0, 0));
        credits.push(goat_core::state::NpcMatchCredit {
            pop_idx: idx as u32,
            goals,
            assists,
            result,
        });
    }
    // Opposition subs who actually came on (M4 follow-up): they earned an
    // appearance and any goals/assists, but are not in the starting-XI list.
    for &id in opp_subs_on {
        let (goals, assists) = contributions.get(&id).copied().unwrap_or((0, 0));
        credits.push(goat_core::state::NpcMatchCredit {
            pop_idx: id,
            goals,
            assists,
            result: -own_result,
        });
    }
    goat_core::state::OrbitMatchRecord {
        fixture: None,
        season,
        round,
        div: div_idx as u8,
        credits,
    }
}

// ── PA2 M1.5: manager relationship helpers ────────────────────────────────────

/// Favor inputs from current state. `mgr_nation_name` is the manager's nation's
/// display name — compared against the PC's nationality string (both come from
/// the same `WorldGenesis` nation list).
fn favor_inputs(state: &WorldState, mgr_nation_name: &str) -> goat_world::manager::FavorInputs {
    goat_world::manager::FavorInputs {
        same_nation: mgr_nation_name == state.pc_nationality,
        marketability: state.pc_marketability,
        fan_rep: state.pc_club_fan_rep,
        character_rep: state.pc_character_rep,
        discipline_rep: state.pc_discipline_rep,
        lifestyle: state.pc_lifestyle,
    }
}

/// The manager's nation display name, resolved against the live world.
fn mgr_nation_name(world: &WorldGenesis, mgr: &goat_world::manager::ManagerProfile) -> String {
    world
        .nations
        .get(mgr.nation as usize)
        .map(|n| n.name.clone())
        .unwrap_or_default()
}

/// Trust/favor baseline on arrival at a club (new game / transfer).
fn manager_relation_base(
    mgr: &goat_world::manager::ManagerProfile,
    state: &WorldState,
    mgr_nation: &str,
    pc_age_years: u32,
) -> (i32, i32) {
    (
        goat_world::manager::trust_base(mgr, pc_age_years),
        goat_world::manager::favor_base(mgr, &favor_inputs(state, mgr_nation)),
    )
}

/// Per-round drift: trust moves on match output (played weeks only) plus the
/// week's training attitude; favor drifts one point toward its recomputed base.
/// Benched weeks pass `match_output: None` — no trust change (locked design).
fn manager_round_drift(
    mgr: &goat_world::manager::ManagerProfile,
    state: &WorldState,
    mgr_nation: &str,
    match_output: Option<i32>,
) -> (i32, i32) {
    let trust_delta = match match_output {
        Some(output) => {
            goat_world::manager::trust_match_delta(mgr, output)
                + goat_world::manager::trust_training_delta(
                    mgr,
                    state.pc_week_training_done,
                    state.pc_routine.intensity,
                )
        }
        None => 0,
    };
    let favor_delta = goat_world::manager::favor_drift(
        state.pc_manager_favor,
        goat_world::manager::favor_base(mgr, &favor_inputs(state, mgr_nation)),
    );
    (trust_delta, favor_delta)
}

// ── Personal staff (Phase C) ──────────────────────────────────────────────────

const PERSONAL_ROLE_NAMES: [&str; 5] = [
    "Personal Trainer (stamina)",
    "Nutritionist (development)",
    "Psychologist (headspace)",
    "Physio (injury recovery)",
    "Agent (negotiation)",
];

/// Recompute the merged staff bundle after any hire/fire/transfer:
/// per-domain best of club-provided and personally hired staff.
fn refresh_staff_mods(state: &mut WorldState) {
    state.pc_staff_mods = state
        .pc_club_staff_mods
        .best_of(goat_core::staff::personal_staff_mods(
            &state.pc_personal_staff,
        ));
}

/// Hire/fire personal staff (design C — pay-to-upgrade from wages).
fn run_staff_menu(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
) -> WorldState {
    use goat_core::staff::{PersonalStaff, NUM_PERSONAL_ROLES};

    loop {
        writeln!(
            out,
            "\n--- PERSONAL STAFF (savings: {}) ---",
            state.pc_savings
        )
        .unwrap();
        for (i, name) in PERSONAL_ROLE_NAMES.iter().enumerate() {
            let s = state.pc_personal_staff[i];
            if s.quality > 0 {
                writeln!(
                    out,
                    "  {}. {} — quality {} ({}k/yr)",
                    i + 1,
                    name,
                    s.quality,
                    s.wage_annual
                )
                .unwrap();
            } else {
                writeln!(out, "  {}. {} — vacant", i + 1, name).unwrap();
            }
        }
        let total: i64 = state.pc_personal_staff.iter().map(|s| s.wage_annual).sum();
        writeln!(
            out,
            "  Total staff wages: {total}k/yr   [1-5] manage role   [B] Back"
        )
        .unwrap();

        let choice = prompt_or_exit(lines, out, ">");
        let idx: usize = match choice.trim().parse::<usize>() {
            Ok(n) if (1..=NUM_PERSONAL_ROLES).contains(&n) => n - 1,
            _ => return state,
        };
        let cur = state.pc_personal_staff[idx];
        if cur.quality > 0 {
            writeln!(
                out,
                "  Fire {} (quality {})? [y/N]",
                PERSONAL_ROLE_NAMES[idx], cur.quality
            )
            .unwrap();
            if matches!(
                prompt_or_exit(lines, out, ">")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "y" | "yes"
            ) {
                state.pc_personal_staff[idx] = PersonalStaff::default();
                refresh_staff_mods(&mut state);
                writeln!(out, "  Staff member released.").unwrap();
            }
        } else {
            // Candidate market: one deterministic candidate per role per season.
            let role_tag = (idx as u64 + 1) * 0x9E37;
            let mut rng =
                GoatRng::new(state.world_seed ^ ((state.season_number as u64) << 24) ^ role_tag);
            let quality = rng.next_range_u64(40, 95) as u8;
            let wage = quality as i64 * 2;
            writeln!(
                out,
                "  Candidate for {}: quality {}, asks {}k/yr. Hire? [y/N]",
                PERSONAL_ROLE_NAMES[idx], quality, wage
            )
            .unwrap();
            if matches!(
                prompt_or_exit(lines, out, ">")
                    .trim()
                    .to_ascii_lowercase()
                    .as_str(),
                "y" | "yes"
            ) {
                state.pc_personal_staff[idx] = PersonalStaff {
                    quality,
                    wage_annual: wage,
                };
                refresh_staff_mods(&mut state);
                writeln!(out, "  Hired! Wages are deducted at season end.").unwrap();
            }
        }
    }
}

// ── Academy (U21) start (local Phase B) ───────────────────────────────────────

/// One academy (U21) week: the PC plays a youth match (interactive or auto)
/// instead of the league fixture, builds hype, and may break through to the
/// first team. The league round still resolves — the first team plays without
/// him (neutral PC contribution).
#[allow(clippy::too_many_arguments)]
fn run_academy_round(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    play_interactive: bool,
    beat_lib: &BeatLibrary,
    pc_traits: PlayerTraits,
    world: &WorldGenesis,
) -> WorldState {
    use goat_core::week::apply_academy_match;

    let _pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return state,
    };
    let round = state.season_round as usize;
    let season = state.season_number;
    let div_idx = state.pc_div_idx as usize;
    let pc_club_id = state.pc_club_idx as usize;
    let world_seed = state.world_seed;
    let div_clubs = &world.leagues[div_idx].clubs;
    let club_str = world.clubs[pc_club_id].strength;

    // U21 opponent: another club's youth side from the same division.
    let match_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xACA_DE11;
    let mut match_rng = GoatRng::new(match_seed);
    let opp_pos = (club_div_pos_in(div_clubs, pc_club_id) + 1 + (round % (CLUBS_PER_DIV - 1)))
        % CLUBS_PER_DIV;
    let opp_id = div_clubs[opp_pos];
    let opp_name = format!("{} U21", world.clubs[opp_id].name);
    let own_u21 = club_str.saturating_sub(12).max(20);
    let opp_u21 = club_str.saturating_sub(18).max(15);

    writeln!(
        out,
        "\n  ACADEMY — {} U21 vs {}",
        world.clubs[pc_club_id].name, opp_name
    )
    .unwrap();

    let ref_personality = {
        let mut rp_rng = GoatRng::new(match_seed ^ 0xBADCAFE);
        RefPersonality::from_rng(&mut rp_rng)
    };
    let view = state.pc_display_view();
    let make_setup = |view: &goat_core::player::PlayerView| MatchSetup {
        player_role: PrimaryPosition::from_u8(state.pc_position)
            .unwrap_or(PrimaryPosition::ST)
            .default_role(),
        player_attrs: view.current,
        player_familiarity: view.familiarity,
        own_profile: goat_core::tactical::TacticalProfile::derive(
            own_u21,
            pc_club_id as u32,
            world_seed,
        ),
        opp_profile: goat_core::tactical::TacticalProfile::derive(
            opp_u21,
            opp_id as u32,
            world_seed,
        ),
        opp_name: static_name(&opp_name),
        form: state.pc_form,
        player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
            .to_int()
            .clamp(1, 99) as u8,
        ref_personality,
        dirty_rep: state.pc_discipline_rep,
        player_traits: pc_traits,
        staff_mods: goat_world::staff::club_staff_mods(own_u21),
        // Academy matches get synthetic U21 sheets (real U21 rosters are not
        // modelled — the population tracks first-team squads only).
        own_squad: goat_match::squad::SquadSheet::stub(
            own_u21,
            match_seed ^ 0xACAD_0001,
            (4, 3, 3),
        ),
        opp_squad: goat_match::squad::SquadSheet::stub(
            opp_u21,
            match_seed ^ 0xACAD_0002,
            (4, 3, 3),
        ),
        sub_context: None,
    };

    let result = if play_interactive {
        let mut ms = start_match_unified(beat_lib, make_setup(&view), &mut match_rng);
        let mut shown_moments = 0usize;
        while !ms.is_complete {
            for m in ms
                .moments
                .iter()
                .skip(shown_moments)
                .filter(|m| !m.is_action)
            {
                writeln!(out, " {:>2}'  {}", m.minute, m.outcome_text).unwrap();
            }
            shown_moments = ms.moments.len();
            render_beat(out, &ms);
            if ms.final_result.is_some() {
                break;
            }
            let choice_idx = read_choice(
                lines,
                out,
                ms.current_beat().map(|b| b.choices.len()).unwrap_or(1),
            );
            ms = advance_beat(ms, choice_idx, beat_lib, &mut match_rng);
        }
        ms.final_result.unwrap_or_else(|| {
            auto_play_match_unified(beat_lib, make_setup(&view), &mut GoatRng::new(match_seed))
        })
    } else {
        auto_play_match_unified(beat_lib, make_setup(&view), &mut match_rng)
    };

    render_match_result(out, &result, &opp_name);

    // Match load still costs energy and builds role familiarity.
    state = reduce(
        state,
        Intent::ApplyMatchResult {
            familiarity_xp: result.familiarity_xp,
            energy_cost: Fixed::from_int(25),
            injury_weeks: None,
        },
        &mut GoatRng::new(0),
    );

    // Breakthrough check (multi-factor: performance, age, fit, hype).
    let view = state.pc_display_view();
    let best_fam = view.familiarity.iter().map(|&t| t as u8).max().unwrap_or(0);
    let age_years = view.age_weeks / 52;
    let mut bt_rng = GoatRng::new(match_seed ^ 0xB12A_9000);
    let promoted = apply_academy_match(
        &mut state,
        result.player_output,
        age_years,
        best_fam,
        &mut bt_rng,
    );
    let avg = 50 + state.pc_academy_hype / state.pc_academy_matches.max(1) as i32;
    writeln!(
        out,
        "  Academy: {} U21 match(es), avg output {}, hype {}.",
        state.pc_academy_matches, avg, state.pc_academy_hype
    )
    .unwrap();
    if promoted {
        writeln!(
            out,
            "\n  ★ BREAKTHROUGH! The first team calls — you are promoted from the academy! ★"
        )
        .unwrap();
    }

    // The league round resolves without the PC (neutral contribution).
    let all_fixtures = round_fixtures(world_seed, season, div_idx, div_clubs, round);
    let sim_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xfeed;
    let mut sim_rng = GoatRng::new(sim_seed);
    let mut round_results: Vec<(u8, u8, u32, u32)> = Vec::new();
    for f in &all_fixtures {
        let (gf, ga) = sim_team_match_shared(
            world.clubs[f.home].strength,
            world.clubs[f.away].strength,
            &mut sim_rng,
        );
        let h_pos = club_div_pos_in(div_clubs, f.home) as u8;
        let a_pos = club_div_pos_in(div_clubs, f.away) as u8;
        round_results.push((h_pos, a_pos, gf, ga));
    }
    reduce(
        state,
        Intent::ApplyRoundResult {
            competition_id: LEAGUE_COMPETITION_ID,
            pc_goals: 0,
            pc_assists: 0,
            pc_decisive_count: 0,
            pc_clutch_count: 0,
            fixture_importance: goat_calendar::FixtureImportance::League,
            pc_output: 50,
            pc_result: 0,
            round_results,
            rest_weeks: goat_world::rest_weeks_after_round(round),
            week_ends: goat_world::week_ends_after_round(round),
        },
        &mut GoatRng::new(0),
    )
}

// ── Table display ─────────────────────────────────────────────────────────────
// ── Table display ─────────────────────────────────────────────────────────────
fn render_table(out: &mut impl Write, state: &WorldState, world: &WorldGenesis) {
    let div_idx = state.pc_div_idx as usize;
    let div_club_ids = &world.leagues[div_idx].clubs;
    let table = Table::from_raw(&state.table_raw, div_club_ids);
    let sorted = table.sorted();
    let pc_club_id = state.pc_club_idx as usize;

    writeln!(
        out,
        "\n  {} — Round {}",
        world.leagues[div_idx].name, state.season_round
    )
    .unwrap();
    writeln!(
        out,
        "  {:<22} {:>3} {:>3} {:>3} {:>3} {:>4} {:>4} {:>4}",
        "Club", "Pl", "W", "D", "L", "GF", "GA", "Pts"
    )
    .unwrap();
    writeln!(out, "  {}", "─".repeat(52)).unwrap();
    for e in &sorted {
        let marker = if e.club_id == pc_club_id { "►" } else { " " };
        writeln!(
            out,
            " {}{:<22} {:>3} {:>3} {:>3} {:>3} {:>4} {:>4} {:>4}",
            marker,
            world.clubs[e.club_id].name,
            e.played(),
            e.w,
            e.d,
            e.l,
            e.gf,
            e.ga,
            e.points()
        )
        .unwrap();
    }
}

// ── Season review ─────────────────────────────────────────────────────────────

fn render_season_review(
    out: &mut impl Write,
    state: &WorldState,
    view: &PlayerView,
    world: &WorldGenesis,
) {
    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(
        out,
        "║  SEASON {} REVIEW                             ║",
        state.season_number
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();

    let div_idx = state.pc_div_idx as usize;
    let div_club_ids = &world.leagues[div_idx].clubs;
    let table = Table::from_raw(&state.table_raw, div_club_ids);
    let pos = table.position_of(state.pc_club_idx as usize);

    writeln!(
        out,
        "║  {}: finished {}th in {}",
        state.pc_club, pos, world.leagues[div_idx].name
    )
    .unwrap();
    writeln!(
        out,
        "║  Your season: {} matches  {} goals  {} assists  Output avg: {}",
        state.pc_season_matches,
        state.pc_season_goals,
        state.pc_season_assists,
        if state.pc_season_matches > 0 {
            state.pc_season_output / state.pc_season_matches as i32
        } else {
            0
        }
    )
    .unwrap();
    writeln!(
        out,
        "║  Form: {}  Age: {}y{}w",
        state.pc_form.to_int(),
        view.age_weeks / 52,
        view.age_weeks % 52
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  FINAL TABLE                                 ║").unwrap();

    let sorted = table.sorted();
    let pc_club_id = state.pc_club_idx as usize;
    for (rank, e) in sorted.iter().enumerate() {
        let marker = if e.club_id == pc_club_id { "►" } else { " " };
        writeln!(
            out,
            "║ {}{:2}. {:<20} {:2}pts {:2}GD",
            marker,
            rank + 1,
            world.clubs[e.club_id].name,
            e.points(),
            e.goal_diff()
        )
        .unwrap();
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
}

// ── Legacy + Pantheon ─────────────────────────────────────────────────────────

fn build_legacy_evidence(state: &WorldState) -> LegacyEvidence {
    LegacyEvidence {
        career_goals: state.pc_career_goals,
        career_matches: state.pc_career_matches,
        career_output_sum: state.pc_career_output_sum,
        best_season_avg_output: state.pc_best_season_avg_output,
        seasons_played: state.pc_seasons_played,
        decisive_moments: state.pc_decisive_moments,
        player_of_year_wins: state.pc_player_of_year_wins,
        league_titles: state.pc_league_titles,
        clubs_served: state.pc_clubs_served,
        longest_club_tenure: state.pc_longest_club_tenure,
        career_standout_matches: state.pc_career_standout_matches,
        career_best_ovr: state.pc_career_best_ovr,
        career_transfer_requests: state.pc_career_transfer_requests,
        career_caps: state.pc_career_caps,
        career_international_goals: state.pc_career_international_goals,
        career_world_cups_won: state.pc_career_world_cups_won,
        career_continental_championships_won: state.pc_career_continental_championships_won,
    }
}

fn render_legacy_screen(out: &mut impl Write, ev: &LegacyEvidence, state: &WorldState) {
    let pc_name = &state.pc_club; // placeholder — use player name
    let axes = compute_axes(ev);
    let rep = compute_reputation(
        state.pc_sporting_rep,
        state.pc_discipline_rep,
        state.pc_club_fan_rep,
    );
    let rankings = all_rankings(ev, &axes);

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(
        out,
        "║  LEGACY — {}   {}",
        rep.label(),
        " ".repeat(25_usize.saturating_sub(rep.label().len()))
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  CAREER EVIDENCE                             ║").unwrap();
    writeln!(
        out,
        "║  Goals: {:4}   Matches: {:4}   Seasons: {:2}   ║",
        ev.career_goals, ev.career_matches, ev.seasons_played
    )
    .unwrap();
    writeln!(
        out,
        "║  League titles: {:2}   POTY wins: {:2}          ║",
        ev.league_titles, ev.player_of_year_wins
    )
    .unwrap();
    writeln!(
        out,
        "║  Decisive moments: {:2}   Clubs: {:2}           ║",
        ev.decisive_moments, ev.clubs_served
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  LEGACY AXES                                 ║").unwrap();
    let arr = axes.as_array();
    for (i, &name) in AXIS_NAMES.iter().enumerate() {
        let val = arr[i].to_int();
        let bar = "█".repeat((val as usize) / 10).to_string()
            + &"░".repeat(10 - (val as usize / 10).min(10));
        writeln!(out, "║  {:<14} {:>3}  {}  ║", name, val, bar).unwrap();
    }
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  REPUTATION                                  ║").unwrap();
    writeln!(
        out,
        "║  Sporting:{:3}  Character:{:3}  Club Fan:{:3}  ║",
        rep.sporting.to_int(),
        rep.character.to_int(),
        rep.club_fan.to_int()
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  PANTHEON RANKINGS                           ║").unwrap();
    for (i, (score, rank, total)) in rankings.iter().enumerate() {
        writeln!(
            out,
            "║  {:<28} {:>3}/100  #{}/{}  ║",
            SCHOOLS[i].name,
            score.to_int(),
            rank,
            total
        )
        .unwrap();
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
    let _ = pc_name;

    // Career totals/Pantheon scores are batched at season end (docs/CALENDAR.md's
    // season-boundary pipeline) — mid-season they're intentionally frozen, but
    // nothing told the player that (playtest finding).
    if state.season_round < ROUNDS_PER_SEASON as u32 {
        writeln!(
            out,
            "  (Career totals and Pantheon scores update at season end — Round {}/{} so far.)",
            state.season_round, ROUNDS_PER_SEASON
        )
        .unwrap();
    }
}

fn run_awards_and_pundits(
    out: &mut impl Write,
    mut state: WorldState,
    view: &PlayerView,
    world: &WorldGenesis,
) -> WorldState {
    let season = state.season_number;
    let world_seed = state.world_seed;
    let pc_name = &view.name;
    let pc_club = state.pc_club.clone();

    let season_avg = if state.pc_season_matches > 0 {
        state.pc_season_output / state.pc_season_matches as i32
    } else {
        0
    };

    // Compute awards.
    let poty = compute_player_of_year(
        pc_name,
        season_avg,
        state.pc_season_goals,
        season,
        world_seed,
    );
    let boot = compute_golden_boot(pc_name, state.pc_season_goals, season, world_seed);

    // Render awards night.
    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(
        out,
        "║  AWARDS NIGHT — Season {}                     ║",
        season
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();

    for award in [&poty, &boot] {
        let marker = if award.pc_won { "★ WON" } else { "  " };
        writeln!(out, "║  {}  {:<28}         ║", marker, award.award_name).unwrap();
        writeln!(out, "║    Winner: {:<34}║", award.winner_name).unwrap();
        if let Some(ref ru) = award.runner_up_name {
            writeln!(out, "║    Runner-up: {:<31}║", ru).unwrap();
        }
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();

    let player_of_year_won = poty.pc_won;

    // Compute finish position for legacy/rep update.
    let div_idx = state.pc_div_idx as usize;
    let div_clubs = &world.leagues[div_idx].clubs;
    let table = goat_world::Table::from_raw(&state.table_raw, div_clubs);
    let finish_pos = table.position_of(state.pc_club_idx as usize) as u32;
    let won_title = finish_pos == 1;

    // Update reputation.
    let new_sporting = update_sporting_rep(state.pc_sporting_rep, season_avg, finish_pos);
    let new_club_fan = update_club_fan_rep(
        state.pc_club_fan_rep,
        state.pc_longest_club_tenure,
        season_avg,
        state.pc_clubs_served,
    );

    // Capture before moving state into reduce.
    let s_goals = state.pc_season_goals;
    let s_assists = state.pc_season_assists;
    let s_matches = state.pc_season_matches;
    let s_output = state.pc_season_output;
    let s_standout_matches = state.pc_season_standout_matches;
    let s_transfer_requests = state.pc_season_transfer_requests;
    let s_caps = state.pc_season_caps;
    let s_international_goals = state.pc_season_international_goals;
    let s_world_cups_won = state.pc_season_world_cups_won;
    let s_continental_championships_won = state.pc_season_continental_championships_won;
    let s_decisive_moments = state.pc_season_decisive_moments;
    let s_clutch_index = state.pc_season_clutch_index;

    // Update legacy evidence via intent.
    state = reduce(
        state,
        Intent::ApplySeasonEndLegacy {
            season_goals: s_goals,
            season_assists: s_assists,
            season_matches: s_matches,
            season_output_sum: s_output,
            won_title,
            player_of_year: player_of_year_won,
            finish_position: finish_pos,
            decisive_moments: s_decisive_moments,
            season_clutch_index: s_clutch_index,
            new_sporting_rep: new_sporting,
            new_club_fan_rep: new_club_fan,
            season_standout_matches: s_standout_matches,
            season_transfer_requests: s_transfer_requests,
            // National-team call-ups (Design round 2, Doc B §B.3) and tournaments
            // (Design round 4, Slice 4) are now live-dispatched from `national_dispatch`
            // (see its doc comment) — these season-live accumulators are real.
            season_caps: s_caps,
            season_international_goals: s_international_goals,
            season_world_cups_won: s_world_cups_won,
            season_continental_championships_won: s_continental_championships_won,
        },
        &mut GoatRng::new(0),
    );

    // Pundit reactions.
    let ev = build_legacy_evidence(&state);
    let axes = compute_axes(&ev);
    let rankings = all_rankings(&ev, &axes);

    writeln!(out, "\n  --- THE PUNDITS ---").unwrap();
    // Slice 4 (round 6): the season's aggregate pundit impact on Sporting
    // reputation — per-school average of tier-scaled sentiment deltas, summed
    // across the 4 schools. Computed from the post-legacy rankings, applied
    // additively AFTER ApplySeasonEndLegacy (which already overwrote
    // pc_sporting_rep with the performance-only value) via its own intent.
    let school_ranks: Vec<usize> = rankings.iter().map(|&(_, rank, _)| rank).collect();
    let total_pundit_delta =
        goat_meta::pundits::season_pundit_rep_delta(&school_ranks, state.world_seed);

    for (pundit_idx, pundit) in PUNDITS.iter().enumerate() {
        // Round 6 Slice 3: the credibility tier is computed here, at the one
        // live comment call site (never stored on the const struct, never
        // persisted — Slice 2.2). Shown in the byline (Slice 3.2) and consumed
        // by the Reputation-impact wiring (Slice 4).
        let tier = goat_meta::pundits::tier_for(pundit_idx, state.world_seed);
        let ctx = PunditContext::Season {
            goals: state.pc_season_goals,
            matches: state.pc_season_matches,
            avg_output: season_avg,
            finish_pos,
        };
        let comment = pundit_comment(pundit, &axes, &ctx, pc_name, &pc_club, season);
        writeln!(
            out,
            "\n  {} ({}) [{}]:",
            pundit.name,
            pundit.role,
            tier.name()
        )
        .unwrap();
        // Word-wrap at ~60 chars
        let words: Vec<&str> = comment.split_whitespace().collect();
        let mut line = String::from("  \"");
        for word in words {
            if line.len() + word.len() > 62 {
                writeln!(out, "{}\"", line).unwrap();
                line = String::from("   ");
            }
            line.push(' ');
            line.push_str(word);
        }
        if !line.trim().is_empty() {
            writeln!(out, "{}\"", line).unwrap();
        }
    }

    if total_pundit_delta != 0 {
        writeln!(
            out,
            "\n  (Pundit chatter nudges your sporting reputation by {:+}.)",
            total_pundit_delta
        )
        .unwrap();
        state = reduce(
            state,
            Intent::ApplyPunditReputationImpact {
                sporting_rep_delta: total_pundit_delta,
            },
            &mut GoatRng::new(0),
        );
    }

    state
}

// ── Phase 8: Transfer window + contract ──────────────────────────────────────

fn generate_transfer_offers(
    state: &WorldState,
    view: &PlayerView,
    world: &WorldGenesis,
) -> Vec<(usize, u8, i64, u32)> {
    // Returns Vec of (club_idx, div_idx, wage_offer, length)
    use goat_rng::RngSource;
    use goat_world::scout::scout_estimate;
    let age = view.age_weeks / 52;
    let mut rng = GoatRng::new(state.world_seed ^ ((state.season_number as u64) << 32) ^ 0xA11BEEF);
    // Clubs scout OBSERVED performance (form + this season's average output),
    // never the hidden attributes — and sometimes they read it wrong. NOTE:
    // this must be the per-match AVERAGE, mirroring best_season_avg_output —
    // the cumulative season SUM (~1800 for a full season) saturates
    // scout_estimate's 1..99 clamp, leaving every regular scouted at 99.
    let season_avg = if state.pc_season_matches > 0 {
        (state.pc_season_output / state.pc_season_matches as i32).clamp(0, 100)
    } else {
        0
    };
    let observed = (state.pc_form.to_int() + season_avg) / 2;
    let scouted = scout_estimate(observed, &mut rng);
    // Only generate offers if the scouted level impresses and age < 34
    if scouted < 55 || age >= 34 {
        return Vec::new();
    }
    let n_offers = rng.next_range_u64(0, 2) as usize; // 0-2 offers
    let mut offers = Vec::new();
    let num_leagues = world.leagues.len() as u64;
    for _ in 0..n_offers {
        // Merit-based scouting: sample a few candidate clubs from other divisions
        // and prefer whichever one's strength best matches the scouted level — a
        // heavily-scouted player draws interest from stronger sides, not a
        // uniformly random one. One runner-up slot (20% of the time) keeps some
        // noise so it's not a deterministic strength-matcher.
        const CANDIDATES: usize = 3;
        let mut best: Option<(usize, usize, i32)> = None; // (club_id, div_idx, gap)
        let mut runner_up: Option<(usize, usize, i32)> = None;
        for _ in 0..CANDIDATES {
            let cand_div =
                ((state.pc_div_idx as u64 + 1 + rng.next_range_u64(0, 2)) % num_leagues) as usize;
            let cand_pos =
                rng.next_range_u64(0, (world.leagues[cand_div].clubs.len() - 1) as u64) as usize;
            let cand_id = world.leagues[cand_div].clubs[cand_pos];
            if cand_id == state.pc_club_idx as usize {
                continue;
            }
            let gap = (world.clubs[cand_id].strength as i32 - scouted).abs();
            match best {
                Some((_, _, best_gap)) if gap >= best_gap => {
                    runner_up = Some((cand_id, cand_div, gap))
                }
                _ => {
                    runner_up = best;
                    best = Some((cand_id, cand_div, gap));
                }
            }
        }
        let picked = if rng.next_range_u64(0, 99) < 80 {
            best.or(runner_up)
        } else {
            runner_up.or(best)
        };
        let Some((club_id, target_div, _)) = picked else {
            continue;
        };
        let target_strength = world.clubs[club_id].strength;
        // Wage follows the scouted level — an overrated player gets overpaid.
        // A personal agent negotiates the number up.
        let agent_q =
            state.pc_personal_staff[goat_core::staff::PersonalRole::Agent as usize].quality as i64;
        let wage_offer = (state.pc_wage_annual
            + (target_strength as i64 * 2)
            + (scouted as i64 - 50) * 3
            + rng.next_range_u64(0, 50) as i64)
            * (100 + agent_q / 4)
            / 100;
        let length = 2 + rng.next_range_u64(0, 2) as u32;
        offers.push((club_id, target_div as u8, wage_offer, length));
    }
    offers
}

fn run_transfer_window(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    view: &PlayerView,
    world: &WorldGenesis,
) -> WorldState {
    let offers = generate_transfer_offers(&state, view, world);
    if offers.is_empty() {
        // Check if player wants to agitate
        if state.pc_power_ladder > 0 || state.pc_contract_seasons_left == 0 {
            writeln!(out, "\n  No transfer offers this window.").unwrap();
        }
        return state;
    }

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(out, "║  TRANSFER WINDOW                             ║").unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    for (i, &(club_id, div_idx, wage, length)) in offers.iter().enumerate() {
        let stars = "*".repeat((world.clubs[club_id].strength as usize / 20).clamp(1, 5));
        writeln!(
            out,
            "║  {}. {:22} ({}) £{}/yr {}yr  ║",
            i + 1,
            world.clubs[club_id].name,
            world.leagues[div_idx as usize].name,
            wage,
            length
        )
        .unwrap();
        let _ = stars;
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
    writeln!(
        out,
        "  [1-{}] Accept offer  [N] Stay  [A] Agitate",
        offers.len()
    )
    .unwrap();
    write!(out, "  > ").unwrap();
    out.flush().unwrap();

    if let Some(Ok(l)) = lines.next() {
        let l = l.trim().to_ascii_uppercase();
        if l == "A" {
            writeln!(out, "  You agitate for a move. Character rep takes a hit.").unwrap();
            state = reduce(state, Intent::AgitateForTransfer, &mut GoatRng::new(0));
        } else if let Ok(n) = l.parse::<usize>() {
            if n >= 1 && n <= offers.len() {
                let (club_id, div_idx, wage, length) = offers[n - 1];
                let club = &world.clubs[club_id];
                writeln!(
                    out,
                    "  TRANSFER COMPLETE: {} → {}",
                    state.pc_club, club.name
                )
                .unwrap();
                let agent_q = state.pc_personal_staff
                    [goat_core::staff::PersonalRole::Agent as usize]
                    .quality as i64;
                // Fee reflects what the selling club can actually extract: years
                // left on contract (leverage — an out-of-contract star walks for
                // free, no fee owed), age (resale value peaks young and fades),
                // and current form. Previously a flat function of the old club's
                // strength alone, regardless of any of that.
                let age = view.age_weeks / 52;
                let contract_years = state.pc_contract_seasons_left.min(3) as i64;
                let age_factor = (120 - (age as i64 - 23).max(0) * 4).clamp(40, 120);
                let form_factor = state.pc_form.to_int().clamp(20, 100) as i64;
                let fee_bonus = if contract_years == 0 {
                    0
                } else {
                    world.clubs[state.pc_club_idx as usize].strength as i64
                        * contract_years
                        * age_factor
                        / 100
                        * form_factor
                        / 100
                        * (100 + agent_q / 2)
                        / 100
                };
                state = reduce(
                    state,
                    Intent::ExecuteTransfer {
                        to_club_idx: club_id as u16,
                        to_div_idx: div_idx,
                        new_wage: wage,
                        new_length: length,
                        new_club_name: club.name.clone(),
                        facilities_mult: club.facilities_mult(),
                        staff_mods: goat_world::staff::club_staff_mods(club.strength),
                        fee_bonus,
                    },
                    &mut GoatRng::new(0),
                );
            }
        }
    }
    state
}

fn run_contract_negotiation(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    view: &PlayerView,
) -> WorldState {
    // PA2 M1.5: the manager's trust feeds the renewal offer — a trusted player
    // is one the club wants to keep (±10k at the extremes). Current quality
    // (OVR) and age now shape both the wage bump and how long a term the club
    // is willing to commit to — previously wage ignored OVR entirely and length
    // was a flat 2 seasons whether the player was 18 or 35.
    let age = view.age_weeks / 52;
    let current_ovr = ovr(&view.current, view.primary_position).to_int() as i64;
    let new_wage = state.pc_wage_annual
        + (state.pc_form.to_int() as i64 / 10) * 5
        + (current_ovr - 50).max(0) * 3
        + (state.pc_manager_trust as i64 - 50) / 5;
    let new_length: u32 = match age {
        ..=23 => 4,
        24..=27 => 3,
        28..=31 => 2,
        _ => 1,
    };

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(out, "║  CONTRACT RENEWAL — {}  ║", state.pc_club).unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(
        out,
        "║  Offer: £{}/yr × {} seasons               ║",
        new_wage, new_length
    )
    .unwrap();
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
    writeln!(
        out,
        "  [Y] Accept   [N] Decline (become free agent next window)"
    )
    .unwrap();
    write!(out, "  > ").unwrap();
    out.flush().unwrap();

    if let Some(Ok(l)) = lines.next() {
        if l.trim().eq_ignore_ascii_case("Y") {
            let club_idx = state.pc_club_idx;
            state = reduce(
                state,
                Intent::AcceptContract {
                    new_wage,
                    new_length,
                    new_club_idx: club_idx,
                },
                &mut GoatRng::new(0),
            );
            writeln!(out, "  Contract renewed.").unwrap();
        } else {
            writeln!(out, "  No renewal signed. You're out of contract.").unwrap();
            // Contract stays at 0 — player is "free" but stays until a move happens
        }
    }
    state
}

// ── Phase 9: Peer cohort helpers ──────────────────────────────────────────────

/// Build the PC's generation cohort from the generated world: names come from
/// the deterministic `name_from_seed` pool, nationality is the PC's division's
/// nation, and each peer is anchored to a real club slot in the PC's division
/// (mixed into its seed, since `PeerState` carries no club field).
fn build_peer_cohort(
    world_seed: u64,
    world: &WorldGenesis,
    pc_div_idx: usize,
) -> Vec<goat_core::state::PeerState> {
    use goat_rng::RngSource;
    use goat_world::history::name_from_seed;

    let nat = world
        .nation_name(world.leagues[pc_div_idx].nation)
        .to_string();
    let div = &world.leagues[pc_div_idx].clubs;
    let mut rng = GoatRng::new(world_seed ^ 0xC0_CA_FE_BE_EF_u64);
    (0..8)
        .map(|_| {
            let seed = rng.next_u64();
            let club_id = div[rng.next_range_u64(0, (CLUBS_PER_DIV - 1) as u64) as usize];
            goat_core::state::PeerState {
                seed: seed ^ club_id as u64,
                name: name_from_seed(seed),
                nationality: nat.clone(),
                career_goals: 0,
                career_matches: 0,
                avg_output: 0,
                titles: 0,
            }
        })
        .collect()
}

fn find_rival_candidate(state: &WorldState) -> Option<usize> {
    let pc_avg = if state.pc_career_matches > 0 {
        (state.pc_career_output_sum / state.pc_career_matches as i64) as u8
    } else {
        0
    };
    state
        .pc_peers
        .iter()
        .enumerate()
        .find(|(_, peer)| {
            peer.career_matches >= 80 && (peer.avg_output as i32 - pc_avg as i32).abs() <= 8
        })
        .map(|(i, _)| i)
}

// ── Phase 10: Retirement ──────────────────────────────────────────────────────

fn render_retirement_screen(out: &mut impl Write, state: &WorldState, view: &PlayerView) {
    let age = view.age_weeks / 52;
    let ev = build_legacy_evidence(state);
    let mut axes = compute_axes(&ev);
    // Phase 10: the off-pitch career (fame, character, money) feeds the Icon axis so the
    // schools' verdict reflects the whole person, not just the football.
    axes.icon = goat_meta::icon_axis(
        state.pc_marketability,
        state.pc_character_rep,
        state.pc_sponsor_tier,
        state.pc_bankrupt,
    );
    let rankings = all_rankings(&ev, &axes);
    let rep = compute_reputation(
        state.pc_sporting_rep,
        state.pc_discipline_rep,
        state.pc_club_fan_rep,
    );

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(
        out,
        "║  CAREER OVER — {} retires at {}            ║",
        view.name, age
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(
        out,
        "║  {} seasons  |  {} goals  |  {} matches      ║",
        ev.seasons_played, ev.career_goals, ev.career_matches
    )
    .unwrap();
    writeln!(
        out,
        "║  {} league titles  |  {} Player of the Year  ║",
        ev.league_titles, ev.player_of_year_wins
    )
    .unwrap();
    writeln!(
        out,
        "║  Reputation: {}                              ║",
        rep.label()
    )
    .unwrap();
    writeln!(
        out,
        "║  Savings: £{}k                               ║",
        state.pc_savings
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  THE SCHOOLS DELIVER THEIR FINAL VERDICT     ║").unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    for (i, &(score, rank, total)) in rankings.iter().enumerate() {
        writeln!(
            out,
            "║  {:<28}  {:>3}/100  #{}/{}  ║",
            SCHOOLS[i].name,
            score.to_int(),
            rank,
            total
        )
        .unwrap();
    }
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    if let Some(rival_idx) = state.pc_rival_idx {
        let rival = &state.pc_peers[rival_idx];
        writeln!(out, "║  Your generation's debate: you vs {}  ║", rival.name).unwrap();
        writeln!(out, "║  The argument will outlast both of you.      ║").unwrap();
    } else {
        writeln!(out, "║  No rival emerged. You reigned alone.        ║").unwrap();
        writeln!(out, "║  Some schools will apply the weak-era note.  ║").unwrap();
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
    writeln!(
        out,
        "\n  Your career has entered the pantheon. The debate is the ending."
    )
    .unwrap();
}

// ── Save / Load ───────────────────────────────────────────────────────────────

/// One line per slot: `"  [3] Alex Turner — S4, age 24"` when occupied,
/// `"  [3] <empty>"` when not.
fn render_slot_picker(out: &mut impl Write, slots: &[SaveSlotSummary]) {
    for s in slots {
        if s.occupied {
            writeln!(
                out,
                "  [{}] {} — S{}, age {}",
                s.slot,
                s.pc_name,
                s.season_number,
                s.pc_age_weeks / 52
            )
            .unwrap();
        } else {
            writeln!(out, "  [{}] <empty>", s.slot).unwrap();
        }
    }
}

/// Reads a single digit `1..=NUM_SLOTS`. `Q`/blank cancels (`None`); anything else
/// reprompts instead of silently dropping back to the caller.
fn prompt_slot_choice(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
) -> Option<u8> {
    loop {
        let s = prompt_or_exit(
            lines,
            out,
            &format!("Slot (1-{NUM_SLOTS}, blank/Q to cancel)"),
        );
        let t = s.trim();
        if t.is_empty() || t.eq_ignore_ascii_case("q") {
            return None;
        }
        match t.parse::<u8>() {
            Ok(n) if (1..=NUM_SLOTS).contains(&n) => return Some(n),
            _ => writeln!(
                out,
                "  Please enter a slot number 1-{NUM_SLOTS}, or Q to cancel."
            )
            .unwrap(),
        }
    }
}

fn run_save(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    state: &WorldState,
    session: &mut goat_world::session::SimulationSession,
) {
    let Some(_pc_id) = state.pc_player_id else {
        return;
    };

    let slots = list_slots(SAVE_DIR, NUM_SLOTS);
    render_slot_picker(out, &slots);
    let Some(slot) = prompt_slot_choice(lines, out) else {
        writeln!(out, "  Save cancelled.").unwrap();
        return;
    };

    let summary = &slots[(slot - 1) as usize];
    if summary.occupied {
        write!(
            out,
            "  Slot {slot} has a save ({}, S{}). Overwrite? [Y/N] ",
            summary.pc_name, summary.season_number
        )
        .unwrap();
        out.flush().unwrap();
        match lines.next() {
            Some(Ok(l)) if l.trim().eq_ignore_ascii_case("y") => {}
            _ => {
                writeln!(out, "  Save cancelled.").unwrap();
                return;
            }
        }
    }

    let view = state.pc_display_view();
    let data = from_world_state_with_session(state, &view, session);
    match save_to_file(&data, slot_path(SAVE_DIR, slot)) {
        Ok(()) => writeln!(out, "  Saved to slot {slot}.").unwrap(),
        Err(e) => writeln!(out, "  Save failed: {e}").unwrap(),
    }
}

// ── Set routine ───────────────────────────────────────────────────────────────

fn run_set_routine(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    state: WorldState,
) -> WorldState {
    writeln!(out, "\n--- SET TRAINING ROUTINE ---").unwrap();
    writeln!(
        out,
        "Pick up to 4 attributes to focus on (by number, comma-separated):"
    )
    .unwrap();
    let attr_list = [
        AttrId::Finishing,
        AttrId::LongShots,
        AttrId::ShotPower,
        AttrId::ShortPassing,
        AttrId::Vision,
        AttrId::Crossing,
        AttrId::CloseControl,
        AttrId::BallControl,
        AttrId::Agility,
        AttrId::StandingTackle,
        AttrId::Marking,
        AttrId::Interceptions,
        AttrId::Strength,
        AttrId::Stamina,
        AttrId::Composure,
        AttrId::Acceleration,
        AttrId::SprintSpeed,
        AttrId::Heading,
    ];
    for (i, a) in attr_list.iter().enumerate() {
        write!(out, "  {:2}. {:<18}", i + 1, ATTR_NAMES[*a as usize]).unwrap();
        if (i + 1) % 3 == 0 {
            writeln!(out).unwrap();
        }
    }
    writeln!(out).unwrap();

    let focus_attrs = {
        let s = prompt_or_exit(lines, out, "Attr numbers (e.g. 1,7,9) or Enter to clear");
        if s.trim().is_empty() {
            vec![]
        } else {
            s.split(',')
                .filter_map(|t| t.trim().parse::<usize>().ok())
                .filter(|&n| n >= 1 && n <= attr_list.len())
                .take(4)
                .map(|n| attr_list[n - 1])
                .collect()
        }
    };

    writeln!(out, "Intensity:  1. Low   2. Medium (default)   3. High").unwrap();
    let intensity_input = prompt_or_exit(lines, out, "Choice [1-3]");
    let intensity = match intensity_input.trim() {
        "1" => Intensity::Low,
        "3" => Intensity::High,
        _ => Intensity::Medium,
    };

    let routine = Routine {
        focus_attrs,
        intensity,
    };
    writeln!(
        out,
        "  Routine set: {} intensity, {} focus attrs.",
        routine.intensity.name(),
        routine.focus_attrs.len()
    )
    .unwrap();
    reduce(state, Intent::SetRoutine { routine }, &mut GoatRng::new(0))
}

// ── Rendering ─────────────────────────────────────────────────────────────────

/// Interior width of the standard box (matching the `╔══...══╗` borders, which
/// are 48 columns total: 1 border char + 46 interior + 1 border char).
const BOX_WIDTH: usize = 46;

/// Truncate `text` to at most `max_chars` *characters* (not bytes — multi-byte
/// glyphs like emoji or accented letters must count as one), breaking at the
/// last word boundary within budget rather than mid-word, and appending `…`
/// when truncation actually occurred.
fn truncate_ellipsis(text: &str, max_chars: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max_chars {
        return text.to_string();
    }
    let budget = max_chars.saturating_sub(1).max(1);
    let mut cut = budget;
    while cut > 0 && !chars[cut - 1].is_whitespace() {
        cut -= 1;
    }
    if cut == 0 {
        cut = budget; // no word boundary within budget — hard cut
    }
    let mut truncated: String = chars[..cut].iter().collect();
    while truncated.ends_with(' ') {
        truncated.pop();
    }
    format!("{truncated}…")
}

/// Write one line of box content, clamping/padding it to the box's fixed
/// interior width (`BOX_WIDTH`) so every line closes with a matching `║` —
/// truncating with `…` at a word boundary when content overflows, padding
/// with spaces when it's short. Counts by `chars()`, not byte length, so
/// emoji/accents don't throw off alignment.
fn box_line(out: &mut impl Write, content: &str) {
    let clamped = truncate_ellipsis(content, BOX_WIDTH);
    let pad = BOX_WIDTH.saturating_sub(clamped.chars().count());
    writeln!(out, "║{clamped}{}║", " ".repeat(pad)).unwrap();
}

/// Wrap pre-formatted `items` across as many box lines as needed (starting
/// with `prefix`, continuation lines indented two spaces) so that a variable
/// number of items — e.g. up to 4 training-focus attrs — never gets silently
/// dropped just to fit one line, the way a hard `.take(3)` would.
fn box_lines_wrapped(out: &mut impl Write, prefix: &str, items: &[String], sep: &str) {
    let mut line = prefix.to_string();
    let mut any_on_line = false;
    for item in items {
        let would_be = line.chars().count()
            + if any_on_line { sep.chars().count() } else { 0 }
            + item.chars().count();
        if any_on_line && would_be > BOX_WIDTH {
            box_line(out, &line);
            line = String::from("  ");
            any_on_line = false;
        }
        if any_on_line {
            line.push_str(sep);
        }
        line.push_str(item);
        any_on_line = true;
    }
    box_line(out, &line);
}

fn render_game_sheet(out: &mut impl Write, view: &PlayerView, state: &WorldState) {
    let age_y = view.age_weeks / 52;
    let age_w = view.age_weeks % 52;
    let energy_pct = view.energy.to_int().clamp(0, 100);
    let energy_bars = (energy_pct / 10) as usize;
    let energy_bar = format!(
        "{}{}",
        "█".repeat(energy_bars),
        "░".repeat(10 - energy_bars.min(10))
    );

    let injury_str = if view.injury_weeks > 0 {
        format!("  ⚠ INJURED ({} wks)", view.injury_weeks)
    } else {
        String::new()
    };

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    box_line(
        out,
        &format!("  {}  Age {}y{}w{injury_str}", view.name, age_y, age_w),
    );
    box_line(out, &format!("  Energy {energy_bar} {energy_pct}%"));

    if let Some(c) = state.chronology() {
        let d = c.date(state.pc_epoch_day);
        box_line(
            out,
            &format!("  Date {:02}/{:02}/{}", d.day, d.month, d.year),
        );
    }
    if state.season_number > 0 {
        let round = if state.dated_calendar {
            state
                .next_dated_fixture()
                .map_or(ROUNDS_PER_SEASON as u32, |(round, _)| round as u32 + 1)
        } else {
            state.season_round + 1
        };
        let total = ROUNDS_PER_SEASON as u32;
        let club_name = &state.pc_club;
        let disc_label = match state.pc_discipline_rep {
            0..=30 => "Clean",
            31..=60 => "Neutral",
            61..=80 => "Combative",
            _ => "Enforcer",
        };
        box_line(
            out,
            &format!(
                "  S{} Round {}/{}  {}",
                state.season_number, round, total, club_name
            ),
        );
        box_line(
            out,
            &format!(
                "  Form:{}  Disc:{} 🟨{} (cards)",
                state.pc_form.to_int(),
                disc_label,
                state.pc_yellow_cards_season,
            ),
        );
        for ledger in &state.pc_suspensions {
            let label = competition_label(ledger.competition_id);
            box_line(
                out,
                &format!(
                    "  SUSPENDED — {label} ({} match(es) left)",
                    ledger.matches_remaining
                ),
            );
        }
    }

    // Routine summary — wrapped so up to 4 focus attrs never get truncated
    // away just because their names happen to be long.
    let mut routine_items: Vec<String> = if state.pc_routine.focus_attrs.is_empty() {
        vec!["No focus".to_string()]
    } else {
        let n = state.pc_routine.focus_attrs.len();
        state
            .pc_routine
            .focus_attrs
            .iter()
            .enumerate()
            .map(|(idx, &a)| {
                let name = ATTR_NAMES[a as usize]
                    .split_whitespace()
                    .next()
                    .unwrap_or("?");
                if idx + 1 < n {
                    format!("{name},")
                } else {
                    name.to_string()
                }
            })
            .collect()
    };
    routine_items.push(format!("[{}]", state.pc_routine.intensity.name()));
    box_lines_wrapped(out, "  Routine: ", &routine_items, " ");

    // Last week growth. `to_int()` truncates toward zero, which is 0 for
    // essentially every real week (base growth is sub-1.0/week) — display the
    // raw Fixed value as a decimal instead so real growth is visible.
    let had_growth = state.last_week_growth.iter().any(|&g| g != Fixed::ZERO);
    if had_growth {
        let mut v: Vec<_> = state
            .last_week_growth
            .iter()
            .enumerate()
            .filter(|(_, &g)| g > Fixed::ZERO)
            .collect();
        v.sort_by_key(|&(_, &g)| Reverse(g));
        let items: Vec<String> = v
            .into_iter()
            .map(|(i, &g)| {
                format!(
                    "{} +{:.1}",
                    ATTR_NAMES[i].split_whitespace().next().unwrap_or("?"),
                    g.to_raw() as f64 / 1000.0
                )
            })
            .collect();
        box_lines_wrapped(out, "  Last week: ", &items, "  ");
    }

    let fam = derive_attrs(&view.current);
    let player_ovr = ovr(&view.current, view.primary_position);
    let family_items = vec![
        format!("Pac:{}", fam.pace.to_int()),
        format!("Sho:{}", fam.shooting.to_int()),
        format!("Pas:{}", fam.passing.to_int()),
        format!("Dri:{}", fam.dribbling.to_int()),
        format!("Def:{}", fam.defending.to_int()),
        format!("Phy:{}", fam.physical.to_int()),
    ];
    box_lines_wrapped(
        out,
        &format!("  OVR {}  ", player_ovr.to_int()),
        &family_items,
        " ",
    );
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
}

fn render_player_sheet(
    out: &mut impl Write,
    player: &PlayerView,
    choices: &CreationChoices,
    seed: u64,
    lifestyle: u8,
) {
    let cur = &player.current;
    let fam = &player.familiarity;
    let families = derive_attrs(cur);
    let player_ovr = ovr(cur, player.primary_position);

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(
        out,
        "║  {:<44}║",
        format!("{}  OVR {}", player.name, player_ovr.to_int())
    )
    .unwrap();
    box_line(out, "  OVR is position-weighted, not a simple avg.");
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    if seed > 0 {
        writeln!(
            out,
            "║  Position: {:<10}  Seed: {:<16}║",
            choices.primary_position.name(),
            seed
        )
        .unwrap();
        box_line(
            out,
            &format!(
                "  Nationality: {}  Club: {}",
                choices.nationality, choices.club
            ),
        );
    }
    // Lifestyle is a read-only, emergent readout (bible §8.6) — never a menu pick.
    let lifestyle_label = match lifestyle {
        0 => "Professional",
        2 => "Flashy",
        _ => "Balanced",
    };
    writeln!(out, "║  Lifestyle: {:<34}║", lifestyle_label).unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  ATTRIBUTES (current / potential)            ║").unwrap();
    writeln!(out, "║  ─────────────────────────────────────────── ║").unwrap();

    for (label, family_val, indices) in [
        ("PACE", families.pace, PACE_ATTRS),
        ("SHOOTING", families.shooting, SHOOTING_ATTRS),
        ("PASSING", families.passing, PASSING_ATTRS),
        ("DRIBBLING", families.dribbling, DRIBBLING_ATTRS),
        ("DEFENDING", families.defending, DEFENDING_ATTRS),
        ("PHYSICAL", families.physical, PHYSICAL_ATTRS),
    ] {
        writeln!(
            out,
            "║  {:<10} {:>3}                               ║",
            label,
            family_val.to_int()
        )
        .unwrap();
        for &i in indices {
            writeln!(
                out,
                "║    {:<18} {:>3} / {:>3}               ║",
                ATTR_NAMES[i],
                player.current[i].to_int(),
                player.potential[i].to_int()
            )
            .unwrap();
        }
    }

    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  ROLES                                       ║").unwrap();
    writeln!(out, "║  ─────────────────────────────────────────── ║").unwrap();

    let mut role_rows: Vec<_> = RoleId::ALL
        .iter()
        .map(|&r| {
            let t = fam[r as usize];
            (r, role_rating(cur, r, t), t)
        })
        .collect();
    role_rows.sort_by_key(|b| Reverse(b.1));

    for (role, rat, tier) in &role_rows {
        writeln!(
            out,
            "║  {:<18} {:>3}  ({:<12})       ║",
            role.name(),
            rat.to_int(),
            tier.name()
        )
        .unwrap();
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
}

/// Phase 9 world screen: the seeded pantheon canon + this career's emergent rival.
/// Pure renderer — all data comes from `goat_world` functions; no sim logic here.
fn render_world_screen(out: &mut impl Write, state: &WorldState, world: &WorldGenesis) {
    use goat_world::history::{backfill_history, great_nation_name};
    use goat_world::rival::{crystallise_rival, RivalVerdict};
    let seed = state.world_seed;

    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(out, "║  THE WORLD — Pantheon & Your Generation      ║").unwrap();
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();

    // Backfilled canon of past greats (pure-derivable from the world seed).
    let hist = backfill_history(seed, 30, world);
    writeln!(out, "\n  PANTHEON — past greats of this universe").unwrap();
    writeln!(
        out,
        "  {:<20} {:<9} {:>4} {:>4}",
        "Name", "Nation", "BdOr", "Peak"
    )
    .unwrap();
    writeln!(out, "  {}", "─".repeat(42)).unwrap();
    for g in hist.canon_ranked().iter().take(6) {
        writeln!(
            out,
            "  {:<20} {:<9} {:>4} {:>4}",
            g.name,
            great_nation_name(g.nationality, world),
            g.ballon_dors,
            g.peak_ovr
        )
        .unwrap();
    }

    // Your generation: batch-tick the cohort up to now (orbit residue replayed,
    // PA2 M3 — the rival race sees real deep-sim stats), then crystallise.
    let seasons = state.season_number.max(1);
    let pop = if state.dated_calendar {
        goat_world::orbit::rebuild_population_deep(
            seed,
            state.career_base_year,
            seasons + 1,
            &state.orbit_records,
            &state.npc_match_loads,
            &state.deep_results,
        )
    } else {
        goat_world::orbit::rebuild_population_scheduled(
            seed,
            seasons + 1,
            &state.orbit_records,
            &state.npc_match_loads,
        )
    };
    writeln!(out, "\n  YOUR GENERATION").unwrap();
    match crystallise_rival(&pop, 16 * 52, state.pc_career_goals, state.pc_league_titles) {
        RivalVerdict::Rival {
            name,
            peer_goals,
            peer_titles,
            ..
        } => writeln!(
            out,
            "  Rival: {name} — {peer_goals} goals, {peer_titles} titles. The media frames it.",
        )
        .unwrap(),
        RivalVerdict::WeakEra => writeln!(
            out,
            "  No rival has kept pace — you reign alone (the weak-era asterisk looms).",
        )
        .unwrap(),
    }
}

fn display_flashpoints(
    out: &mut impl Write,
    flashpoints: &[goat_core::calendar_loop::CalendarFlashpoint],
) {
    use goat_calendar::WindowKind;
    for f in flashpoints {
        let (icon, label) = match f.window {
            WindowKind::TransferSummer => ("⇄", "The summer transfer window is open."),
            WindowKind::TransferWinter => ("⇄", "The winter transfer window is open."),
            WindowKind::InternationalBreak => ("✈", "International break — call-ups announced."),
            WindowKind::OffSeason => ("☼", "The off-season has begun."),
        };
        writeln!(out, "  {icon}  CALENDAR: {label}").unwrap();
    }
}

fn display_events(out: &mut impl Write, events: &[DevelopmentEvent]) {
    if events.is_empty() {
        return;
    }
    writeln!(out, "\n  *** EVENTS ***").unwrap();
    for e in events {
        match e {
            DevelopmentEvent::Injury { weeks } => {
                writeln!(out, "  ⚠  INJURY! Out for {weeks} week(s).").unwrap()
            }
            DevelopmentEvent::Illness { weeks } => {
                writeln!(out, "  ⚠  ILLNESS! Reduced capacity for {weeks} week(s).").unwrap()
            }
            DevelopmentEvent::Breakthrough { attr, bonus } => writeln!(
                out,
                "  ★  BREAKTHROUGH! {} +{:.1}",
                ATTR_NAMES[*attr as usize],
                bonus.to_int()
            )
            .unwrap(),
            DevelopmentEvent::FamiliarityUpgrade { role, new_tier } => writeln!(
                out,
                "  ↑  Role familiarity up: {} → {}",
                role.name(),
                new_tier.name()
            )
            .unwrap(),
        }
    }
}

// ── Match beat rendering ──────────────────────────────────────────────────────

fn render_beat(out: &mut impl Write, ms: &ActiveMatchState) {
    let beat = match ms.current_beat() {
        Some(b) => b,
        None => return,
    };
    let min = ms.current_minute();
    let hs = &ms.headspace;
    let stam = ms.stamina.to_int();

    writeln!(out, "\n────────────────────────────────────────────────").unwrap();
    writeln!(
        out,
        " {min:>2}' │ Output: {}/10  Stamina: {stam}  Flow: {}  Nerves: {}",
        ms.player_output / 10,
        hs.flow / 10,
        hs.nerves / 10
    )
    .unwrap();
    writeln!(out, " Score: {}–{}", ms.goals_for, ms.goals_against).unwrap();
    writeln!(out, "────────────────────────────────────────────────").unwrap();
    writeln!(out, " {}", beat.setup).unwrap();
    writeln!(out).unwrap();
    for (i, c) in beat.choices.iter().enumerate() {
        writeln!(out, "  {}. {}", i + 1, c.text).unwrap();
    }
}

fn read_choice(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    n_choices: usize,
) -> usize {
    loop {
        let s = prompt_or_exit(lines, out, "Your choice");
        if let Ok(n) = s.trim().parse::<usize>() {
            if n >= 1 && n <= n_choices {
                return n - 1;
            }
        }
        writeln!(out, "  Enter 1–{n_choices}.").unwrap();
    }
}

fn render_match_result(out: &mut impl Write, result: &MatchResult, opp: &str) {
    let win_str = match result.goals_for.cmp(&result.goals_against) {
        std::cmp::Ordering::Greater => "WIN",
        std::cmp::Ordering::Less => "LOSS",
        std::cmp::Ordering::Equal => "DRAW",
    };
    let stars = "★".repeat((result.player_output / 20 + 1).clamp(1, 5) as usize);
    writeln!(out, "\n╔══════════════════════════════════════════════╗").unwrap();
    writeln!(out, "║  FULL TIME vs {:<32}║", opp).unwrap();
    writeln!(
        out,
        "║  Result: {}–{}  ({win_str})                           ║",
        result.goals_for, result.goals_against
    )
    .unwrap();
    writeln!(
        out,
        "║  Rating: {:>3}/100  {stars:<5}                        ║",
        result.player_output
    )
    .unwrap();
    writeln!(out, "╠══════════════════════════════════════════════╣").unwrap();
    writeln!(out, "║  KEY MOMENTS                                 ║").unwrap();
    for m in result
        .moments
        .iter()
        .filter(|m| m.goal_event.is_some() || m.success)
        .take(5)
    {
        let icon = match m.goal_event {
            Some(ScoreEvent::GoalFor) => "⚽",
            Some(ScoreEvent::AssistFor) => "🅰",
            Some(ScoreEvent::GoalAgainst) => "❌",
            None => {
                if m.success {
                    "✓"
                } else {
                    "✗"
                }
            }
        };
        box_line(out, &format!("  {icon} {}'  {}", m.minute, m.outcome_text));
    }
    writeln!(out, "╚══════════════════════════════════════════════╝").unwrap();
}

// ── Utilities ─────────────────────────────────────────────────────────────────

/// Current real-world year from wall-clock — renderer-layer only (§9 bans
/// wall-clock inside the core; the year is captured once at new-game and then
/// persisted in the save). Exact civil-from-days conversion (Howard Hinnant's
/// algorithm), integer-only, no chrono.
fn current_year() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let z = (secs / 86_400) as i64 + 719_468; // days since epoch -> civil day number
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    (yoe + era * 400) as u32
}

/// Read one line of input, distinguishing a genuine blank Enter (`Some(String::new())`)
/// from stdin EOF (`None`) — the two must never be conflated, or a closed pipe
/// looks identical to "bad input" and a reprompt loop spins forever.
fn prompt(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    label: &str,
) -> Option<String> {
    write!(out, "  {label}: ").unwrap();
    out.flush().unwrap();
    match lines.next() {
        Some(Ok(l)) => Some(l),
        _ => None,
    }
}

/// `prompt()`, treating stdin EOF like an explicit quit: no more input will
/// ever arrive on a closed pipe, so reprompting would hang the process forever.
fn prompt_or_exit(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    label: &str,
) -> String {
    match prompt(lines, out, label) {
        Some(s) => s,
        None => {
            writeln!(out, "\n  No more input — exiting.").unwrap();
            out.flush().unwrap();
            std::process::exit(0);
        }
    }
}

fn pc_fixture_today<'a>(
    state: &'a WorldState,
    world: &WorldGenesis,
) -> Option<&'a goat_core::competitions::DatedFixture> {
    goat_world::competitions::next_pc_fixture(state, world).filter(|f| f.day == state.pc_epoch_day)
}

/// Thin test adapter for the canonical dated competition subsystem.
fn run_dated_competition_loop(
    lines: &mut impl Iterator<Item = io::Result<String>>,
    out: &mut impl Write,
    mut state: WorldState,
    lib: &BeatLibrary,
    traits: PlayerTraits,
    world: WorldGenesis,
    mut session: goat_world::session::SimulationSession,
) {
    loop {
        state = match session.advance_until_pc_fixture(state, &world) {
            Ok(s) => s,
            Err(e) => {
                writeln!(out, "Calendar error: {e:?}").unwrap();
                return;
            }
        };
        let fixture = pc_fixture_today(&state, &world).cloned();
        let Some(fixture) = fixture else {
            writeln!(
                out,
                "Season {} complete. [N] Next season [S] Save [Q] Quit",
                state.season_number
            )
            .unwrap();
            out.flush().unwrap();
            match lines
                .next()
                .and_then(Result::ok)
                .map(|s| s.trim().to_uppercase())
                .as_deref()
            {
                Some("N") => {
                    state = match session.start_next_competition_season(state, &world) {
                        Ok(s) => s,
                        Err(e) => {
                            writeln!(out, "Calendar error: {e:?}").unwrap();
                            return;
                        }
                    };
                    continue;
                }
                Some("S") => {
                    run_save(lines, out, &state, &mut session);
                    continue;
                }
                _ => return,
            }
        };
        writeln!(
            out,
            "\nSeason {} | day {} | competition {} | {} vs {}\n[P] Play [K] Auto [S] Save [Q] Quit",
            state.season_number, fixture.day, fixture.competition, fixture.home, fixture.away
        )
        .unwrap();
        out.flush().unwrap();
        let command = lines
            .next()
            .and_then(Result::ok)
            .map(|s| s.trim().to_uppercase());
        match command.as_deref() {
            Some("S") => {
                run_save(lines, out, &state, &mut session);
                continue;
            }
            Some("P" | "K") => {}
            _ => return,
        }
        let roster = goat_world::competitions::match_roster(&mut session, &state, &fixture);
        let setup = goat_match::sim::dated_match_setup(&state, &roster, traits);
        let seed = state.world_seed ^ fixture.id;
        let mut rng = GoatRng::new(seed);
        let mut active =
            goat_match::sim::start_match_dated(lib, setup, roster.clone(), seed, &mut rng);
        while !active.is_complete {
            let choice = if command.as_deref() == Some("P") && active.current_beat().is_some() {
                render_beat(out, &active);
                out.flush().unwrap();
                let Some(input) = lines.next().and_then(Result::ok) else {
                    return;
                };
                input.trim().parse::<usize>().unwrap_or(1).saturating_sub(1)
            } else {
                active.current_beat().map_or(0, |beat| {
                    goat_match::contest::auto_pick_generated_choice(
                        &beat.choices,
                        &active.setup.player_attrs,
                    )
                })
            };
            active = advance_beat(active, choice, lib, &mut rng);
        }
        let result = active.final_result.as_ref().unwrap();
        writeln!(
            out,
            "Full time: {}–{} | PC {} minutes | red {}",
            result.goals_for, result.goals_against, result.minutes_played, result.red_card
        )
        .unwrap();
        let receipt = goat_match::sim::dated_match_receipt(result, &roster);
        state = match session.apply_dated_pc_match(state, &world, receipt) {
            Ok(s) => s,
            Err(e) => {
                writeln!(out, "Match commit error: {e:?}").unwrap();
                return;
            }
        };
    }
}

#[cfg(test)]
mod dated_menu_tests {
    use super::*;

    #[test]
    fn july_fixture_is_not_playable_on_june_30() {
        let world = WorldGenesis::generate(42);
        let mut state = WorldState::new();
        state.dated_calendar = true;
        state.career_base_year = 2023;
        let end = state.chronology().unwrap().frame(1).end_day;
        state.pc_epoch_day = end;
        state.pc_nationality = world.nation_name(0).to_owned();
        let fixture = goat_core::competitions::DatedFixture {
            id: 1,
            workload_id: 1,
            season: 1,
            competition: 7,
            region: 0,
            round: 0,
            slot: 0,
            stage: 1,
            leg: 1,
            original_day: end + 3,
            day: end + 3,
            home: 0,
            away: 1,
            priority: 1,
        };
        state.competition_calendar = Some(goat_core::competitions::CompetitionCalendar {
            fixtures: vec![fixture],
            ..Default::default()
        });
        assert!(pc_fixture_today(&state, &world).is_none());
        state.pc_epoch_day = end + 3;
        assert_eq!(pc_fixture_today(&state, &world).unwrap().id, 1);
    }

    #[test]
    fn oversized_training_request_is_capped_at_season_end() {
        let mut state = WorldState::new();
        state.dated_calendar = true;
        state.career_base_year = 2023;
        state.season_number = 1;
        let end = state.chronology().unwrap().frame(1).end_day;
        assert!(matches!(
            training_intent(&state, u32::MAX, false),
            Intent::AdvanceToDate { epoch_day, train: true } if epoch_day == end
        ));
    }
}
