//! The weekly client compresses a tournament into one international break.
//! The club calendar owns the clock. Opening the report never advances anything.
use crate::{calendar, national_tournament as cup, world::WorldGenesis};
use goat_core::state::WorldState;

pub const WEEK: usize = 11;

fn nation(s: &WorldState, world: &WorldGenesis) -> Option<usize> {
    (0..world.nations.len()).find(|&n| world.nation_name(n) == s.pc_nationality)
}

pub struct Summary {
    pub competition: &'static str,
    pub status: &'static str,
    pub caps: u32,
    pub goals: u32,
    pub world_cups: u32,
    pub continental_titles: u32,
}

pub fn summary(s: &WorldState, world: &WorldGenesis) -> Summary {
    let competition = if cup::is_world_cup_season(s.season_number) {
        "World Cup"
    } else if cup::is_continental_championship_season(s.season_number) {
        "Continental Championship"
    } else {
        ""
    };
    let status = if s.national_window.is_some() {
        "completed"
    } else if s.pc_retired {
        "retired"
    } else if nation(s, world).is_none() {
        "outside_draw"
    } else if competition.is_empty() {
        "off_year"
    } else if s.season_round as usize >= calendar::week_to_rounds(WEEK).start || s.season_banked() {
        "unrecorded"
    } else {
        "scheduled"
    };
    let total = |career: u32, live: u32| {
        if s.season_banked() || s.pc_retired {
            career
        } else {
            career.saturating_add(live)
        }
    };
    Summary {
        competition,
        status,
        caps: total(s.pc_career_caps, s.pc_season_caps),
        goals: total(
            s.pc_career_international_goals,
            s.pc_season_international_goals,
        ),
        world_cups: total(s.pc_career_world_cups_won, s.pc_season_world_cups_won),
        continental_titles: total(
            s.pc_career_continental_championships_won,
            s.pc_season_continental_championships_won,
        ),
    }
}

/// Call immediately after a committed league round, before publishing its snapshot.
pub fn after_round(mut s: WorldState, world: &WorldGenesis) -> WorldState {
    use goat_core::{
        calendar_loop::{CONTINENTAL_CHAMPIONSHIP_COMPETITION_ID, WORLD_CUP_COMPETITION_ID},
        derive::ovr,
        state::{reduce, Intent, NationalWindow},
    };
    use goat_rng::{GoatRng, RngSource};
    let season = s.season_number;
    let is_world_cup = cup::is_world_cup_season(season);
    if s.season_round as usize != calendar::week_to_rounds(WEEK).start
        || !calendar::is_break_week(WEEK)
        || s.national_window.is_some()
        || s.pc_retired
        || s.season_banked()
        || !(is_world_cup || cup::is_continental_championship_season(season))
    {
        return s;
    }
    let Some(n) = nation(&s, world) else { return s };
    let Some(id) = s.pc_player_id else { return s };
    let competition_id = if is_world_cup {
        WORLD_CUP_COMPETITION_ID
    } else {
        CONTINENTAL_CHAMPIONSHIP_COMPETITION_ID
    };
    let pop = crate::population::genesis(s.world_seed, world);
    let mut scores = Vec::new();
    let result =
        cup::tournament_with_scores(world, &pop, s.world_seed, season, &mut |nation, gf| {
            if nation == n {
                scores.push(gf);
            }
        });
    let team_matches = scores.len() as u32;
    let team_goals = scores.iter().sum();
    let position = s.players.get_primary_position(id);
    let rating = ovr(&s.players.snapshot(id).current, position)
        .to_int()
        .clamp(10, 95) as u32;
    let mut rng =
        GoatRng::new(s.world_seed ^ (u64::from(season) << 32) ^ (n as u64) << 16 ^ 0xCA11);
    // One call-up per break. Draw a starting place independently per match.
    let called_up = s.players.get_injury_weeks(id) == 0 && rng.next_range_u32(0, 99) < rating;
    let mut starts = 0;
    let mut goals = 0;
    for gf in scores {
        let started = called_up
            && s.weekly_absence(competition_id).is_none()
            && rng.next_range_u32(0, 99) < rating;
        // Each goal has one scorer among the eleven starters.
        let personal = if started {
            (0..gf).filter(|_| rng.next_range_u32(0, 10) == 0).count() as u32
        } else {
            0
        };
        starts += u32::from(started);
        goals += personal;
        s = reduce(
            s,
            Intent::NationalTeamCallUp {
                called_up,
                started,
                goals: personal,
            },
            &mut rng,
        );
        s = reduce(
            s,
            Intent::ApplyOrbitMatchResult { competition_id },
            &mut rng,
        );
    }
    let champion = result.champion == n;
    if champion && starts > 0 {
        s = reduce(
            s,
            Intent::ApplyNationalTournamentWin { is_world_cup },
            &mut rng,
        );
    }
    s.national_window = Some(NationalWindow {
        called_up,
        starts,
        goals,
        team_matches,
        team_goals,
        champion,
    });
    s
}
