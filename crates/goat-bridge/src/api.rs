//! goat-bridge — FFI layer for Flutter.
//!
//! Holds a singleton WorldState inside a Mutex.
//! All Dart-callable functions take plain scalars/Strings and return flat DTOs.
//! No simulation logic lives here — this is a thin translation layer.

#![allow(clippy::too_many_arguments)]

use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicU64, Ordering};

// Publish together with GAME under its lock. Match commands also hold ACTIVE_MATCH.
static ROUND_TICKET: AtomicU64 = AtomicU64::new(0);

fn rotate_round() {
    ROUND_TICKET.store(fresh_ticket(), Ordering::Relaxed);
}

use goat_core::{
    attrs::{AttrId, ATTR_NAMES, NUM_ATTRS},
    calendar_loop::LEAGUE_COMPETITION_ID,
    derive::{derive_attrs, ovr, role_rating},
    generation::CreationChoices,
    positions::PrimaryPosition,
    roles::RoleId,
    state::{reduce, Intent, PeerState, WorldState},
    tactical::TacticalProfile,
    week::{Intensity, Routine},
};
use goat_match::{
    beats::ScoreEvent,
    discipline::RefPersonality,
    sim::{
        advance_beat, auto_play_match_unified, start_match_unified, ActiveMatchState, BeatLibrary,
        MatchSetup,
    },
};
use goat_meta::{
    career_legacy, compute_golden_boot, compute_player_of_year, compute_reputation, AXIS_NAMES,
    SCHOOLS,
};
use goat_rng::{GoatRng, RngSource};
use goat_traits::PlayerTraits;
use goat_world::{
    format_match_date, format_week_header, is_break_week,
    promotion::{advance_weekly_pyramid, effective_league_clubs},
    round_to_week, week_to_rounds,
    world::WorldGenesis,
    Table, ROUNDS_PER_SEASON, SEASON_CALENDAR_WEEKS,
};

/// Current membership of `league_id` in the live pipeline (A3.3): the persisted
/// promotion-advanced membership for visited nations, genesis-static
/// otherwise. The bridge's shared `Arc<WorldGenesis>` is never mutated — drift
/// lives only in `WorldState::pc_nation_membership`.
fn live_league_clubs(world: &WorldGenesis, state: &WorldState, league_id: usize) -> Vec<usize> {
    let pc_nation = world.leagues[state.pc_div_idx as usize].nation;
    effective_league_clubs(world, pc_nation, &state.pc_nation_membership, league_id)
}

// ── Global singleton ──────────────────────────────────────────────────────────

static GAME: Mutex<Option<WorldState>> = Mutex::new(None);
static ACTIVE_MATCH: Mutex<Option<ActiveMatchSession>> = Mutex::new(None);
static BEAT_LIB: Mutex<Option<BeatLibrary>> = Mutex::new(None);
/// Cache of the last generated `WorldGenesis`, keyed by `world_seed`. Building the
/// ~1,200-club world is not free, and every session-scoped function below is keyed off
/// a single `world_seed` (the one on the active `WorldState`), so a one-entry cache
/// avoids regenerating it on every call while staying correct if the seed ever changes
/// (e.g. loading a different save) — no `WorldGenesis` is ever persisted, it is always
/// rebuilt from the seed, same "seed is the universe" pattern the crate uses elsewhere.
static WORLD_CACHE: Mutex<Option<(u64, Arc<WorldGenesis>)>> = Mutex::new(None);

