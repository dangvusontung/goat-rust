#![forbid(unsafe_code)]

//! `goat-world` — mini-world data, fixture generation, and league table.
//!
//! This crate depends on `goat-core` but is NOT depended on by it.
//! The TUI links goat-world and goat-core together; goat-core stays headless.
//!
//! Two world representations coexist post-merge:
//! - `world` (origin/main): `WorldGenesis` — 20 real nations × 3 tiers × 20 clubs,
//!   generated per `world_seed`, with per-club tactical identity, budgets and
//!   academy boosts. Drives the Round5 economy/scouting/transfer/competition
//!   modules, the save format, and the bridge/web front-ends.
//! - `layout` + `worldgen` + `nations` (local PA2/world-scale-up line): the
//!   50-nation / 2,544-club structural world the local career tooling
//!   (career-sim, career-batch, orbit overlay, staff) was built on.

pub mod academy;
pub mod batch_tick;
pub mod calendar;
pub mod continental;
pub mod deep;
pub mod domestic_cup;
pub mod economy;
pub mod exposure;
pub mod fixtures;
pub mod history;
pub mod layout;
pub mod manager;
pub mod names;
pub mod national_tournament;
pub mod nations;
pub mod npc_life;
pub mod npc_match;
pub mod orbit;

/// One-based line numbers are persisted in career saves. Append new entries only.
/// The first 20 retain the legacy league-country IDs. Zero means use the club country.
pub fn nationalities() -> impl Iterator<Item = &'static str> {
    include_str!("nationalities.txt").lines()
}
pub mod population;
pub mod promotion;
pub mod ranking;
pub mod rival;
pub mod scout;
pub mod scouting;
pub mod season;
pub mod staff;
pub mod transfers;
pub mod weekly_national;
pub mod workload;
pub mod world;
pub mod worldgen;

pub use academy::{apply_academy_investment, decay_academy_boost, run_academy_investment_pass};
pub use calendar::{
    format_match_date, format_week_header, is_break_week, match_date, rest_weeks_after_round,
    round_to_week, week_day_offset, week_ends_after_round, week_to_rounds, BASE_CAREER_YEAR,
    PRE_SEASON_WEEKS, SEASON_CALENDAR_WEEKS, WEEK_MATCH_COUNTS,
};
pub use continental::{
    continental_slots_for_nation, nation_ranks, qualify_clubs, simulate_continental,
    ContinentalSeasonResult, ContinentalSlots, ContinentalTier, GroupStanding, KnockoutRoundResult,
    KnockoutTie,
};
pub use domestic_cup::{simulate_domestic_cup, CupRoundResult, CupSeasonResult, CupTie};
pub use economy::{market_valuation, open_transfer_window, total_income};
pub use fixtures::{
    fixture_for_round, fixtures_for_club, generate_fixtures, round_fixtures, Fixture,
    ROUNDS_PER_SEASON,
};
// Local-line structural world (50 nations / 2,544 clubs) — only the names that
// do NOT collide with `world`'s genesis exports are re-exported at the root;
// the colliding constants (`NUM_CLUBS`, `CLUBS_PER_DIV`, …) stay path-qualified
// under `layout::`.
pub use layout::{
    club_div_pos, club_division, div_clubs, div_index, facilities_mult, nation_name, NATION_BRAZIL,
    NATION_ENGLAND,
};
pub use manager::{
    apply_manager_identity_shift, hire_replacement, should_fire, Manager, ManagerId, ManagerPool,
    MANAGER_FORM_WINDOW, MANAGER_POOL_SIZE,
};
pub use national_tournament::{
    is_continental_championship_season, is_world_cup_season, national_team_strength,
    simulate_national_tournament, NationStanding, NationalKnockoutRoundResult, NationalKnockoutTie,
    NationalTournamentResult, QualifyingCycleResult, QualifyingGroupResult,
};
pub use promotion::{apply_season_end, PromoRelegationEvent, ReplayCache, TransitionType};
pub use scouting::{
    candidates_by_position, gem_hunt_target, gem_targets_by_position, weakest_position_target,
};
pub use season::{sim_team_match, sim_team_match_shared, Table, TableEntry};
pub use transfers::{
    run_transfer_pass, run_transfer_pass_with_log, TransferLane, TransferLogEntry,
};
pub use world::{
    Club, ClubId, DivLevel, GeneratedNation, League, LeagueId, NationId, WorldGenesis,
    ACADEMY_BOOST_MAX, CLUBS_PER_DIV, NUM_CLUBS, NUM_DIVISIONS, NUM_NATIONS, PROMO_RELEGATION_N,
    TIERS_PER_NATION,
};

pub mod session;

/// Optional local resume cache codec; canonical seed/journals remain authoritative.
pub mod checkpoint;

/// Dated multi-competition scheduling and persistent progress.
pub mod competitions;

/// Dated transfer windows and registration policy.
pub mod market;

/// Diagnostic-only world profile; never compiled into the default gameplay build.
#[cfg(feature = "capacity-bench")]
pub mod capacity;