/// `MatchSetup.opp_name` is `&'static str`, but generated club names are owned
/// `String`s. Leak one copy per match — bounded by matches played.
fn static_str(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

/// Get (building + caching if needed) the `WorldGenesis` for `world_seed`.
fn get_world(world_seed: u64) -> Arc<WorldGenesis> {
    let mut lock = WORLD_CACHE.lock().expect("world cache lock poisoned");
    if let Some((seed, world)) = lock.as_ref() {
        if *seed == world_seed {
            return Arc::clone(world);
        }
    }
    let world = Arc::new(WorldGenesis::generate(world_seed));
    *lock = Some((world_seed, Arc::clone(&world)));
    world
}

fn with_beat_lib<F, T>(f: F) -> T
where
    F: FnOnce(&BeatLibrary) -> T,
{
    let mut lock = BEAT_LIB.lock().expect("beat_lib lock poisoned");
    if lock.is_none() {
        *lock = Some(BeatLibrary::load(include_str!("../../../beats.json")).expect("embedded beats"));
    }
    f(lock.as_ref().unwrap())
}

fn with_state<F, T>(f: F) -> T
where
    F: FnOnce(&WorldState) -> T,
{
    let lock = GAME.lock().expect("state lock poisoned");
    f(lock
        .as_ref()
        .expect("game not initialised — call new_game first"))
}

#[allow(dead_code)]
fn with_state_mut<F, T>(f: F) -> T
where
    F: FnOnce(&mut WorldState) -> T,
{
    let mut lock = GAME.lock().expect("state lock poisoned");
    f(lock
        .as_mut()
        .expect("game not initialised — call new_game first"))
}

// Lock order for weekly match transitions is ACTIVE_MATCH, then GAME.
// Publish a new career only after a successful build or load.
fn replace_career(state: WorldState) -> GoatGameState {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    *active = None;
    let mut game = GAME.lock().expect("state lock poisoned");
    rotate_round();
    let snapshot = build_game_state(&state);
    *game = Some(state);
    snapshot
}

// Keep the slot locked until the reducer has installed its result. Readers
// must never observe the temporary None used to move WorldState by value.
// Acquire ACTIVE_MATCH first if needed, and do not re-enter GAME while held.
fn take_state() -> (std::sync::MutexGuard<'static, Option<WorldState>>, WorldState) {
    let mut slot = GAME.lock().expect("state lock poisoned");
    let state = slot.take().expect("game not initialised");
    (slot, state)
}

struct ActiveMatchSession {
    ticket: Option<u64>,
    state: ActiveMatchState,
    rng: GoatRng,
    round: usize,
    pc_club_id: usize,
    div_idx: usize,
    season: u32,
    world_seed: u64,
    opp_name: String,
}

// ── Data Transfer Objects ─────────────────────────────────────────────────────

/// Flat snapshot of game state returned to Dart after every mutation.
#[derive(Debug, Clone, PartialEq)]
pub struct GoatGameState {
    pub round_ticket: u64,
    pub player_name: String,
    pub age_years: u32,
    pub age_weeks_in_year: u32,
    pub energy: i32, // 0–100
    pub ovr: i32,    // 0–100
    pub injury_weeks: u32,
    /// PrimaryPosition discriminant: 0=ST 1=W 2=WM 3=CAM 4=CM 5=DM 6=FB 7=CB.
    pub position: u8,
    pub club_name: String,
    pub div_name: String,
    pub nationality: String,

    // Season
    pub season_number: u32,
    pub season_round: u32,
    pub rounds_per_season: u32,
    pub form: i32, // 0–100
    pub season_goals: u32,
    pub season_matches: u32,
    pub is_suspended: bool,

    // Career finances & market
    pub contract_seasons_left: u32,
    pub wage_annual: i64,
    pub savings: i64,
    pub power_ladder: u8,
    // Phase-10 economy + life (B.1)
    pub business_value: i64,
    pub bankrupt: bool,
    pub dev_invest_level: u8,
    pub marketability: i32,
    pub sponsor_tier: u8,
    /// The three relationship threads' current scores.
    pub relationships: Vec<i32>,

    // Discipline
    pub yellow_cards_season: u32,
    pub discipline_rep: i32,

    // Career stats
    pub career_goals: u32,
    pub career_matches: u32,
    pub career_seasons: u32,
    pub league_titles: u32,
    pub player_of_year_wins: u32,

    // Reputation
    pub sporting_rep: i32,
    pub club_fan_rep: i32,
    pub character_rep: i32, // the Phase-10 character scalar (pc_character_rep)

    // Lifestyle (0=Professional 1=Balanced 2=Flashy)
    pub lifestyle: u8,

    // Status flags
    pub is_retired: bool,
    pub has_rival: bool,
    pub rival_name: String,

    // Routine
    pub routine_intensity: u8,
    pub routine_focus_attr_names: Vec<String>,

    // Last week events
    pub last_events: Vec<String>,

    // Calendar
    /// 0-indexed calendar week within the season (derived from season_round).
    pub calendar_week: u32,
    /// Total calendar weeks in a season (always SEASON_CALENDAR_WEEKS = 38).
    pub calendar_weeks: u32,
    /// "Game Week 5 · Sep 2025"
    pub calendar_week_label: String,
    /// True if the current week is a break (no matches).
    pub is_break_week: bool,
    /// Matches scheduled for the current calendar week.
    pub week_fixtures: Vec<WeekFixtureDto>,
    /// How many of this week's matches have been played.
    pub week_fixtures_played: u32,
    /// True if the player has used their training session this calendar week.
    pub week_training_done: bool,

    // Calendar engine position + this week's window flashpoints (B.2)
    /// Days since career start (drives the CalendarEngine week ticks).
    pub epoch_day: u32,
    /// Window-opening flashpoints accumulated by the most recent week tick.
    pub last_flashpoints: Vec<FlashpointDto>,
}

pub struct AttrDto {
    pub name: String,
    pub current: i32,
    pub potential: i32,
    pub family: String, // "pace","shooting","passing","dribbling","defending","physical"
}

/// A calendar-window opening surfaced during a week tick (B.2) — the UI shows
/// these as the week's interruptions. `window` is the WindowKind discriminant:
/// 0=TransferSummer 1=TransferWinter 2=InternationalBreak 3=OffSeason.
#[derive(Debug, Clone, PartialEq)]
pub struct FlashpointDto {
    pub day: u32,
    pub window: u8,
    pub label: String,
}

pub struct FamilyDto {
    pub pace: i32,
    pub shooting: i32,
    pub passing: i32,
    pub dribbling: i32,
    pub defending: i32,
    pub physical: i32,
}

pub struct RoleDto {
    pub name: String,
    pub rating: i32,
    pub familiarity: String,
}

pub struct TableRowDto {
    pub position: u32,
    pub club_name: String,
    pub played: u32,
    pub won: u32,
    pub drawn: u32,
    pub lost: u32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub points: u32,
    pub is_player_club: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatchResultDto {
    pub player_output: i32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub rating_label: String, // "★★★★☆" etc.
    pub moments: Vec<String>,
    pub yellow_cards: u32,
    pub red_card: bool,
}

pub struct LegacyAxisDto {
    pub name: String,
    pub value: i32,
}

pub struct SchoolRankingDto {
    pub school_name: String,
    pub school_tagline: String,
    pub score: i32,
    pub rank: u32,
    pub total: u32,
}

pub struct LegacyDto {
    pub axes: Vec<LegacyAxisDto>,
    pub rankings: Vec<SchoolRankingDto>,
    pub reputation_label: String,
    pub sporting_rep: i32,
    pub character_rep: i32,
    pub club_fan_rep: i32,
}

pub struct ClubDto {
    pub club_id: u32,
    pub name: String,
    pub strength: u8,
    pub div_name: String,
    pub div_idx: u32,
}

pub struct AwardDto {
    pub award_name: String,
    pub winner_name: String,
    pub runner_up: String,
    pub pc_won: bool,
    pub pc_score: i32,
    pub winner_score: i32,
}

pub struct TransferOfferDto {
    pub club_id: u32,
    pub club_name: String,
    pub div_name: String,
    pub wage: i64,
    pub length: u32,
    pub strength: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WeekFixtureDto {
    /// 0-indexed round index.
    pub round: u32,
    /// 0-indexed calendar week this round falls in (see goat_world::calendar).
    pub calendar_week: u32,
    pub opponent: String,
    pub opp_strength: u8,
    pub is_home: bool,
    /// True if this round has already been played (round < season_round).
    pub played: bool,
    /// "Sat 16 Aug 2025"
    pub date: String,
}

pub struct PeerDto {
    pub name: String,
    pub nationality: String,
    pub career_goals: u32,
    pub career_matches: u32,
    pub avg_output: u8,
    pub titles: u32,
    pub is_rival: bool,
}

pub struct BeatChoiceDto {
    pub text: String,
    pub primary_attr: String,
    pub difficulty: u8,
}

pub struct ActiveBeatDto {
    pub beat_ticket: u64,
    pub pitch_zone: Option<u8>,
    pub situation: String,
    pub beat_id: u32,
    pub setup: String,
    pub choices: Vec<BeatChoiceDto>,
    pub minute: u32,
    pub player_output: i32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub stamina: i32,
    pub beat_number: u32,
    pub total_beats: u32,
    pub opp_name: String,
}

pub struct BeatOutcomeDto {
    pub success: bool,
    pub outcome_text: String,
    pub output_delta: i32,
    pub goal_for: bool,
    pub goal_against: bool,
    pub yellow_card: bool,
    pub red_card: bool,
    pub player_output: i32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub is_complete: bool,
    pub next_beat: Option<ActiveBeatDto>,
    pub final_result: Option<MatchResultDto>,
    pub game_state: Option<GoatGameState>,
}

// ── Builder helpers ───────────────────────────────────────────────────────────

/// Role metadata for the creation picker (TASK-CORE-creation-role-choice):
/// RoleId discriminant + display name + broad family.
pub struct CreationRoleDto {
    pub role_id: u8,
    pub name: String,
    /// 0=Defender 1=Midfielder 2=Forward.
    pub family: u8,
}

/// All 14 roles for the creation screen's role picker.
pub fn list_roles_for_creation() -> Vec<CreationRoleDto> {
    use goat_core::roles::{PositionFamily, ROLE_POSITION_FAMILY};
    RoleId::ALL
        .iter()
        .map(|&r| CreationRoleDto {
            role_id: r as u8,
            name: r.name().to_string(),
            family: match ROLE_POSITION_FAMILY[r as usize] {
                PositionFamily::Defender => 0,
                PositionFamily::Midfielder => 1,
                PositionFamily::Forward => 2,
            },
        })
        .collect()
}

/// Map the state's accumulated window flashpoints to DTOs (B.2). `WindowKind`
/// is matched by discriminant (its declaration order in goat-calendar is the
/// ladder: TransferSummer/TransferWinter/InternationalBreak/OffSeason) — the
/// bridge doesn't depend on goat-calendar directly.
fn flashpoint_dtos(s: &WorldState) -> Vec<FlashpointDto> {
    const LABELS: [&str; 4] = [
        "The summer transfer window is open.",
        "The winter transfer window is open.",
        "International break — call-ups announced.",
        "The off-season has begun.",
    ];
    s.last_week_flashpoints
        .iter()
        .map(|f| {
            let window = f.window as u8;
            FlashpointDto {
                day: f.day,
                window,
                label: LABELS[window as usize].to_string(),
            }
        })
        .collect()
}

fn build_game_state(s: &WorldState) -> GoatGameState {
    let pc_id = match s.pc_player_id {
        Some(id) => id,
        None => {
            return GoatGameState {
                player_name: String::new(),
                age_years: 0,
                age_weeks_in_year: 0,
                energy: 100,
                ovr: 0,
                injury_weeks: 0,
                position: s.pc_position,
                club_name: s.pc_club.to_string(),
                div_name: String::new(),
                nationality: s.pc_nationality.to_string(),
                season_number: s.season_number,
                round_ticket: ROUND_TICKET.load(Ordering::Relaxed),
                season_round: s.season_round,
                rounds_per_season: ROUNDS_PER_SEASON as u32,
                form: s.pc_form.to_int(),
                season_goals: s.pc_season_goals,
                season_matches: s.pc_season_matches,
                is_suspended: s.pc_suspension_matches_remaining(LEAGUE_COMPETITION_ID) > 0,
                contract_seasons_left: s.pc_contract_seasons_left,
                wage_annual: s.pc_wage_annual,
                savings: s.pc_savings,
                power_ladder: s.pc_power_ladder,
                business_value: s.pc_business_value,
                bankrupt: s.pc_bankrupt,
                dev_invest_level: s.pc_dev_invest_level,
                marketability: s.pc_marketability,
                sponsor_tier: s.pc_sponsor_tier,
                relationships: s.pc_relationships.to_vec(),
                yellow_cards_season: s.pc_yellow_cards_season,
                discipline_rep: s.pc_discipline_rep,
                career_goals: s.pc_career_goals,
                career_matches: s.pc_career_matches,
                career_seasons: s.pc_seasons_played,
                league_titles: s.pc_league_titles,
                player_of_year_wins: s.pc_player_of_year_wins,
                sporting_rep: s.pc_sporting_rep,
                club_fan_rep: s.pc_club_fan_rep,
                character_rep: s.pc_character_rep,
                lifestyle: s.pc_lifestyle,
                is_retired: s.pc_retired,
                has_rival: s.pc_rival_idx.is_some(),
                rival_name: String::new(),
                routine_intensity: s.pc_routine.intensity as u8,
                routine_focus_attr_names: s
                    .pc_routine
                    .focus_attrs
                    .iter()
                    .map(|&a| ATTR_NAMES[a as usize].to_string())
                    .collect(),
                last_events: Vec::new(),
                calendar_week: 0,
                calendar_weeks: SEASON_CALENDAR_WEEKS as u32,
                calendar_week_label: String::new(),
                is_break_week: false,
                week_fixtures: Vec::new(),
                week_fixtures_played: 0,
                week_training_done: false,
                epoch_day: s.pc_epoch_day,
                last_flashpoints: flashpoint_dtos(s),
            };
        }
    };

    let view = s.players.snapshot(pc_id);
    let _fam = derive_attrs(&view.current);
    let ovr = ovr(&view.current, view.primary_position).to_int();

    let rival_name = s
        .pc_rival_idx
        .and_then(|i| s.pc_peers.get(i))
        .map(|p| p.name.clone())
        .unwrap_or_default();

    let world = get_world(s.world_seed);
    let div_name = if s.season_number > 0 {
        world
            .leagues
            .get(s.pc_div_idx as usize)
            .map(|l| l.name.clone())
            .unwrap_or_default()
    } else {
        String::new()
    };

    let events: Vec<String> = s
        .last_week_events
        .iter()
        .map(|e| match e {
            goat_core::week::DevelopmentEvent::Injury { weeks } => {
                format!("INJURY — out for {weeks} week(s)")
            }
            goat_core::week::DevelopmentEvent::Illness { weeks } => {
                format!("ILLNESS — reduced capacity for {weeks} week(s)")
            }
            goat_core::week::DevelopmentEvent::Breakthrough { attr, .. } => {
                format!("BREAKTHROUGH! {}", ATTR_NAMES[*attr as usize])
            }
            goat_core::week::DevelopmentEvent::FamiliarityUpgrade { role, new_tier } => {
                format!("Role up: {} → {}", role.name(), new_tier.name())
            }
        })
        .collect();

    // ── Calendar ─────────────────────────────────────────────────────────────
    let cal_week = goat_world::calendar::current_week(s);
    let season_year = s.career_base_year + s.season_number.saturating_sub(1);
    let cal_week_label = if s.season_number > 0 {
        format_week_header(season_year, cal_week)
    } else {
        String::new()
    };
    let break_week = s.season_number > 0 && is_break_week(cal_week);
    let week_rounds = week_to_rounds(cal_week);
    let week_fixtures_played = s.season_round.saturating_sub(week_rounds.start as u32);

    let mut week_fixtures: Vec<WeekFixtureDto> = Vec::new();
    if s.season_number > 0 {
        let div_idx = s.pc_div_idx as usize;
        let pc_club_id = s.pc_club_idx as usize;
        let div_clubs = &live_league_clubs(&world, s, div_idx);
        for (slot, round_idx) in week_rounds.clone().enumerate() {
            let fixture = goat_world::fixture_for_round(
                s.world_seed,
                s.season_number,
                div_idx,
                div_clubs,
                pc_club_id,
                round_idx,
            );
            if let Some(f) = fixture {
                let is_home = f.home == pc_club_id;
                let opp_id = if is_home { f.away } else { f.home };
                week_fixtures.push(WeekFixtureDto {
                    round: round_idx as u32,
                    calendar_week: cal_week as u32,
                    opponent: world.clubs[opp_id].name.to_string(),
                    opp_strength: world.clubs[opp_id].strength,
                    is_home,
                    played: (round_idx as u32) < s.season_round,
                    date: format_match_date(season_year, cal_week, slot),
                });
            }
        }
    }

    GoatGameState {
        player_name: view.name.clone(),
        age_years: view.age_weeks / 52,
        age_weeks_in_year: view.age_weeks % 52,
        energy: view.energy.to_int(),
        ovr,
        injury_weeks: view.injury_weeks,
        position: s.pc_position,
        club_name: s.pc_club.to_string(),
        div_name,
        nationality: s.pc_nationality.to_string(),
        season_number: s.season_number,
        round_ticket: ROUND_TICKET.load(Ordering::Relaxed),
        season_round: s.season_round,
        rounds_per_season: ROUNDS_PER_SEASON as u32,
        form: s.pc_form.to_int(),
        season_goals: s.pc_season_goals,
        season_matches: s.pc_season_matches,
        is_suspended: s.pc_suspension_matches_remaining(LEAGUE_COMPETITION_ID) > 0,
        contract_seasons_left: s.pc_contract_seasons_left,
        wage_annual: s.pc_wage_annual,
        savings: s.pc_savings,
        power_ladder: s.pc_power_ladder,
        business_value: s.pc_business_value,
        bankrupt: s.pc_bankrupt,
        dev_invest_level: s.pc_dev_invest_level,
        marketability: s.pc_marketability,
        sponsor_tier: s.pc_sponsor_tier,
        relationships: s.pc_relationships.to_vec(),
        yellow_cards_season: s.pc_yellow_cards_season,
        discipline_rep: s.pc_discipline_rep,
        career_goals: s.pc_career_goals,
        career_matches: s.pc_career_matches,
        career_seasons: s.pc_seasons_played,
        league_titles: s.pc_league_titles,
        player_of_year_wins: s.pc_player_of_year_wins,
        sporting_rep: s.pc_sporting_rep,
        club_fan_rep: s.pc_club_fan_rep,
        character_rep: s.pc_character_rep,
        lifestyle: s.pc_lifestyle,
        is_retired: s.pc_retired,
        has_rival: s.pc_rival_idx.is_some(),
        rival_name,
        routine_intensity: s.pc_routine.intensity as u8,
        routine_focus_attr_names: s
            .pc_routine
            .focus_attrs
            .iter()
            .map(|&a| ATTR_NAMES[a as usize].to_string())
            .collect(),
        last_events: events,
        calendar_week: cal_week as u32,
        calendar_weeks: SEASON_CALENDAR_WEEKS as u32,
        calendar_week_label: cal_week_label,
        is_break_week: break_week,
        week_fixtures,
        week_fixtures_played,
        week_training_done: s.pc_week_training_done,
        epoch_day: s.pc_epoch_day,
        last_flashpoints: flashpoint_dtos(s),
    }
}

fn beat_to_dto(
    beat: &goat_match::beats::GeneratedBeat,
    ms: &ActiveMatchState,
    opp_name: &str,
) -> ActiveBeatDto {
    ActiveBeatDto {
        beat_ticket: 0, // assigned by the guarded endpoints
        pitch_zone: Some(match ms.zone {
            goat_core::roles::PitchZone::Defense => 1,
            goat_core::roles::PitchZone::Midfield => 2,
            goat_core::roles::PitchZone::AttackWide => 3,
            goat_core::roles::PitchZone::AttackCentral => 4,
        }),
        situation: beat.situation_id.clone(),
        beat_id: 0, // situation id is now a string; use 0 as placeholder
        setup: beat.setup.clone(),
        choices: beat
            .choices
            .iter()
            .map(|c| BeatChoiceDto {
                text: c.text.clone(),
                primary_attr: ATTR_NAMES[c.primary as usize].to_string(),
                difficulty: c.difficulty,
            })
            .collect(),
        minute: ms.current_minute(),
        player_output: ms.player_output,
        goals_for: ms.goals_for,
        goals_against: ms.goals_against,
        stamina: ms.stamina.to_int(),
        // Match Flow engine: no fixed beat list — moments-so-far stands in for
        // progress, and total is an ESTIMATE (moments so far + expected
        // remaining ~5-minute flow ticks to 90'), since the flow's beat count
        // is dynamic by design.
        beat_number: ms.moments.len() as u32 + 1,
        total_beats: ms.moments.len() as u32 + ((90 - ms.minute.min(90)) / 5).max(1),
        opp_name: opp_name.to_string(),
    }
}

// ── Public API ────────────────────────────────────────────────────────────────

/// True if a game is currently loaded in memory.
pub fn has_active_game() -> bool {
    GAME.lock().map(|g| g.is_some()).unwrap_or(false)
}

/// Load the beat library from a JSON string (call once at app start with the bundled asset).
pub fn load_beat_library(json: String) -> bool {
    match BeatLibrary::load(&json) {
        Ok(lib) => {
            *BEAT_LIB.lock().expect("beat_lib lock poisoned") = Some(lib);
            true
        }
        Err(_) => false,
    }
}

/// List clubs for the same world seed that will be passed to `new_game`.
pub fn list_clubs(seed: u64) -> Vec<ClubDto> {
    let world = get_world(seed);
    let mut result = Vec::new();
    for (div_idx, league) in world.leagues.iter().enumerate() {
        for &club_id in &league.clubs {
            let club = &world.clubs[club_id];
            result.push(ClubDto {
                club_id: club_id as u32,
                name: club.name.to_string(),
                strength: club.strength,
                div_name: league.name.clone(),
                div_idx: div_idx as u32,
            });
        }
    }
    result
}

/// Start a new game. Returns the initial game state snapshot.
///
/// `position` accepts the full 0..7 `PrimaryPosition` range (widened from the old 0..2
/// broad-family range — bible §4 revision, TASK-CORE-creation-role-choice): 0=ST, 1=W,
/// 2=WM, 3=CAM, 4=CM, 5=DM, 6=FB, 7=CB. Out-of-range values default to ST.
///
/// `lifestyle` is accepted only for FFI binary compatibility with the existing
/// `frb_generated.rs` signature — it is now ignored. Lifestyle is derived (bible
/// §8.5/§8.6) from training intensity, dev investment and sponsor choices over the
/// career; read it back via the `lifestyle` field on `GoatGameState`.
pub fn new_game(
    player_name: String,
    position: u8,
    club_id: u32,
    seed: u64,
    _lifestyle: u8,
    primary_role: Option<u8>,
) -> GoatGameState {
    new_game_with_nationality(
        player_name,
        position,
        club_id,
        seed,
        _lifestyle,
        primary_role,
        None,
    )
}

pub fn list_nationalities() -> Vec<String> {
    goat_world::nationalities()
        .map(str::to_owned)
        .collect()
}

pub fn new_game_with_nationality(
    player_name: String,
    position: u8,
    club_id: u32,
    seed: u64,
    _lifestyle: u8,
    primary_role: Option<u8>,
    nationality: Option<String>,
) -> GoatGameState {
    let club_id = club_id as usize;
    let world = get_world(seed);
    let club = &world.clubs[club_id];

    // Find which division this club belongs to.
    let div_idx = world.club_league(club_id);
    let nationality = nationality
        .filter(|name| goat_world::nationalities().any(|n| n == name))
        .unwrap_or_else(|| world.nation_name(club.nation).to_string());

    let primary_position = PrimaryPosition::from_u8(position).unwrap_or(PrimaryPosition::ST);

    let choices = CreationChoices {
        name: player_name,
        primary_position,
        // Role choice (TASK-CORE-creation-role-choice): Some(r) picks the role
        // outright; None keeps the dice roll — byte-identical to before.
        primary_role: primary_role
            .and_then(|r| goat_core::roles::RoleId::ALL.get(r as usize).copied()),
        nationality: nationality.clone(),
        club: club.name.clone(),
    };

    let mut state = WorldState::new();
    state = reduce(
        state,
        Intent::CreatePlayer { seed, choices },
        &mut GoatRng::new(0),
    );
    state = reduce(
        state,
        Intent::InitWorld {
            world_seed: seed,
            pc_club_idx: club_id as u16,
            pc_div_idx: div_idx as u8,
            facilities_mult: club.facilities_mult(),
            staff_mods: goat_world::staff::club_staff_mods(club.strength),
            initial_table: Box::new([0u32; 100]),
        },
        &mut GoatRng::new(0),
    );

    // Seed peer cohort.
    let peers = build_peers(seed, &nationality);
    state = reduce(state, Intent::InitPeers { peers }, &mut GoatRng::new(0));
    state = reduce(
        state,
        Intent::StartSeason { fixtures: vec![] },
        &mut GoatRng::new(0),
    );
    // Career epoch: read wall-clock HERE (the bridge is the outer layer for the
    // Flutter client) exactly once at new-game — never inside the core (§9).
    // Persisted in the save (v19+). Not a new FFI param: the existing signature
    // stays frb-compatible.
    state.career_base_year = current_year();

    replace_career(state)
}

/// Current real-world year from wall-clock — bridge-layer only (§9 bans
/// wall-clock inside the core). Exact civil-from-days conversion (Howard
/// Hinnant's algorithm), integer-only, no chrono. Mirrors goat-tui's helper.
fn current_year() -> u32 {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let z = (secs / 86_400) as i64 + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    (yoe + era * 400) as u32
}

fn build_peers(world_seed: u64, nationality: &str) -> Vec<PeerState> {
    let eng_names = [
        "J. Smith",
        "T. Williams",
        "O. Brown",
        "L. Taylor",
        "E. Jones",
        "C. Davis",
        "M. Wilson",
        "A. Moore",
    ];
    let bra_names = [
        "R. Silva",
        "G. Santos",
        "F. Oliveira",
        "M. Souza",
        "L. Costa",
        "P. Ferreira",
        "A. Alves",
        "D. Lima",
    ];
    let names = if nationality == "Brazil" {
        &bra_names
    } else {
        &eng_names
    };
    let mut rng = GoatRng::new(world_seed ^ 0x00C0_CAFE_BEEF_u64);
    (0..8)
        .map(|i| PeerState {
            seed: rng.next_u64(),
            name: names[i].to_string(),
            nationality: nationality.to_string(),
            career_goals: 0,
            career_matches: 0,
            avg_output: 0,
            titles: 0,
        })
        .collect()
}

/// Advance one training week. Returns updated state.
pub fn advance_week() -> GoatGameState {
    advance_weeks(1)
}

/// Fast-forward stops at the league opener or an unresolved fixture.
pub fn advance_weeks(n: u32) -> GoatGameState {
    let active = ACTIVE_MATCH.lock().unwrap();
    if active.is_some() || !with_state(|s| s.weekly_round_open(ROUNDS_PER_SEASON as u32)) {
        return with_state(build_game_state);
    }
    let (mut slot, state) = take_state();
    let capped = goat_world::calendar::league_ready(&state)
        && n > u32::from(!state.pc_week_training_done);
    let state = goat_world::calendar::advance_training(state, n);
    let mut snap = build_game_state(&state);
    if capped {
        snap.last_events
            .push("Play this week's match(es) to keep fast-forwarding.".to_string());
    }
    *slot = Some(state);
    snap
}

/// Set weekly training routine. `attr_ids` are AttrId discriminants (0..29).
pub fn set_routine(attr_ids: Vec<u8>, intensity: u8) -> GoatGameState {
    let focus_attrs: Vec<AttrId> = attr_ids
        .iter()
        .filter(|&&b| (b as usize) < NUM_ATTRS)
        .map(|&b| goat_core::attrs::AttrId::ALL[b as usize])
        .collect();
    let intensity = match intensity {
        0 => Intensity::Low,
        2 => Intensity::High,
        _ => Intensity::Medium,
    };
    let routine = Routine {
        focus_attrs,
        intensity,
    };
    let (mut slot, state) = take_state();
    let state = reduce(state, Intent::SetRoutine { routine }, &mut GoatRng::new(0));
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

// ── Phase 10 economy + life actions (B.1) ────────────────────────────────────
// One thin wrapper per existing intent — no logic here, just take/reduce/set.

/// Set the development-investment level (0..=3).
pub fn set_dev_investment(level: u8) -> GoatGameState {
    let (mut slot, state) = take_state();
    let state = reduce(
        state,
        Intent::SetDevInvestment { level },
        &mut GoatRng::new(0),
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Invest `amount` (£k) into the player's business.
pub fn invest_in_business(amount: i64) -> GoatGameState {
    let (mut slot, state) = take_state();
    let state = reduce(
        state,
        Intent::InvestInBusiness { amount },
        &mut GoatRng::new(0),
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Close a completed season with full economy and a caller-supplied bonus.
/// This replaces apply_season_end for that season. The first close wins.
pub fn settle_season_economy(season_bonus: i64) -> GoatGameState {
    close_weekly_season(Some(season_bonus))
}

/// Set marketability (0–100) — gates which sponsor tiers are reachable.
pub fn set_marketability(value: i32) -> GoatGameState {
    let (mut slot, state) = take_state();
    let state = reduce(
        state,
        Intent::SetMarketability { value },
        &mut GoatRng::new(0),
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Sign a sponsor at `tier` (eligibility gated by marketability in the reducer).
pub fn sign_sponsor(tier: u8) -> GoatGameState {
    let (mut slot, state) = take_state();
    let state = reduce(state, Intent::SignSponsor { tier }, &mut GoatRng::new(0));
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Apply a life event to one relationship thread (0..=2) with the given delta.
pub fn apply_life_event(thread: u8, delta: i32) -> GoatGameState {
    let (mut slot, state) = take_state();
    let state = reduce(
        state,
        Intent::ApplyLifeEvent { thread, delta },
        &mut GoatRng::new(0),
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Respond to a media flashpoint; `contrite` picks the tone (Character impact
/// lives in the reducer).
pub fn respond_to_media(contrite: bool) -> GoatGameState {
    let (mut slot, state) = take_state();
    let state = reduce(
        state,
        Intent::RespondToMedia { contrite },
        &mut GoatRng::new(0),
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

// ── Phase 9 world read-models (B.3) ──────────────────────────────────────────
// Read-only summaries per D3 — never the raw 20–30k population over FFI.

#[derive(Debug, Clone, PartialEq)]
pub struct PantheonEntryDto {
    pub name: String,
    pub nation_name: String,
    pub debut_year: u32,
    pub final_year: u32,
    pub peak_ovr: u8,
    pub ballon_dors: u32,
}

/// The backfilled historic canon, Ballon d'Or count first.
pub fn get_pantheon_canon() -> Vec<PantheonEntryDto> {
    let seed = GAME
        .lock()
        .expect("state lock poisoned")
        .as_ref()
        .map(|s| s.world_seed)
        .unwrap_or(0);
    let world = get_world(seed);
    let hist = goat_world::history::backfill_history(seed, 30, &world);
    let mut greats = hist.greats;
    greats.sort_by_key(|g| std::cmp::Reverse(g.ballon_dors));
    greats
        .into_iter()
        .map(|g| PantheonEntryDto {
            name: g.name,
            nation_name: world.nation_name(g.nationality as usize).to_string(),
            debut_year: g.debut_year,
            final_year: g.final_year,
            peak_ovr: g.peak_ovr,
            ballon_dors: g.ballon_dors,
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct RivalVerdictDto {
    pub has_rival: bool,
    pub weak_era: bool,
    pub name: String,
    pub peer_goals: u32,
    pub peer_titles: u32,
}

/// The emergent-rival verdict for the PC's generation — replays the cohort's
/// batch-tick up to the current season (same call shape the TUI's generation
/// screen uses).
pub fn get_rival_verdict() -> RivalVerdictDto {
    let (mut slot, state) = take_state();
    let world = get_world(state.world_seed);
    let league_clubs = world.static_league_clubs();
    let mut pop = goat_world::population::genesis(state.world_seed, &world);
    for s in 1..=state.season_number.max(1) {
        goat_world::batch_tick::batch_tick_season(
            &mut pop,
            &world,
            &league_clubs,
            state.world_seed,
            s,
            s * 52,
        );
    }
    let verdict = goat_world::rival::crystallise_rival(
        &pop,
        16 * 52,
        state.pc_career_goals,
        state.pc_league_titles,
    );
    *slot = Some(state);
    match verdict {
        goat_world::rival::RivalVerdict::Rival {
            name,
            peer_goals,
            peer_titles,
            ..
        } => RivalVerdictDto {
            has_rival: true,
            weak_era: false,
            name,
            peer_goals,
            peer_titles,
        },
        goat_world::rival::RivalVerdict::WeakEra => RivalVerdictDto {
            has_rival: false,
            weak_era: true,
            name: String::new(),
            peer_goals: 0,
            peer_titles: 0,
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LeagueSummaryDto {
    pub league_name: String,
    pub nation_name: String,
    pub tier: u8,
    pub champion: String,
    pub top_scorer: String,
    pub top_scorer_goals: u32,
}

/// One summary line per league (champion + top scorer) for the current season
/// — the batch-tick summary view, D3-shaped (no raw population).
pub fn get_world_standings() -> Vec<LeagueSummaryDto> {
    let (mut slot, state) = take_state();
    let world = get_world(state.world_seed);
    let league_clubs = world.static_league_clubs();
    let mut pop = goat_world::population::genesis(state.world_seed, &world);
    let season = state.season_number.max(1);
    let (results, _tables) = goat_world::batch_tick::batch_tick_season(
        &mut pop,
        &world,
        &league_clubs,
        state.world_seed,
        season,
        season * 52,
    );
    let out = results
        .iter()
        .map(|r| {
            let league = &world.leagues[r.division];
            LeagueSummaryDto {
                league_name: league.name.clone(),
                nation_name: world.nation_name(league.nation).to_string(),
                tier: league.tier as u8,
                champion: world.clubs[r.champion_club].name.clone(),
                top_scorer: goat_world::history::name_from_seed(pop.seed[r.top_scorer_idx]),
                top_scorer_goals: r.top_scorer_goals,
            }
        })
        .collect();
    *slot = Some(state);
    out
}

/// Debug fingerprint of the loaded world (B.3) — a compact identity line a UI
/// can show in a debug corner to prove two saves share (or don't) a universe.
pub fn get_world_fingerprint() -> String {
    let (mut slot, state) = take_state();
    let seed = state.world_seed;
    let world = get_world(seed);
    let first_club = world
        .clubs
        .first()
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let last_club = world
        .clubs
        .last()
        .map(|c| c.name.clone())
        .unwrap_or_default();
    let out = format!(
        "seed {seed} · {} nations · {} leagues · {} clubs · first {} · last {}",
        world.nations.len(),
        world.leagues.len(),
        world.clubs.len(),
        first_club,
        last_club
    );
    *slot = Some(state);
    out
}

// ── Retirement + final verdict (B.4) ─────────────────────────────────────────

/// Whether the PC must retire now (the hard age rule, bible §8.6).
pub fn should_retire() -> bool {
    with_state(goat_core::state::should_retire)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SchoolVerdictDto {
    pub school: String,
    pub score: i32,
    /// 1-based placement against the backfilled canon (1 = GOAT).
    pub rank: usize,
}

/// The final verdict: every school's placement of the PC against the canon —
/// they disagree by design (bible §8.1). Uses the live career projection.
pub fn get_final_verdict() -> Vec<SchoolVerdictDto> {
    let rankings = with_state(|s| career_legacy(s).rankings);
    rankings
        .iter()
        .enumerate()
        .map(|(i, &(score, rank, _))| SchoolVerdictDto {
            school: goat_meta::pantheon::SCHOOLS[i].name.to_string(),
            score: score.to_int(),
            rank,
        })
        .collect()
}

/// Auto-play or skip the current season round.
pub fn play_round(interactive: bool) -> (GoatGameState, MatchResultDto) {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    *active = None;
    let _ = interactive;
    simulate_round()
}

/// Consume exactly the round shown to the player. Never cancel a live match.
pub fn play_round_once(round_ticket: u64) -> Option<(GoatGameState, MatchResultDto)> {
    let active = ACTIVE_MATCH.lock().unwrap();
    if active.is_some() || round_ticket == 0
        || ROUND_TICKET.load(Ordering::Relaxed) != round_ticket
        || !with_state(goat_world::calendar::league_ready)
    {
        return None;
    }
    Some(simulate_round())
}

// Caller holds ACTIVE_MATCH throughout simulation and publication.
fn simulate_round() -> (GoatGameState, MatchResultDto) {
    let (mut slot, state) = take_state();

    if !goat_world::calendar::league_ready(&state) {
        let snap = build_game_state(&state);
        *slot = Some(state);
        return (
            snap,
            MatchResultDto {
                player_output: 0,
                goals_for: 0,
                goals_against: 0,
                rating_label: String::new(),
                moments: Vec::new(),
                yellow_cards: 0,
                red_card: false,
            },
        );
    }

    let round = state.season_round as usize;
    let old_cal_week = round_to_week(round.min(ROUNDS_PER_SEASON - 1));
    let season = state.season_number;
    let div_idx = state.pc_div_idx as usize;
    let pc_club_id = state.pc_club_idx as usize;
    let world_seed = state.world_seed;
    let world = get_world(world_seed);
    let div_clubs = live_league_clubs(&world, &state, div_idx);

    let match_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xc0ffee;
    let mut match_rng = GoatRng::new(match_seed);

    // A suspended player's club still plays the fixture, but the PC doesn't
    // personally take part (bible AC-06: the ban is served by the round being
    // played, not by the PC's own participation).
    let absence = state.weekly_absence(LEAGUE_COMPETITION_ID);

    // Sim PC match.
    let pc_fixture =
        goat_world::fixture_for_round(world_seed, season, div_idx, &div_clubs, pc_club_id, round);
    let mut participation = None;
    let (pc_goals, pc_assists, pc_decisive, pc_clutch, pc_output, pc_result, match_dto) =
        if let Some(f) = pc_fixture {
            let is_home = f.home == pc_club_id;
            let opp_id = if is_home { f.away } else { f.home };
            let opp = &world.clubs[opp_id];
            let own_str = world.clubs[pc_club_id].strength;

            if let Some(reason) = absence {
                let (gf, ga) =
                    goat_world::sim_team_match_shared(own_str, opp.strength, &mut match_rng);
                (
                    0,
                    0,
                    0,
                    0,
                    0,
                    0i8,
                    MatchResultDto {
                        player_output: 0,
                        goals_for: gf,
                        goals_against: ga,
                        rating_label: reason.code().to_string(),
                        moments: Vec::new(),
                        yellow_cards: 0,
                        red_card: false,
                    },
                )
            } else {
                let pc_id = state.pc_player_id.unwrap_or(0);
                let view = state.players.snapshot(pc_id);

                let ref_personality = {
                    let mut rp_rng = GoatRng::new(match_seed ^ 0xBADCAFE);
                    RefPersonality::from_rng(&mut rp_rng)
                };

                let setup = MatchSetup {
                    player_role: PrimaryPosition::from_u8(state.pc_position)
                        .unwrap_or(PrimaryPosition::ST)
                        .default_role(),
                    player_attrs: view.current,
                    player_familiarity: view.familiarity,
                    own_profile: TacticalProfile::derive(own_str, pc_club_id as u32, world_seed),
                    opp_profile: TacticalProfile::derive(opp.strength, opp_id as u32, world_seed),
                    opp_name: static_str(opp.name.clone()),
                    form: state.pc_form,
                    player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
                        .to_int()
                        .clamp(1, 99) as u8,
                    ref_personality,
                    dirty_rep: state.pc_discipline_rep,
                    player_traits: PlayerTraits::default(),
                    staff_mods: goat_world::staff::club_staff_mods(own_str),
                    // Static-profile path: synthetic sheets until the client
                    // milestone wires real squads (CLIENT-IMPL).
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

                let result =
                    with_beat_lib(|lib| auto_play_match_unified(lib, setup, &mut match_rng));

                participation = result.league_participation();
                let stars = "★".repeat((result.player_output / 20 + 1).clamp(1, 5) as usize)
                    + &"☆".repeat(5 - (result.player_output / 20 + 1).clamp(1, 5) as usize);
                let moments: Vec<String> = result
                    .moments
                    .iter()
                    .filter(|m| m.goal_event.is_some() || m.success)
                    .take(5)
                    .map(|m| {
                        let icon = match m.goal_event {
                            Some(goat_match::beats::ScoreEvent::GoalFor) => "⚽",
                            Some(goat_match::beats::ScoreEvent::AssistFor) => "🅰",
                            Some(goat_match::beats::ScoreEvent::GoalAgainst) => "❌",
                            None => {
                                if m.success {
                                    "✓"
                                } else {
                                    "✗"
                                }
                            }
                        };
                        format!("{icon} {}'  {}", m.minute, m.outcome_text)
                    })
                    .collect();

                let (pc_goals, pc_assists) =
                    goat_match::beats::pc_goal_contributions(&result.goal_credits);
                let pc_decisive = result
                    .moments
                    .iter()
                    .filter(|m| goat_match::sim::is_decisive(m))
                    .count() as u32;
                let pc_clutch = result
                    .moments
                    .iter()
                    .filter(|m| goat_match::sim::is_clutch(m))
                    .count() as u32;
                let pc_result: i8 = if result.goals_for > result.goals_against {
                    1
                } else if result.goals_for < result.goals_against {
                    -1
                } else {
                    0
                };

                (
                    pc_goals,
                    pc_assists,
                    pc_decisive,
                    pc_clutch,
                    result.player_output,
                    pc_result,
                    MatchResultDto {
                        player_output: result.player_output,
                        goals_for: result.goals_for,
                        goals_against: result.goals_against,
                        rating_label: stars,
                        moments,
                        yellow_cards: result.yellow_cards as u32,
                        red_card: result.red_card,
                    },
                )
            }
        } else {
            (
                0,
                0,
                0,
                0,
                0,
                0i8,
                MatchResultDto {
                    player_output: 0,
                    goals_for: 0,
                    goals_against: 0,
                    rating_label: String::new(),
                    moments: Vec::new(),
                    yellow_cards: 0,
                    red_card: false,
                },
            )
        };

    // Sim all round fixtures.
    let all_fixtures = goat_world::round_fixtures(world_seed, season, div_idx, &div_clubs, round);
    let sim_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xfeed;
    let mut sim_rng = GoatRng::new(sim_seed);
    let pc_fixture =
        goat_world::fixture_for_round(world_seed, season, div_idx, &div_clubs, pc_club_id, round);

    let mut round_results: Vec<(u8, u8, u32, u32)> = Vec::new();
    for f in &all_fixtures {
        let is_pc = f.home == pc_club_id || f.away == pc_club_id;
        let (gf, ga) = if is_pc {
            if let Some(ref pf) = pc_fixture {
                if pf.home == pc_club_id {
                    (match_dto.goals_for, match_dto.goals_against)
                } else {
                    (match_dto.goals_against, match_dto.goals_for)
                }
            } else {
                (0, 0)
            }
        } else {
            goat_world::sim_team_match_shared(
                world.clubs[f.home].strength,
                world.clubs[f.away].strength,
                &mut sim_rng,
            )
        };
        let h_pos = div_clubs.iter().position(|&c| c == f.home).unwrap_or(0) as u8;
        let a_pos = div_clubs.iter().position(|&c| c == f.away).unwrap_or(0) as u8;
        round_results.push((h_pos, a_pos, gf, ga));
    }

    let mut state = state;
    if let Some(effects) = participation {
        state = reduce(state, effects, &mut GoatRng::new(0));
    }
    state = goat_core::weekly_discipline::WeeklyRound {
        competition_id: LEAGUE_COMPETITION_ID,
        pc_goals,
        pc_assists,
        pc_decisive_count: pc_decisive,
        pc_clutch_count: pc_clutch,
        fixture_importance: goat_core::state::FixtureImportance::League,
        pc_output,
        pc_result,
        round_results,
        rest_weeks: goat_world::rest_weeks_after_round(round),
        week_ends: goat_world::week_ends_after_round(round),
        yellow_cards: match_dto.yellow_cards,
        red_card: match_dto.red_card,
    }
    .apply(state);

    state = goat_world::weekly_national::after_round(state, &world);
    // Training flag is reset by the ApplyRoundResult reducer (the player can
    // train before each round). Update the stored calendar week if it changed.
    let new_cal_week = round_to_week((state.season_round as usize).min(ROUNDS_PER_SEASON - 1));
    if new_cal_week != old_cal_week {
        state.pc_current_calendar_week = new_cal_week as u32;
    }

    rotate_round();
    let snap = build_game_state(&state);
    *slot = Some(state);
    (snap, match_dto)
}

/// Get every fixture for the player's club across the full season, not just
/// the current calendar week. Fixture generation is deterministic and pure
/// (see `goat_world::fixtures` — "never stored, always recomputed"), so the
/// entire season's schedule already exists the moment a season starts; this
/// just exposes it instead of recomputing only the current week's slice.
pub fn get_full_season_fixtures() -> Vec<WeekFixtureDto> {
    with_state(|s| {
        if s.season_number == 0 {
            return Vec::new();
        }
        let div_idx = s.pc_div_idx as usize;
        let pc_club_id = s.pc_club_idx as usize;
        let season_year = s.career_base_year + s.season_number.saturating_sub(1);
        let world = get_world(s.world_seed);
        let div_clubs = &live_league_clubs(&world, s, div_idx);

        goat_world::fixtures_for_club(
            s.world_seed,
            s.season_number,
            div_idx,
            div_clubs,
            pc_club_id,
        )
        .into_iter()
        .map(|f| {
            let cal_week = round_to_week(f.round);
            let slot = week_to_rounds(cal_week)
                .position(|r| r == f.round)
                .unwrap_or(0);
            let is_home = f.home == pc_club_id;
            let opp_id = if is_home { f.away } else { f.home };
            WeekFixtureDto {
                round: f.round as u32,
                calendar_week: cal_week as u32,
                opponent: world.clubs[opp_id].name.to_string(),
                opp_strength: world.clubs[opp_id].strength,
                is_home,
                played: (f.round as u32) < s.season_round,
                date: format_match_date(season_year, cal_week, slot),
            }
        })
        .collect()
    })
}

/// Get the current league table.
pub fn get_table() -> Vec<TableRowDto> {
    with_state(|s| {
        if s.season_number == 0 {
            return Vec::new();
        }
        let div_idx = s.pc_div_idx as usize;
        let world = get_world(s.world_seed);
        let div_clubs = &live_league_clubs(&world, s, div_idx);
        let table = Table::from_raw(&s.table_raw, div_clubs);
        let sorted = table.sorted();
        sorted
            .iter()
            .enumerate()
            .map(|(rank, e)| TableRowDto {
                position: rank as u32 + 1,
                club_name: world.clubs[e.club_id].name.to_string(),
                played: e.played(),
                won: e.w,
                drawn: e.d,
                lost: e.l,
                goals_for: e.gf,
                goals_against: e.ga,
                points: e.points(),
                is_player_club: e.club_id == s.pc_club_idx as usize,
            })
            .collect()
    })
}

/// Get all 30 attributes as DTOs.
pub fn get_attributes() -> Vec<AttrDto> {
    with_state(|s| {
        let pc_id = match s.pc_player_id {
            Some(id) => id,
            None => return Vec::new(),
        };
        let view = s.players.snapshot(pc_id);
        let family_names = [
            "pace",
            "pace",
            "shooting",
            "shooting",
            "shooting",
            "shooting",
            "shooting",
            "passing",
            "passing",
            "passing",
            "passing",
            "passing",
            "dribbling",
            "dribbling",
            "dribbling",
            "dribbling",
            "dribbling",
            "defending",
            "defending",
            "defending",
            "defending",
            "defending",
            "defending",
            "physical",
            "physical",
            "physical",
            "physical",
            "physical",
            "physical",
            "physical",
        ];
        (0..NUM_ATTRS)
            .map(|i| AttrDto {
                name: ATTR_NAMES[i].to_string(),
                current: view.current[i].to_int(),
                potential: view.potential[i].to_int(),
                family: family_names.get(i).copied().unwrap_or("other").to_string(),
            })
            .collect()
    })
}

/// Get family averages.
pub fn get_families() -> FamilyDto {
    with_state(|s| {
        let pc_id = match s.pc_player_id {
            Some(id) => id,
            None => {
                return FamilyDto {
                    pace: 0,
                    shooting: 0,
                    passing: 0,
                    dribbling: 0,
                    defending: 0,
                    physical: 0,
                }
            }
        };
        let view = s.players.snapshot(pc_id);
        let f = derive_attrs(&view.current);
        FamilyDto {
            pace: f.pace.to_int(),
            shooting: f.shooting.to_int(),
            passing: f.passing.to_int(),
            dribbling: f.dribbling.to_int(),
            defending: f.defending.to_int(),
            physical: f.physical.to_int(),
        }
    })
}

/// Get all 14 roles sorted by rating.
pub fn get_roles() -> Vec<RoleDto> {
    with_state(|s| {
        let pc_id = match s.pc_player_id {
            Some(id) => id,
            None => return Vec::new(),
        };
        let view = s.players.snapshot(pc_id);
        let mut roles: Vec<RoleDto> = RoleId::ALL
            .iter()
            .map(|&r| {
                let tier = view.familiarity[r as usize];
                RoleDto {
                    name: r.name().to_string(),
                    rating: role_rating(&view.current, r, tier).to_int(),
                    familiarity: tier.name().to_string(),
                }
            })
            .collect();
        roles.sort_by_key(|r| std::cmp::Reverse(r.rating));
        roles
    })
}

pub struct NationalTeamDto {
    pub nationality: String,
    pub competition: String,
    pub status: String,
    pub week: u32,
    pub called_up: bool,
    pub starts: u32,
    pub goals: u32,
    pub team_matches: u32,
    pub team_goals: u32,
    pub champion: bool,
    pub caps: u32,
    pub international_goals: u32,
    pub world_cups: u32,
    pub continental_titles: u32,
}

/// Read-only. Both match paths commit the national window with the club round.
pub fn get_national_team() -> Option<NationalTeamDto> {
    let game = GAME.lock().expect("state lock poisoned");
    let s = game.as_ref()?;
    let summary = goat_world::weekly_national::summary(s, &get_world(s.world_seed));
    let report = s.national_window;
    Some(NationalTeamDto {
        nationality: s.pc_nationality.clone(),
        competition: summary.competition.into(),
        status: summary.status.into(),
        week: goat_world::weekly_national::WEEK as u32,
        called_up: report.is_some_and(|r| r.called_up),
        starts: report.map_or(0, |r| r.starts),
        goals: report.map_or(0, |r| r.goals),
        team_matches: report.map_or(0, |r| r.team_matches),
        team_goals: report.map_or(0, |r| r.team_goals),
        champion: report.is_some_and(|r| r.champion),
        caps: summary.caps,
        international_goals: summary.goals,
        world_cups: summary.world_cups,
        continental_titles: summary.continental_titles,
    })
}

/// Get legacy axes and school rankings.
pub fn get_legacy() -> LegacyDto {
    with_state(|s| {
        let legacy = career_legacy(s);
        let axes = legacy.axes;
        let rankings = legacy.rankings;
        let rep = compute_reputation(s.pc_sporting_rep, s.pc_discipline_rep, s.pc_club_fan_rep);

        LegacyDto {
            axes: AXIS_NAMES
                .iter()
                .zip(axes.as_array().iter())
                .map(|(&name, val)| LegacyAxisDto {
                    name: name.to_string(),
                    value: val.to_int(),
                })
                .collect(),
            rankings: rankings
                .iter()
                .enumerate()
                .map(|(i, &(score, rank, total))| SchoolRankingDto {
                    school_name: SCHOOLS[i].name.to_string(),
                    school_tagline: SCHOOLS[i].tagline.to_string(),
                    score: score.to_int(),
                    rank: rank as u32,
                    total: total as u32,
                })
                .collect(),
            reputation_label: rep.label().to_string(),
            sporting_rep: rep.sporting.to_int(),
            character_rep: rep.character.to_int(),
            club_fan_rep: rep.club_fan.to_int(),
        }
    })
}

/// Compute season awards (call after season ends).
pub fn get_season_awards() -> Vec<AwardDto> {
    with_state(|s| {
        let pc_id = match s.pc_player_id {
            Some(id) => id,
            None => return Vec::new(),
        };
        let view = s.players.snapshot(pc_id);
        let season_avg = if s.pc_season_matches > 0 {
            s.pc_season_output / s.pc_season_matches as i32
        } else {
            0
        };

        let poty = compute_player_of_year(
            &view.name,
            season_avg,
            s.pc_season_goals,
            s.season_number,
            s.world_seed,
        );
        let boot =
            compute_golden_boot(&view.name, s.pc_season_goals, s.season_number, s.world_seed);

        vec![poty, boot]
            .into_iter()
            .map(|a| AwardDto {
                award_name: a.award_name.to_string(),
                winner_name: a.winner_name.clone(),
                runner_up: a.runner_up_name.clone().unwrap_or_default(),
                pc_won: a.pc_won,
                pc_score: a.pc_score,
                winner_score: a.winner_score,
            })
            .collect()
    })
}

/// Apply end-of-season legacy update (call after rendering awards).
pub fn apply_season_end() -> GoatGameState {
    close_weekly_season(None)
}

fn close_weekly_season(bonus: Option<i64>) -> GoatGameState {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    let (mut slot, mut state) = take_state();
    if !state.can_settle_weekly_season(ROUNDS_PER_SEASON as u32) {
        state.finish_weekly_retirement(ROUNDS_PER_SEASON as u32);
        let snapshot = build_game_state(&state);
        *slot = Some(state);
        return snapshot;
    }
    *active = None;
    let div_idx = state.pc_div_idx as usize;
    let world = get_world(state.world_seed);
    let div_clubs = &live_league_clubs(&world, &state, div_idx);
    let table = Table::from_raw(&state.table_raw, div_clubs);
    let finish_pos = table.position_of(state.pc_club_idx as usize) as u32;
    let (state, _) = goat_meta::settle_weekly_season_with_economy(
        state,
        ROUNDS_PER_SEASON as u32,
        finish_pos,
        bonus,
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Start the next season.
pub fn start_next_season() -> GoatGameState {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    let (mut slot, state) = take_state();
    let mut state = state.prepare_weekly_opener(ROUNDS_PER_SEASON as u32);
    if !state.can_start_next_weekly_season(ROUNDS_PER_SEASON as u32) {
        let snapshot = build_game_state(&state);
        *slot = Some(state);
        return snapshot;
    }
    *active = None;

    advance_weekly_pyramid(&get_world(state.world_seed), &mut state);

    let state = reduce(
        state,
        Intent::StartSeason { fixtures: vec![] },
        &mut GoatRng::new(0),
    );
    rotate_round();
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Accept a transfer offer identified by club_id.
pub fn accept_transfer(club_id: u32, wage: i64, length: u32) -> GoatGameState {
    let active = ACTIVE_MATCH.lock().unwrap();
    if active.is_some()
        || !get_transfer_offers().iter().any(|o| {
            (o.club_id, o.wage, o.length) == (club_id, wage, length)
        })
    {
        return with_state(build_game_state);
    }
    let (mut slot, state) = take_state();
    let world = get_world(state.world_seed);
    let state = goat_world::promotion::transfer_weekly_player(
        &world,
        state,
        club_id as usize,
        wage,
        length,
    );
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Agitate for a transfer (advance power ladder, burn rep).
pub fn agitate_for_transfer() -> GoatGameState {
    let _active = ACTIVE_MATCH.lock().unwrap();
    if !with_state(|s| {
        s.can_start_next_weekly_season(ROUNDS_PER_SEASON as u32) && !s.pc_moved_this_window
    }) {
        return with_state(build_game_state);
    }
    let (mut slot, state) = take_state();
    let state = reduce(state, Intent::AgitateForTransfer, &mut GoatRng::new(0));
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Generate transfer offers for the current window.
pub fn get_transfer_offers() -> Vec<TransferOfferDto> {
    with_state(|s| {
        if s.pc_moved_this_window || !s.can_start_next_weekly_season(ROUNDS_PER_SEASON as u32) {
            return Vec::new();
        }
        let pc_id = match s.pc_player_id {
            Some(id) => id,
            None => return Vec::new(),
        };
        let view = s.players.snapshot(pc_id);
        let form = s.pc_form.to_int();
        let age = view.age_weeks / 52;
        if form < 55 || age >= 34 {
            return Vec::new();
        }

        let world = get_world(s.world_seed);
        let mut rng = GoatRng::new(s.world_seed ^ ((s.season_number as u64) << 32) ^ 0xA11BEEF);
        let n = rng.next_range_u64(0, 2) as usize;
        let num_leagues = world.leagues.len() as u64;
        let mut offers = Vec::new();
        for _ in 0..n {
            let target_div = ((s.pc_div_idx as u64 + 1 + rng.next_range_u64(0, num_leagues - 2))
                % num_leagues) as usize;
            let league_clubs = &live_league_clubs(&world, s, target_div);
            let club_pos = rng.next_range_u64(0, league_clubs.len() as u64 - 1) as usize;
            let club_id = league_clubs[club_pos];
            if club_id == s.pc_club_idx as usize {
                continue;
            }
            let wage = s.pc_wage_annual
                + (world.clubs[club_id].strength as i64 * 2)
                + rng.next_range_u64(0, 50) as i64;
            let length = 2 + rng.next_range_u64(0, 2) as u32;
            offers.push(TransferOfferDto {
                club_id: club_id as u32,
                club_name: world.clubs[club_id].name.to_string(),
                div_name: world.leagues[target_div].name.clone(),
                wage,
                length,
                strength: world.clubs[club_id].strength,
            });
        }
        offers
    })
}

/// Get all peers in the cohort.
pub fn get_peers() -> Vec<PeerDto> {
    with_state(|s| {
        s.pc_peers
            .iter()
            .enumerate()
            .map(|(i, p)| PeerDto {
                name: p.name.clone(),
                nationality: p.nationality.to_string(),
                career_goals: p.career_goals,
                career_matches: p.career_matches,
                avg_output: p.avg_output,
                titles: p.titles,
                is_rival: s.pc_rival_idx == Some(i),
            })
            .collect()
    })
}

/// Retire the player.
pub fn retire() -> GoatGameState {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    *active = None;
    let (mut slot, state) = take_state();
    let state = reduce(state, Intent::Retire, &mut GoatRng::new(0));
    let snap = build_game_state(&state);
    *slot = Some(state);
    snap
}

/// Save game to file at `path`.
pub fn save_game(path: String) -> bool {
    with_state(|s| {
        if let Some(pc_id) = s.pc_player_id {
            let view = s.players.snapshot(pc_id);
            let data = goat_save::save::from_world_state(s, &view);
            goat_save::save::save_to_file(&data, &path).is_ok()
        } else {
            false
        }
    })
}

/// Load game from file at `path`.
pub fn load_game(path: String) -> Option<GoatGameState> {
    match goat_save::save::load_from_file_mobile(&path) {
        Ok(data) => {
            let world = get_world(data.world_seed);
            let mut state = goat_save::save::to_world_state(&data, &world);
            state.finish_weekly_retirement(ROUNDS_PER_SEASON as u32);
            Some(replace_career(state))
        }
        Err(_) => None,
    }
}

/// Get a snapshot without mutating state.
pub fn get_state() -> Option<GoatGameState> {
    let lock = GAME.lock().ok()?;
    lock.as_ref().map(build_game_state)
}

/// Start an interactive match for the current season round.
/// Returns `None` if there is no fixture this round, or if the PC is
/// suspended — a suspended player doesn't personally take part (bible
/// AC-06); callers should fall back to `play_round`, which auto-sims the
/// club's match without the PC and serves one match of the ban.
pub fn start_interactive_match() -> Option<ActiveBeatDto> {
    open_match(false, &mut None, None)
}

// Process-local, independent of career seed, save data and simulation RNG.
fn fresh_ticket() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Open the displayed round only, pairing the ticket with the rendered beat.
pub fn start_match_once(round_ticket: u64) -> Option<ActiveBeatDto> {
    let mut ticket = None;
    let mut beat = open_match(true, &mut ticket, Some(round_ticket))?;
    beat.beat_ticket = ticket?;
    Some(beat)
}

pub fn choose_once(beat_ticket: u64, choice_idx: u8) -> Option<BeatOutcomeDto> {
    let (mut outcome, next) = crate::weekly_session::choose(beat_ticket, choice_idx)?;
    if let Some(beat) = outcome.next_beat.as_mut() {
        beat.beat_ticket = next?;
    }
    Some(outcome)
}

pub(crate) fn open_match(
    guarded: bool,
    ticket: &mut Option<u64>,
    round: Option<u64>,
) -> Option<ActiveBeatDto> {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    if round.is_some_and(|id| id == 0 || id != ROUND_TICKET.load(Ordering::Relaxed)) {
        return None;
    }
    if let Some(session) = active.as_ref() {
        if session.ticket.is_some() != guarded {
            return None;
        }
        *ticket = session.ticket;
        return Some(beat_to_dto(
            session.state.current_beat()?,
            &session.state,
            &session.opp_name,
        ));
    }
    let session = with_state(|s| -> Option<ActiveMatchSession> {
        if !goat_world::calendar::league_ready(s)
            || s.weekly_absence(LEAGUE_COMPETITION_ID).is_some()
        {
            return None;
        }
        let round = s.season_round as usize;
        let div_idx = s.pc_div_idx as usize;
        let pc_club_id = s.pc_club_idx as usize;
        let world_seed = s.world_seed;
        let season = s.season_number;
        let world = get_world(world_seed);
        let div_clubs = &live_league_clubs(&world, s, div_idx);

        let pc_fixture = goat_world::fixture_for_round(
            world_seed, season, div_idx, div_clubs, pc_club_id, round,
        )?;
        let is_home = pc_fixture.home == pc_club_id;
        let opp_id = if is_home {
            pc_fixture.away
        } else {
            pc_fixture.home
        };
        let opp = &world.clubs[opp_id];
        let own_str = world.clubs[pc_club_id].strength;

        let pc_id = s.pc_player_id?;
        let view = s.players.snapshot(pc_id);

        let match_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xc0ffee;
        let mut rng = GoatRng::new(match_seed);
        let ref_personality = {
            let mut rp_rng = GoatRng::new(match_seed ^ 0xBADCAFE);
            RefPersonality::from_rng(&mut rp_rng)
        };

        let setup = MatchSetup {
            player_role: PrimaryPosition::from_u8(s.pc_position)
                .unwrap_or(PrimaryPosition::ST)
                .default_role(),
            player_attrs: view.current,
            player_familiarity: view.familiarity,
            own_profile: TacticalProfile::derive(own_str, pc_club_id as u32, world_seed),
            opp_profile: TacticalProfile::derive(opp.strength, opp_id as u32, world_seed),
            opp_name: static_str(opp.name.clone()),
            form: s.pc_form,
            player_aggression: view.current[goat_core::attrs::AttrId::Aggression as usize]
                .to_int()
                .clamp(1, 99) as u8,
            ref_personality,
            dirty_rep: s.pc_discipline_rep,
            player_traits: PlayerTraits::default(),
            staff_mods: goat_world::staff::club_staff_mods(own_str),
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

        let ms = with_beat_lib(|lib| start_match_unified(lib, setup, &mut rng));
        Some(ActiveMatchSession {
            ticket: guarded.then(fresh_ticket),
            state: ms,
            rng,
            round,
            pc_club_id,
            div_idx,
            season,
            world_seed,
            opp_name: opp.name.clone(),
        })
    })?;

    // GAME lock dropped. Now store in ACTIVE_MATCH and return first beat.
    let beat = session.state.current_beat()?;
    let opp = session.opp_name.clone();
    let dto = beat_to_dto(beat, &session.state, &opp);
    *ticket = session.ticket;
    *active = Some(session);
    Some(dto)
}

/// Resolve a player choice for the current interactive match beat.
/// Returns `None` if no match is active.
pub fn make_beat_choice(choice_idx: u8) -> Option<BeatOutcomeDto> {
    resolve_choice(choice_idx, &mut None)
}

pub(crate) fn resolve_choice(
    choice_idx: u8,
    ticket: &mut Option<u64>,
) -> Option<BeatOutcomeDto> {
    let mut active = ACTIVE_MATCH.lock().unwrap();
    let current = active.as_ref()?;
    if current.ticket != *ticket {
        return None;
    }
    current.state.current_beat()?.choices.get(usize::from(choice_idx))?;
    *ticket = None;
    let mut session = active.take()?;

    let previous_len = session.state.moments.len();
    let prev_yellow_cards = session.state.yellow_cards;
    let prev_red_card = session.state.red_card;
    let prev_output = session.state.player_output;

    session.state = with_beat_lib(|lib| {
        advance_beat(session.state, choice_idx as usize, lib, &mut session.rng)
    });

    let last = session.state.choice_moment_since(previous_len)?;
    let goal_for = matches!(
        last.goal_event,
        Some(ScoreEvent::GoalFor | ScoreEvent::AssistFor)
    );
    let goal_against = last.goal_event == Some(ScoreEvent::GoalAgainst);
    let yellow_card = session.state.yellow_cards > prev_yellow_cards;
    let red_card = !prev_red_card && session.state.red_card;
    let output_delta = session.state.player_output - prev_output;
    let success = last.success;
    let outcome_text = last.outcome_text.to_string();
    let opp_name = session.opp_name.clone();

    if session.state.is_complete {
        let participation = session.state.final_result.as_ref()?.league_participation();
        let (pc_goals, pc_assists) =
            goat_match::beats::pc_goal_contributions(&session.state.goal_credits);
        let pc_decisive = session
            .state
            .moments
            .iter()
            .filter(|m| goat_match::sim::is_decisive(m))
            .count() as u32;
        let pc_clutch = session
            .state
            .moments
            .iter()
            .filter(|m| goat_match::sim::is_clutch(m))
            .count() as u32;
        let pc_output = session.state.player_output;
        let goals_for = session.state.goals_for;
        let goals_against = session.state.goals_against;
        let pc_result: i8 = if goals_for > goals_against {
            1
        } else if goals_for < goals_against {
            -1
        } else {
            0
        };
        let yc = session.state.yellow_cards;
        let rc = session.state.red_card;

        let stars = "★".repeat((pc_output / 20 + 1).clamp(1, 5) as usize)
            + &"☆".repeat(5 - (pc_output / 20 + 1).clamp(1, 5) as usize);
        let moment_texts: Vec<String> = session
            .state
            .moments
            .iter()
            .filter(|m| m.goal_event.is_some() || m.success)
            .take(5)
            .map(|m| {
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
                format!("{icon} {}'  {}", m.minute, m.outcome_text)
            })
            .collect();
        let match_dto = MatchResultDto {
            player_output: pc_output,
            goals_for,
            goals_against,
            rating_label: stars,
            moments: moment_texts,
            yellow_cards: yc as u32,
            red_card: rc,
        };

        let round = session.round;
        let pc_club_id = session.pc_club_id;
        let div_idx = session.div_idx;
        let season = session.season;
        let world_seed = session.world_seed;
        let world = get_world(world_seed);
        // Apply results to world state.
        let gs = {
            let (mut slot, state) = take_state();
            let div_clubs = live_league_clubs(&world, &state, div_idx);
            let old_cal_week = round_to_week(round.min(ROUNDS_PER_SEASON - 1));
            let all_fixtures =
                goat_world::round_fixtures(world_seed, season, div_idx, &div_clubs, round);
            let sim_seed = world_seed ^ ((season as u64) << 32) ^ (round as u64) ^ 0xfeed;
            let mut sim_rng = GoatRng::new(sim_seed);
            let pc_fixture = goat_world::fixture_for_round(
                world_seed, season, div_idx, &div_clubs, pc_club_id, round,
            );

            let mut round_results: Vec<(u8, u8, u32, u32)> = Vec::new();
            for f in &all_fixtures {
                let is_pc = f.home == pc_club_id || f.away == pc_club_id;
                let (gf, ga) = if is_pc {
                    if let Some(ref pf) = pc_fixture {
                        if pf.home == pc_club_id {
                            (goals_for, goals_against)
                        } else {
                            (goals_against, goals_for)
                        }
                    } else {
                        (0, 0)
                    }
                } else {
                    goat_world::sim_team_match_shared(
                        world.clubs[f.home].strength,
                        world.clubs[f.away].strength,
                        &mut sim_rng,
                    )
                };
                let h_pos = div_clubs.iter().position(|&c| c == f.home).unwrap_or(0) as u8;
                let a_pos = div_clubs.iter().position(|&c| c == f.away).unwrap_or(0) as u8;
                round_results.push((h_pos, a_pos, gf, ga));
            }

            let mut state = state;
            if let Some(effects) = participation {
                state = reduce(state, effects, &mut GoatRng::new(0));
            }
            state = goat_core::weekly_discipline::WeeklyRound {
                competition_id: LEAGUE_COMPETITION_ID,
                pc_goals,
                pc_assists,
                pc_decisive_count: pc_decisive,
                pc_clutch_count: pc_clutch,
                fixture_importance: goat_core::state::FixtureImportance::League,
                pc_output,
                pc_result,
                round_results,
                rest_weeks: goat_world::rest_weeks_after_round(round),
                week_ends: goat_world::week_ends_after_round(round),
                yellow_cards: yc as u32,
                red_card: rc,
            }
            .apply(state);

            state = goat_world::weekly_national::after_round(state, &world);
            // Training flag is reset by the ApplyRoundResult reducer.
            let new_cal_week =
                round_to_week((state.season_round as usize).min(ROUNDS_PER_SEASON - 1));
            if new_cal_week != old_cal_week {
                state.pc_current_calendar_week = new_cal_week as u32;
            }

            rotate_round();
            let snap = build_game_state(&state);
            *slot = Some(state);
            snap
        };

        Some(BeatOutcomeDto {
            success,
            outcome_text,
            output_delta,
            goal_for,
            goal_against,
            yellow_card,
            red_card,
            player_output: pc_output,
            goals_for,
            goals_against,
            is_complete: true,
            next_beat: None,
            final_result: Some(match_dto),
            game_state: Some(gs),
        })
    } else {
        let player_output = session.state.player_output;
        let goals_for = session.state.goals_for;
        let goals_against = session.state.goals_against;
        let next_beat = session
            .state
            .current_beat()
            .map(|b| beat_to_dto(b, &session.state, &opp_name));
        session.ticket = session.ticket.map(|_| fresh_ticket());
        *ticket = session.ticket;
        *active = Some(session);

        Some(BeatOutcomeDto {
            success,
            outcome_text,
            output_delta,
            goal_for,
            goal_against,
            yellow_card,
            red_card,
            player_output,
            goals_for,
            goals_against,
            is_complete: false,
            next_beat,
            final_result: None,
            game_state: None,
        })
    }
}

#[cfg(test)]
mod credit_tests {
    use super::*;

    #[test]
    fn mobile_round_persists_credited_goals_and_assists() {
        // In seed 9's opener a teammate finishes the PC's pass. The engine
        // records the team's only goal as GoalFor, with the PC as its assist.
        for interactive in [false, true] {
            new_game("Player".into(), 0, 0, 9, 0, None);
            // Keep the original seed-9 player's attributes for this credit
            // fixture, placing him at the opener without training changes.
            with_state_mut(|s| {
                let id = s.pc_player_id.unwrap();
                let opening_age = s.players.get_age_weeks(id)
                    + goat_world::calendar::PRE_SEASON_WEEKS as u32;
                s.players.set_age_weeks(id, opening_age);
            });
            let (snapshot, result) = if interactive {
                start_interactive_match().expect("opening fixture");
                loop {
                    let choice = {
                        let session = ACTIVE_MATCH.lock().unwrap();
                        let active = &session.as_ref().unwrap().state;
                        goat_match::contest::auto_pick_generated_choice(
                            &active.current_beat().unwrap().choices,
                            &active.setup.player_attrs,
                        )
                    };
                    let outcome = make_beat_choice(choice as u8).unwrap();
                    if outcome.is_complete {
                        break (outcome.game_state.unwrap(), outcome.final_result.unwrap());
                    }
                }
            } else {
                play_round(false)
            };
            assert_eq!(result.goals_for, 1);
            assert_eq!(snapshot.season_goals, 0);
            assert_eq!(with_state(|s| s.pc_season_assists), 1);
        }
    }
}

/// Transient P0 view. No access to the active career or save slot.
pub struct TrialView {
    pub title: String,
    pub cue: String,
    pub choices: Vec<String>,
    pub history: Vec<String>,
    pub done: bool,
}

/// Replay at most 60 ticks and their decisions. Keeping the short command list
/// in the route avoids global session state and stale cross-route commands.
#[flutter_rust_bridge::frb(sync)]
pub fn trial_match(
    seed: u32,
    short: bool,
    deep: bool,
    bench: bool,
    pressure: u8,
    commands: Vec<i32>,
) -> TrialView {
    use goat_match::flow::{Input, Style, Trial};
    let mut input = Input::demo(seed.into());
    input.style = if short { Style::Short } else { Style::Direct };
    input.high_line = !deep;
    input.on_pitch = !bench;
    input.pressure = pressure.min(100);
    let mut t = Trial::new(input, 1).expect("validated demo");
    let mut turns = 0;
    for command in commands.into_iter().take(120) {
        let token = t.token();
        if let Some(d) = t.waiting() {
            let a = if command == -2 {
                Some(d.preferred)
            } else {
                d.actions.get(command as usize).copied()
            };
            if let Some(action) = a {
                if t.choose(token, action) {
                    turns += 1;
                }
            }
        } else if command == -1 {
            t.advance(token);
        }
    }
    let [home, away] = t.score();
    let time = if t.finished() {
        "Hết 15 phút".into()
    } else {
        format!("Phút {} / 15", t.minute())
    };
    TrialView {
        title: format!(
            "{time}   ·   {home} – {away}\nSức {}   ·   {turns} lượt",
            t.stamina()
        ),
        cue: t.waiting().map(|d| d.cue.to_owned()).unwrap_or_default(),
        choices: t
            .waiting()
            .into_iter()
            .flat_map(|d| d.actions.iter().map(|a| a.label().to_owned()))
            .collect(),
        history: t
            .events()
            .iter()
            .rev()
            .skip(usize::from(t.waiting().is_some()))
            .map(|e| {
                format!(
                    "{}′   {}   ({}–{}, sức {})",
                    e.minute, e.message, e.score[0], e.score[1], e.stamina
                )
            })
            .collect(),
        done: t.finished(),
    }
}

#[flutter_rust_bridge::frb(sync)]
pub fn trial_contract(branch: u8) -> TrialView {
    use goat_core::promise::{trial, Package, Status};
    let offer = trial::offer();
    let mut v = TrialView {
        title: "Hợp đồng mẫu".into(),
        cue: trial::preview(&offer),
        choices: vec!["1 · Ký gói linh hoạt".into(), "2 · Ký gói cam kết".into()],
        history: vec![],
        done: false,
    };
    if !(1..=4).contains(&branch) {
        return v;
    }
    let mut c = offer
        .sign(if branch == 1 {
            Package::Flexible
        } else {
            Package::Promised
        })
        .unwrap();
    v.history.push(trial::signed(&c));
    v.done = true;
    v.choices.clear();
    v.cue = trial::FLEXIBLE.into();
    if c.progress().is_some() {
        for f in trial::fixtures() {
            let credit = c.record(&f).unwrap();
            let p = c.progress().unwrap();
            v.history.push(trial::receipt(f.id.number, credit, p));
            match p.status {
                Status::Fulfilled => {
                    v.cue = trial::FULFILLED.into();
                    break;
                }
                Status::Breached if branch == 3 => {
                    c.request_exit().unwrap();
                    v.cue = trial::EXIT.into();
                    break;
                }
                Status::Breached if branch == 4 && p.can_extend() => {
                    c.extend().unwrap();
                }
                Status::Breached => {
                    v.done = false;
                    v.title = "CLB thất hứa".into();
                    v.cue = v.history.pop().unwrap();
                    v.choices.push("Xin ra đi miễn phạt".into());
                    if p.can_extend() {
                        v.choices.push("Cho HLV thêm 2 trận".into());
                    }
                    break;
                }
                _ => {}
            }
        }
    }
    v.history.reverse();
    v
}

// The selected outfield slot receives the career player.
pub(crate) fn pitch_lineup(seed: u32, controlled: usize, state: Option<&WorldState>) -> Vec<goat_core::player::PlayerView> {
    use goat_world::population;
    let world_seed = state.map_or(u64::from(seed), |s| s.world_seed);
    let world = get_world(world_seed);
    let own = state.map_or(0, |s| s.pc_club_idx as usize);
    let opponent = state
        .and_then(|s| {
            let division = s.pc_div_idx as usize;
            let clubs = live_league_clubs(&world, s, division);
            goat_world::fixture_for_round(
                world_seed,
                s.season_number.max(1),
                division,
                &clubs,
                own,
                (s.season_round as usize).min(ROUNDS_PER_SEASON - 1),
            )
            .map(|f| if f.home == own { f.away } else { f.home })
        })
        .unwrap_or(if own == 0 { 1 } else { 0 });
    let weeks = state.map_or(0, |s| s.pc_epoch_day / 7);
    let pop = population::genesis(world_seed, &world);
    let mut roster = Vec::with_capacity(22);
    for club in [own, opponent] {
        let mut squad: Vec<_> = (0..pop.len())
            .filter(|&i| pop.club[i] as usize == club && !pop.is_retired(i, weeks))
            .collect();
        for slot in 0..11 {
            if club == own && slot == controlled {
                if let Some(pc) =
                    state.and_then(|s| s.pc_player_id.map(|id| s.players.snapshot(id)))
                {
                    roster.push(pc);
                    continue;
                }
            }
            let group = match slot {
                0..=4 => 0,
                5..=7 => 1,
                _ => 2,
            };
            let candidate = squad
                .iter()
                .enumerate()
                .max_by_key(|&(_, &i)| (pop.position[i] == group, pop.current_ovr(i, weeks)))
                .map(|(n, _)| n);
            let player = candidate
                .and_then(|n| {
                    let i = squad.swap_remove(n);
                    pop.promote(
                        i,
                        weeks,
                        goat_world::history::name_from_seed(pop.seed[i]),
                        &world,
                    )
                })
                .unwrap_or_else(|| {
                    // Older saves can outlive the genesis squad. Fill the empty place
                    // with a deterministic club-trained player for this exhibition.
                    let key =
                        world_seed ^ ((club as u64) << 32) ^ ((weeks as u64) << 8) ^ slot as u64;
                    goat_core::generation::generate_player_biased(
                        key,
                        &CreationChoices {
                            name: goat_world::history::name_from_seed(key),
                            primary_position: [
                                PrimaryPosition::CB,
                                PrimaryPosition::CM,
                                PrimaryPosition::ST,
                            ][group as usize],
                            primary_role: None,
                            nationality: world.nation_name(world.clubs[club].nation).into(),
                            club: world.clubs[club].name.clone(),
                        },
                        Some(&world.clubs[club].tactical_identity),
                    )
                });
            roster.push(player);
        }
    }
    roster
}

/// Independent native pitch session. Requests use tick and session guards.
pub fn pitch_request(command: String) -> Result<String, String> {
    use goat_match::pitch2d::Match;
    use serde_json::{json, Value};
    struct PendingMoment {
        ticket: String,
        payload: Value,
    }
    struct CommittedMoment {
        ticket: String,
        result: Value,
        ack: Value,
    }
    struct Session {
        id: u64,
        turn: Option<u64>,
        fixture_tick: Option<usize>,
        pending_moment: Option<PendingMoment>,
        committed_moment: Option<CommittedMoment>,
        game: Match,
        match_id: String,
        names: Vec<String>,
        revision: u64,
        ratings: Vec<[i32; 4]>,
        saved_dir: Option<String>,
        tick: usize,
        initial: Option<Match>,
        commands: Vec<Value>,
        previous: Option<(Match, usize, usize)>,
    }
    static SESSION: Mutex<Option<Session>> = Mutex::new(None);
    let v: Value = serde_json::from_str(&command).map_err(|e| e.to_string())?;
    let mut guard = SESSION.lock().map_err(|_| "Session locked")?;
    if let Some(dir) = v["historyDir"].as_str() {
        if v["listReports"] == true {
            return crate::pitch_history::list(dir);
        }
        if let Some(id) = v["replayReport"].as_str() {
            let report: Value = serde_json::from_str(&crate::pitch_history::load(dir, id)?)
                .map_err(|e| e.to_string())?;
            let game = crate::pitch_history::replay(&report, id)?;
            return Ok(json!({"teams":game.totals(),"actions":game.records()}).to_string());
        }
        if let Some(id) = v["loadReport"].as_str() {
            return crate::pitch_history::load_verified(dir, id);
        }
    }
    if let Some(seed) = v["seed"].as_u64() {
        if v.get("engineVersion")
            .is_some_and(|version| !matches!(version.as_u64(), Some(1 | 2)))
        {
            return Err("Unsupported pitch engine version".into());
        }
        // Avoid reusing the first cursor on every process launch. Keep JSON
        // numbers within exact integer range for clients using doubles.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| e.to_string())?;
        let epoch = now.as_micros() as u64;
        let id = guard.as_ref().map_or(epoch, |s| epoch.max(s.id + 1));
        let turn = match v.get("guarded") {
            None | Some(Value::Bool(false)) => None,
            Some(Value::Bool(true)) => Some(0),
            _ => return Err("Invalid guarded flag".into()),
        };
        let match_id = match v.get("resumeMatchId") {
            None => format!("{}-{id}", now.as_nanos()),
            Some(Value::String(key)) if turn.is_some() => {
                crate::pitch_history::validate_resume_id(key)?;
                key.clone()
            }
            _ => return Err("Invalid resume match ID".into()),
        };
        let demo = match v.get("shortDemo").and_then(Value::as_str) {
            None => None,
            Some("hold") => Some(false),
            Some("run") => Some(true),
            Some(_) => return Err("Unknown short demo".into()),
        };
        if demo.is_some() && v["training"] == true {
            return Err("Short demo has its own clock".into());
        }
        let moment_config = turn.is_some() && demo.is_none() && v["training"] == false
            && v["engineVersion"] == 2 && v["shortClock"] == true
            && v["mobileRules"] == true && v["portableMath"] == true
            && v["defaultRoster"] == true && v["scenario"] == "career"
            && v["role"] == "forward" && v.get("snapshotPath").is_none();
        let fixture_tick = match v.get("momentFixture") {
            None => None,
            Some(Value::Bool(true)) if moment_config => {
                Some(match seed {
                    1 => 755,
                    2 => 377,
                    _ => return Err("Unsupported moment fixture seed".into()),
                })
            }
            _ => return Err("Invalid moment fixture configuration".into()),
        };
        let live = match v.get("liveTap") {
            None | Some(Value::Bool(false)) => false,
            Some(Value::Bool(true))
                if moment_config && fixture_tick.is_none() && v["kickoffBackPass"] == true => true,
            _ => return Err("Invalid live tap configuration".into()),
        };
        let mut game = Match::new(seed as u32, true, demo);
        if v["portableMath"] == true {
            game.enable_portable_math();
        }
        if v["mobileRules"]==true {game.enable_mobile_rules();}
        if v["kickoffBackPass"] == true && v["training"] != true && demo.is_none() {
            game.enable_kickoff_pass(fixture_tick.unwrap_or(0));
        }
        if v["shortClock"]==true && v["training"]!=true && demo.is_none() {game.enable_short_clock();}
        if v["engineVersion"] == 2 {
            game.enable_version_two();
        }
        let controlled = match v.get("role").and_then(Value::as_str).unwrap_or("forward") {
            "forward" => 9,
            "midfielder" => 6,
            "defender" => 2,
            _ => return Err("Unknown pitch role".into()),
        };
        game.set_controlled_outfielder(controlled)?;
        if v["training"] == true {
            game.enable_training();
        }
        let wide_mode = v["wideMode"].as_str();
        let controlled = match wide_mode {
            Some("central") if v["training"] == true && v["engineVersion"] == 2 => {
                game.enable_central_training()
            }
            None => controlled,
            Some(mode @ ("defend" | "attackPress" | "attackCover")) if v["training"] == true => {
                game.enable_wide_training(mode == "defend", mode == "attackCover")
            }
            _ => return Err("Unknown wide training mode".into()),
        };
        let roster_slot = if wide_mode.is_some_and(|m| m != "central") {
            8
        } else {
            controlled
        };
        let roster = match v
            .get("scenario")
            .and_then(Value::as_str)
            .unwrap_or("career")
        {
            "career" if turn.is_some() && v["defaultRoster"] == true => {
                if v.get("snapshotPath").is_some() {
                    return Err("Conflicting pitch roster sources".into());
                }
                pitch_lineup(seed as u32, roster_slot, None)
            }
            "career" if v.get("snapshotPath").is_some() => {
                let path = v["snapshotPath"].as_str().ok_or("Invalid pitch snapshot path")?;
                let data = goat_save::save::load_from_file_mobile(path)
                    .map_err(|_| "Cannot load pitch snapshot")?;
                let saved = goat_save::save::to_world_state(&data, &get_world(data.world_seed));
                pitch_lineup(seed as u32, roster_slot, Some(&saved))
            }
            "career" => {
                let active = GAME.lock().map_err(|_| "Career locked")?;
                let saved = if active.is_none() {
                    v["savePath"]
                        .as_str()
                        .and_then(|path| goat_save::save::load_from_file_mobile(path).ok())
                        .map(|data| {
                            goat_save::save::to_world_state(&data, &get_world(data.world_seed))
                        })
                } else {
                    None
                };
                pitch_lineup(seed as u32, roster_slot, active.as_ref().or(saved.as_ref()))
            }
            mode @ ("strongWeak" | "strongStrong") => {
                let mut roster = pitch_lineup(seed as u32, roster_slot, None);
                crate::pitch_fixture::set_strength(
                    &mut roster,
                    [85, if mode == "strongWeak" { 35 } else { 85 }],
                );
                roster
            }
            _ => return Err("Unknown pitch scenario".into()),
        };
        for (slot, player) in roster.iter().enumerate() {
            game.set_player(slot, player);
        }
        let names: Vec<_> = roster.iter().map(|p| &p.name).collect();
        let ratings: Vec<_> = roster
            .iter()
            .map(|player| {
                [
                    AttrId::SprintSpeed,
                    AttrId::ShortPassing,
                    AttrId::Finishing,
                    AttrId::Reactions,
                ]
                .map(|attr| player.current[attr as usize].to_int())
            })
            .collect();
        let mut history_ratings = ratings.clone();
        let mut history_names: Vec<_> = roster.iter().map(|p| p.name.clone()).collect();
        if v["engineVersion"] == 2 && v["training"] != true {
            let mut reserves = pitch_lineup((seed as u32).wrapping_add(1), roster_slot, None);
            match v["scenario"].as_str() {
                Some("strongWeak") => crate::pitch_fixture::set_strength(&mut reserves, [85, 35]),
                Some("strongStrong") => crate::pitch_fixture::set_strength(&mut reserves, [85, 85]),
                _ => (),
            }
            for team in 0..2 {
                for role in [0, 2, 4, 6, 7, 9, 10] {
                    let player = &reserves[11 * team + role];
                    game.register_reserve(team, player)?;
                    history_names.push(player.name.clone());
                    history_ratings.push(
                        [
                            AttrId::SprintSpeed,
                            AttrId::ShortPassing,
                            AttrId::Finishing,
                            AttrId::Reactions,
                        ]
                        .map(|attr| player.current[attr as usize].to_int()),
                    );
                }
            }
        }
        if live {
            game.enable_live_tap();
        }
        let initial = (v["engineVersion"] == 2 && v["training"] != true).then(|| game.clone());
        let batch = if live { game.advance_live_tap(None)? } else { game.advance(None)? };
        *guard = Some(Session {
            id,
            turn,
            fixture_tick,
            pending_moment: None,
            committed_moment: None,
            game,
            tick: batch.frames.len() - 1,
            previous: None,
            ratings: history_ratings,
            names: history_names,
            initial,
            commands: Vec::new(),
            revision: 0,
            saved_dir: None,
            match_id,
        });
        return serde_json::to_string(&(id, batch, names, ratings, controlled))
            .map_err(|e| e.to_string());
    }
    let s = guard.as_mut().ok_or("No session")?;
    if v["id"] == s.id && v["sync"] == true {
        let mut state = s
            .game
            .cursor_state(s.tick)
            .ok_or("Unsupported legacy sync")?;
        let ids = state["identities"].as_array().ok_or("Missing lineup")?;
        let names: Vec<_> = ids
            .iter()
            .map(|id| &s.names[id.as_u64().unwrap() as usize])
            .collect();
        let ratings: Vec<_> = ids
            .iter()
            .map(|id| s.ratings[id.as_u64().unwrap() as usize])
            .collect();
        state["names"] = json!(names);
        state["ratings"] = json!(ratings);
        if let Some(turn) = s.turn {
            state["turn"] = json!(turn);
            state["matchId"] = json!(s.match_id);
        }
        return Ok(state.to_string());
    }
    if v["id"] == s.id && v["resolveMoment"].is_object() {
        if let Some(committed) = &s.committed_moment {
            if v["ticket"] == committed.ticket {
                if v["resolveMoment"] == committed.result {
                    return Ok(committed.ack.to_string());
                }
                return Err("Moment ticket already resolved with different result".into());
            }
        }
    }
    if v["id"] != s.id || v["tick"] != s.tick
        || s.turn.is_some_and(|turn| v["turn"].as_u64() != Some(turn))
    {
        return Err("Stale session".into());
    }
    if s.game.is_live_tap() {
        // Live matches own their cursor. A legacy pick, undo or substitution
        // here would change the simulation without appearing in the tap log.
        if ["pick", "substitute", "undo", "beginMoment", "resolveMoment"]
            .iter().any(|key| v.get(key).is_some())
        {
            return Err("Unsupported live operation".into());
        }
        if let Some(restore) = v.get("restoreLive") {
            if s.tick != 0 || s.turn != Some(0) || v.get("tap").is_some()
                || v["continue"] == true || v["saveReport"] == true
            {
                return Err("Restore requires a fresh live session".into());
            }
            let tick = restore["tick"].as_u64().and_then(|t| usize::try_from(t).ok())
                .ok_or("Invalid restore tick")?;
            let commands = restore["commands"].as_array().ok_or("Missing live commands")?;
            // Replay in isolation so a corrupt journal leaves kickoff usable.
            let mut game = s.initial.clone().ok_or("Missing live kickoff")?;
            let (batch, turn) = crate::pitch_history::replay_live(&mut game, commands, Some(tick))?;
            let mut reply = serde_json::to_value(batch).map_err(|e| e.to_string())?;
            reply["turn"] = json!(turn);
            s.game = game;
            s.commands = commands.clone();
            s.tick = tick;
            s.turn = Some(turn);
            return Ok(reply.to_string());
        }
        if v["continue"] == true && v["saveReport"] != true {
            let turn = s.turn.ok_or("Live taps require a guarded session")? + 1;
            let tap = v.get("tap");
            let batch = s.game.advance_live_tap(tap)?;
            let tick = batch.end_tick.ok_or("Missing live cursor")?;
            let accepted = tap.filter(|_| batch.tap_accepted == Some(true));
            let mut reply = serde_json::to_value(batch).map_err(|e| e.to_string())?;
            if let Some(tap) = accepted {
                let command = crate::pitch_history::live_command(s.tick, s.commands.len() + 1, tap);
                reply["acceptedTap"] = command.clone();
                s.commands.push(command);
            }
            s.tick = tick;
            s.turn = Some(turn);
            reply["turn"] = json!(turn);
            return Ok(reply.to_string());
        }
        if v["saveReport"] != true || v.get("tap").is_some() || v["continue"] == true {
            return Err("Unsupported live operation".into());
        }
    } else if v.get("tap").is_some() || v.get("restoreLive").is_some() {
        return Err("Live taps are disabled".into());
    }
    if v["beginMoment"] == true {
        if let Some(pending) = &s.pending_moment {
            return Ok(pending.payload.to_string());
        }
        if s.fixture_tick != Some(s.tick) || s.committed_moment.is_some() {
            return Ok(Value::Null.to_string());
        }
        let digest = s.game.state_digest().map_err(|e| e.to_string())?;
        let ticket = format!("{}:{}:{}:{}:{}:1", s.match_id, s.revision, s.tick,
            s.turn.ok_or("Moment requires a guarded session")?, digest);
        let mut payload = s.game.begin_moment()?;
        payload["ticket"] = json!(ticket);
        payload["rulesVersion"] = json!(1);
        s.pending_moment = Some(PendingMoment { ticket, payload: payload.clone() });
        return Ok(payload.to_string());
    }
    if let Some(result) = v.get("resolveMoment") {
        let pending = s.pending_moment.as_ref().ok_or("No pending moment")?;
        if v["ticket"] != pending.ticket {
            return Err("Moment ticket mismatch".into());
        }
        let mut game = s.game.clone();
        let mut ack = game.resolve_moment(result)?;
        let end_tick = ack["endTick"].as_u64().ok_or("Moment ACK missing end tick")? as usize;
        let digest = game.state_digest().map_err(|e| e.to_string())?;
        let next_turn = s.turn.ok_or("Moment requires a guarded session")? + 1;
        ack["turn"] = json!(next_turn);
        ack["digest"] = json!(digest);
        ack["ticket"] = json!(pending.ticket);
        let previous = (s.game.clone(), s.tick, s.commands.len());
        s.commands.push(json!({"tick":s.tick,"moment":result,"digest":digest}));
        s.previous = Some(previous);
        s.game = game;
        s.tick = end_tick;
        s.turn = Some(next_turn);
        s.committed_moment = Some(CommittedMoment {
            ticket: s.pending_moment.take().unwrap().ticket,
            result: result.clone(),
            ack: ack.clone(),
        });
        return Ok(ack.to_string());
    }
    if s.pending_moment.is_some() {
        return Err("Moment is pending".into());
    }
    if let Some(team) = v["bench"].as_u64() {
        let reserves: Vec<_> = s
            .game
            .reserves_for(team as usize)
            .into_iter()
            .map(|id| json!({"id":id,"name":s.names[id]}))
            .collect();
        return Ok(json!(reserves).to_string());
    }
    if let Some(slot) = v["substitute"].as_u64() {
        let reserve = v["reserve"].as_u64().ok_or("Missing reserve")? as usize;
        let before = (s.game.clone(), s.tick, s.commands.len());
        s.game.substitute(slot as usize, reserve)?;
        s.commands
            .push(json!({"tick":s.tick,"substitute":slot,"reserve":reserve}));
        s.previous = Some(before);
        s.turn = s.turn.map(|n| n + 1);
        return Ok(
            json!({"id":reserve,"name":s.names[reserve],"ratings":s.ratings[reserve]}).to_string(),
        );
    }
    if v["saveReport"] == true {
        if !s.game.is_report_ready() {
            return Err("Match has no full-time report".into());
        }
        let mut report = json!({"version":2,"id":s.match_id,"revision":s.revision,"names":s.names,"firstHalfTicks":s.game.first_half_ticks(),"clockScale":s.game.clock_scale(),"deadSpans":s.game.dead_spans(),"initial":s.initial,"digest":s.game.state_digest().map_err(|e|e.to_string())?,"commands":s.commands,"teams":s.game.totals(),"actions":s.game.records(),"details":s.game.report_details()});
        if s.game.is_live_tap() {
            report["version"] = json!(4);
        } else if s.committed_moment.is_some() {
            report["version"] = json!(3);
            report["momentSpans"] = json!(s.game.moment_spans());
        }
        let dir = v["historyDir"]
            .as_str()
            .ok_or("Missing history directory")?;
        let existing = crate::pitch_history::save(dir, &s.match_id, &report)?;
        s.saved_dir = Some(dir.to_owned());
        return Ok(existing.unwrap_or_else(|| report.to_string()));
    }
    if let Some(x) = v["x"].as_f64() {
        return Ok(json!(s.game.point_options(x, v["y"].as_f64().ok_or("Invalid y")?)).to_string());
    }
    if v["undo"] == true {
        if s.previous.is_some() {
            if let Some(dir) = &s.saved_dir {
                crate::pitch_history::retract(dir, &s.match_id)?;
                s.saved_dir = None;
            }
        }
        let (game, tick, cursor) = s.previous.take().ok_or("No previous decision")?;
        s.commands.truncate(cursor);
        if !s.commands.iter().any(|cmd| cmd.get("moment").is_some()) {
            s.committed_moment = None;
        }
        s.revision += 1;
        s.game = game;
        s.tick = tick;
        s.turn = s.turn.map(|n| n + 1);
        return Ok(json!(tick).to_string());
    }
    if v["continue"] == true {
        if !s.game.can_continue() {
            return Err("No training continuation pending".into());
        }
        let batch = s.game.advance(None)?;
        s.tick += batch.frames.len();
        s.turn = s.turn.map(|n| n + 1);
        return serde_json::to_string(&batch).map_err(|e| e.to_string());
    }
    let previous = (s.game.clone(), s.tick, s.commands.len());
    let batch = s
        .game
        .advance(Some(v.get("pick").ok_or("Missing action")?))?;
    if s.initial.is_some() {
        s.commands.push(json!({"tick":s.tick,"pick":v["pick"]}));
    }
    s.previous = Some(previous);
    s.tick += batch.frames.len();
    s.turn = s.turn.map(|n| n + 1);
    serde_json::to_string(&batch).map_err(|e| e.to_string())
}
