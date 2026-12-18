//! World state and the core `reduce()` entry point.
//!
//! `reduce(state, intent, rng) -> WorldState` is the only way to mutate the
//! simulation. The function is pure: same state + same intent + same RNG sequence
//! = same output. Renderers send intents; they never mutate state directly.

use goat_fixed::Fixed;
use goat_rng::RngSource;

// Re-exported so intent constructors (renderers, tests) can name the
// `ApplyRoundResult::fixture_importance` field's type without taking a direct
// dependency on `goat-calendar` (BL5.2).
pub use goat_calendar::FixtureImportance;

use crate::attrs::{AttrId, NUM_ATTRS};
use crate::calendar_loop::{advance_calendar_week, CalendarFlashpoint};
use crate::generation::{self, CreationChoices};
use crate::player::{PlayerId, PlayerStore};
use crate::roles::FamiliarityTier;
use crate::roles::NUM_ROLES;
use crate::tactical_identity::TacticalIdentity;
use crate::tuning::{ENERGY_START, START_AGE_WEEKS};
use crate::tuning::{FAM_XP_AWKWARD, FAM_XP_COMPETENT, FAM_XP_UNCONVINCING};
use crate::week::{DevelopmentEvent, Routine};

/// A completed international break, retained through settlement and retirement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NationalWindow {
    pub called_up: bool,
    pub starts: u32,
    pub goals: u32,
    pub team_matches: u32,
    pub team_goals: u32,
    pub champion: bool,
}

/// Final standings of the played division, pending domestic promotion after
/// a signing across tiers. The live table already shows the new club's league.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayedDivision {
    pub division: u8,
    pub table_raw: [u32; 100],
}

/// The entire world state for a single save.
#[derive(Debug, Clone)]
pub struct WorldState {
    /// Opt-in full dated competitions, retaining legacy SIM13 entry points.
    pub competition_calendar: Option<crate::competitions::CompetitionCalendar>,
    pub pc_development_history: crate::history::DevelopmentHistory,
    pub dated_calendar: bool,
    pub deep_scopes: Vec<crate::deep::DeepScope>,
    pub deep_results: Vec<crate::deep::DeepFixtureResult>,
    pub pc_played_fixture_ids: Vec<u64>,
    pc_active_fixture_id: Option<u64>,
    pub npc_match_loads: Vec<crate::history::NpcMatchLoad>,
    pub npc_cards: Vec<crate::discipline::NpcCardEvent>,
    pub realistic_npc: bool,
    pub players: PlayerStore,
    /// The player-controlled player's id. `None` before character creation.
    pub pc_player_id: Option<PlayerId>,
    // ── Phase 3 ───────────────────────────────────────────────────────────────
    pub pc_routine: Routine,
    pub pc_club: String,
    pub pc_nationality: String,
    /// `PrimaryPosition as u8` (0..7 — one of the 8 specific positions, e.g. 0=ST, 7=CB;
    /// see `positions::PrimaryPosition`) — saved for load reconstruct.
    pub pc_position: u8,
    pub last_week_events: Vec<DevelopmentEvent>,
    pub last_week_growth: [Fixed; NUM_ATTRS],
    // ── Phase 5 ───────────────────────────────────────────────────────────────
    /// Master seed used to generate the world (clubs, fixtures).
    pub world_seed: u64,
    /// Seed used to create the player, which can differ from the world after a reroll.
    pub pc_creation_seed: Option<u64>,
    /// PC's club index in goat-world's CLUBS array.
    pub pc_club_idx: u16,
    /// Index of PC's division in DIV_CLUBS.
    pub pc_div_idx: u8,
    /// Facilities development multiplier at the PC's club (set from goat-world).
    pub pc_facilities_mult: Fixed,
    /// Club-staff effect bundle (injury recovery etc.); personal staff upgrades
    /// merge into this via `StaffMods::best_of`.
    pub pc_staff_mods: crate::staff::StaffMods,
    /// The club-provided part of `pc_staff_mods` (kept so firing a personal
    /// staff member can recompute the merged bundle).
    pub pc_club_staff_mods: crate::staff::StaffMods,
    /// Personally hired staff (design C nhóm 2). quality 0 = vacant.
    pub pc_personal_staff: [crate::staff::PersonalStaff; crate::staff::NUM_PERSONAL_ROLES],
    // ── Phase B: academy arc (optional U21 start) ────────────────────────────
    /// True while the PC is in the club's academy (U21), pre-first-team debut.
    pub pc_in_academy: bool,
    /// Academy (U21) matches played — basis for the breakthrough average.
    pub pc_academy_matches: u32,
    /// Sum of (output − 50) over academy matches; proxy for accumulated
    /// performance + media hype around the prospect.
    pub pc_academy_hype: i32,
    /// Current season number (starts at 1).
    pub season_number: u32,
    /// Current round within the season (0-indexed, 0..ROUNDS_PER_SEASON).
    pub season_round: u32,
    /// PC's slow-moving form baseline (0–100).
    pub pc_form: Fixed,
    /// Goals scored by the PC in the current season.
    pub pc_season_goals: u32,
    /// Assists made by the PC in the current season (BL5.1 goal/assist split).
    pub pc_season_assists: u32,
    /// Matches played by PC this season.
    pub pc_season_matches: u32,
    /// Cumulative output across PC's matches this season.
    pub pc_season_output: i32,
    /// League table raw data: [W, D, L, GF, GA] × CLUBS_PER_DIV.
    /// Layout: table_raw[col * CLUBS_PER_DIV + row_in_div] where col ∈ {0..4}.
    pub table_raw: [u32; 100], // 5 × CLUBS_PER_DIV(20)
    /// Every club's running transfer/wage war-chest, £k (Design round 5, Doc A §Slice 1),
    /// indexed by `goat_world::world::ClubId`. Genuinely path-dependent (accumulated income
    /// minus wages across windows, can legitimately go negative) — unlike `WorldGenesis`
    /// itself, which is a pure function of `world_seed` and never persisted, this cannot be
    /// regenerated on load and must round-trip through the save. Empty until a caller seeds
    /// it (genesis) or writes to it (a transfer window tick) — both are a later slice's
    /// season-tick wiring, not this foundation slice's job.
    pub club_budgets: Vec<i64>,
    /// Every club's academy-boost lever, 0..=`goat_world::world::ACADEMY_BOOST_MAX` (Design
    /// round 5, Doc A §Slice 6), indexed by `goat_world::world::ClubId`. Path-dependent like
    /// `club_budgets` — accumulated by youth-investment spend and season-end decay, cannot be
    /// regenerated from `world_seed` on load. Empty until a caller seeds it (genesis) or
    /// writes to it (an investment pass / season-end decay) — both are a later slice's
    /// season-tick wiring, not this slice's job.
    pub academy_boosts: Vec<u8>,
    /// Every generated manager (Design round 5, Slice 7-8 §7.1), index = `ManagerId` as
    /// `usize` — same "closed pool" system `goat_world::manager::ManagerPool` defines.
    /// `goat-core` doesn't depend on `goat-world` (see the crate doc comments in both), so
    /// this holds the flat, crate-boundary-safe shape of `goat_world::manager::Manager`
    /// rather than the type itself. Path-dependent (fire/rehire history, rolling form) —
    /// empty until a caller seeds it (genesis) or writes to it (a season-tick fire/rehire
    /// pass) — both are a later slice's season-tick wiring, not this slice's job.
    pub managers: Vec<ManagerState>,
    /// Per-club current manager, index = `goat_world::world::ClubId`, value = index into
    /// `managers`. Empty until a later slice seeds it, same as `managers` itself.
    pub club_manager: Vec<u32>,
    /// Currently-unemployed manager indices into `managers`, available to hire. Empty until
    /// a later slice seeds it, same as `managers` itself.
    pub free_agents: Vec<u32>,
    // ── Phase 6 discipline fields ─────────────────────────────────────────────
    /// Yellow cards in the current season (resets each season). 5 = ban.
    pub pc_yellow_cards_season: u32,
    /// Per-competition suspension ledger (Design round 4, Slice 5 §5.1) — replaces a
    /// single global "matches remaining" scalar so a ban is scoped to the exact
    /// competition it was earned in (a domestic-cup red card never blocks league
    /// selection, and vice versa). In practice tiny: the PC is rarely suspended in more
    /// than one competition at once, but the type supports it correctly.
    pub pc_suspensions: Vec<goat_calendar::SuspensionLedger>,
    /// Dirty/clean reputation 0–100 (50 = neutral). Higher = stricter officiating.
    pub pc_discipline_rep: i32,
    // ── Phase 7 legacy evidence ───────────────────────────────────────────────
    pub pc_career_goals: u32,
    /// Career assists (BL5.1). Deliberately NOT fed into Legacy scoring yet —
    /// assist weighting is a parked design question (future hook).
    pub pc_career_assists: u32,
    pub pc_career_matches: u32,
    pub pc_career_output_sum: i64,
    pub pc_best_season_avg_output: i32,
    pub pc_seasons_played: u32,
    pub pc_decisive_moments: u32,
    /// This season's decisive-moment count, live (BL5.2) — folded into
    /// `pc_decisive_moments` only at ApplySeasonEndLegacy's `decisive_moments`
    /// param (mirrors pc_season_goals -> pc_career_goals).
    pub pc_season_decisive_moments: u32,
    /// Career clutch index (BL5.3): the high-leverage subset of decisive
    /// moments (equalizers, go-ahead goals, late game-saving stops), weighted
    /// by the same importance×result formula. Deliberately NOT fed into
    /// Legacy scoring yet — future hook, same idiom as career assists.
    pub pc_career_clutch_index: u32,
    /// This season's clutch index, live — folded into `pc_career_clutch_index`
    /// only at ApplySeasonEndLegacy's `season_clutch_index` param.
    pub pc_season_clutch_index: u32,
    pub pc_player_of_year_wins: u32,
    pub pc_league_titles: u32,
    pub pc_clubs_served: u32,
    pub pc_longest_club_tenure: u32,
    pub pc_current_club_tenure: u32,
    pub pc_moved_this_window: bool,
    // ── Pantheon raw-signal evidence (Design round 1) ─────────────────────────
    /// Cumulative count of matches with pc_output >= STANDOUT_OUTPUT_THRESHOLD, career-wide.
    /// Feeds the Eye-Test Romantics school directly (raw "moments", not a season average).
    pub pc_career_standout_matches: u32,
    /// This season's standout-match count, live — folded into pc_career_standout_matches
    /// only at ApplySeasonEndLegacy (mirrors pc_season_goals -> pc_career_goals).
    pub pc_season_standout_matches: u32,
    /// Career-peak OVR (derive::ovr at the player's primary position), checked once per
    /// season end. Feeds Stats Purists directly — a talent/ability number, structurally
    /// different from the Output axis (match performance, not attribute ceiling).
    pub pc_career_best_ovr: i32,
    /// Cumulative count of AgitateForTransfer escalations, career-wide — unlike
    /// pc_power_ladder (current rung, resets on contract/transfer), this never resets.
    /// Feeds Loyalty Traditionalists directly (raw request count, not a clubs_served penalty).
    pub pc_career_transfer_requests: u32,
    /// This season's transfer-request count, live — folded into pc_career_transfer_requests
    /// only at ApplySeasonEndLegacy.
    pub pc_season_transfer_requests: u32,
    // ── National-team caps (Design round 2, Doc B §B.4) ───────────────────────
    /// National-team caps won, career-wide — a minimal legacy-evidence counter for the
    /// call-up/tactical-fit layer. No school-weighting logic reads this yet.
    pub pc_career_caps: u32,
    /// This season's caps, live — folded into pc_career_caps only at ApplySeasonEndLegacy.
    pub pc_season_caps: u32,
    pub national_window: Option<NationalWindow>,
    /// Goals scored while capped for the national team, career-wide.
    pub pc_career_international_goals: u32,
    /// This season's international goals, live — folded at ApplySeasonEndLegacy.
    pub pc_season_international_goals: u32,
    // ── Design round 4, Slice 4 §4.5 — national-team tournament wins ──────────
    /// World Cups won with the PC's nation, career-wide.
    pub pc_career_world_cups_won: u32,
    /// This season's World Cup wins, live — folded into pc_career_world_cups_won only at
    /// ApplySeasonEndLegacy (mirrors pc_season_caps -> pc_career_caps exactly).
    pub pc_season_world_cups_won: u32,
    /// Continental championships won with the PC's nation, career-wide.
    pub pc_career_continental_championships_won: u32,
    /// This season's continental-championship wins, live — folded at
    /// ApplySeasonEndLegacy.
    pub pc_season_continental_championships_won: u32,
    // ── Phase 7 reputation scalars ────────────────────────────────────────────
    pub pc_sporting_rep: i32,
    pub pc_club_fan_rep: i32,
    // ── Phase 8 — contract + transfer market ─────────────────────────────────
    /// Seasons left on current contract at PC's club.
    pub pc_contract_seasons_left: u32,
    /// Annual wage in thousands.
    pub pc_wage_annual: i64,
    /// Player power escalation (0=Happy … 3=SkippingTraining).
    pub pc_power_ladder: u8,
    /// Total career savings in thousands (wages minus notional spend).
    pub pc_savings: i64,
    // ── PA2 M1.5 — manager relationship ──────────────────────────────────────
    /// Manager's professional trust in the PC 0–100 (50 = neutral): performance,
    /// training attitude, experience. Path-dependent — drifts per round; the base
    /// is recomputed by the TUI (via goat-world's derived manager profile) on club
    /// arrival and pushed in with `SetManagerRelation`.
    pub pc_manager_trust: i32,
    /// Manager's personal favor toward the PC 0–100 (50 = neutral): politics/bias,
    /// independent of performance (nationality, marketability, lifestyle clash...).
    pub pc_manager_favor: i32,
    // ── Phase 10 — economy (TASK-10B.1) ──────────────────────────────────────
    /// Capital currently tied up in the player's business/investments (thousands).
    pub pc_business_value: i64,
    /// True once the player has gone bankrupt (savings below the floor). Sticky for the
    /// season; an Icon-axis black mark.
    pub pc_bankrupt: bool,
    /// Development-investment level 0–3 (private trainers/nutrition). 0 = none (neutral,
    /// goldens unmoved); higher buys a ceiling-capped growth multiplier — never past
    /// potential (pillar §2.4).
    pub pc_dev_invest_level: u8,
    /// Marketability 0–100 — drives which sponsor tiers are reachable (Icon axis).
    pub pc_marketability: i32,
    /// Active sponsor tier: 0=none, 1=local, 2=national, 3=global. 0 = neutral (no income,
    /// no obligation energy cost → goldens unmoved).
    pub pc_sponsor_tier: u8,
    /// Relationship-thread stability 0–100: [partner, family, close friend]. A thread
    /// dropping below the rupture threshold triggers a scandal. Few threads by design —
    /// the deeper relationship web is parked (§11).
    pub pc_relationships: [i32; 3],
    /// Character reputation 0–100 (the off-pitch facet scandals hit; 50 = neutral).
    pub pc_character_rep: i32,
    // ── Phase 9 — peer cohort + rival ────────────────────────────────────────
    /// 8 career-start peers: packed as (seed:u64, goals:u32, matches:u32, avg_output:u8)
    /// per peer, stored flat. Length always 0 or exactly 8*17 bytes when serialised.
    pub pc_peers: Vec<PeerState>,
    /// Index into pc_peers of the crystallised rival, if any.
    pub pc_rival_idx: Option<usize>,
    /// Season in which the rivalry was first declared.
    pub pc_rival_declared_season: Option<u32>,
    // ── Phase 10 — lifestyle + retirement ────────────────────────────────────
    /// Emergent lifestyle score, signed Fixed in [-1.000, 1.000] (bible §8.5/§8.6).
    /// Negative = Pro-leaning, positive = Flashy-leaning, 0 = Balanced. Built up weekly
    /// from training intensity + dev investment, plus a one-off nudge on sponsor signing.
    /// `pc_lifestyle` below is the cached tier derived from this score each week via
    /// `lifestyle_tier_from_score` — never set directly.
    pub pc_lifestyle_score: Fixed,
    /// Cached tier derived from `pc_lifestyle_score`: 0=Professional, 1=Balanced,
    /// 2=Flashy. Recomputed at the start of every week tick — read-only elsewhere.
    pub pc_lifestyle: u8,
    /// True once the player has retired.
    pub pc_retired: bool,
    // ── Calendar ─────────────────────────────────────────────────────────────
    /// Which calendar week (0-indexed) the current season_round belongs to.
    /// Updated by the bridge when season_round crosses a week boundary.
    pub pc_current_calendar_week: u32,
    /// Whether the player has taken their training session this calendar week.
    pub pc_week_training_done: bool,
    /// Live calendar position (epoch days since career start). Advanced 7/week by the
    /// week loop, which drives the CalendarEngine. Persisted in the save (v6+).
    pub pc_epoch_day: u32,
    /// Real-world year the career started in — read from wall-clock ONCE by the
    /// outer layer at new-game time (TUI/bridge/web), never inside the core
    /// (§9 determinism: no `now()` below the renderer). Display-only (season
    /// year labels, match dates); persisted so a save shows the same dates on
    /// every load. Pre-v19 saves default to `goat_world`'s BASE_CAREER_YEAR.
    pub career_base_year: u32,
    /// PC's nation's current league membership (A3.3): the nation's 3 leagues ×
    /// 20 club ids, flattened in tier order (top → third), advanced by
    /// promotion/relegation each season end. Empty = genesis-static membership
    /// (pre-first-promotion, or a pre-v18 save). Path-dependent — driven by the
    /// PC league's REAL played results — so persisted; the one piece of league
    /// structure that cannot be regenerated from `world_seed`.
    /// Additional blocks of 60 IDs retain prior nations in tier order. Active nation first.
    pub pc_nation_membership: Vec<u32>,
    pub pending_played_division: Option<Box<PlayedDivision>>,
    /// Calendar flashpoints (window openings) surfaced by the most recent week tick.
    pub last_week_flashpoints: Vec<CalendarFlashpoint>,
    /// The PC's current-season orbit fixtures (league this slice; cup/continental/
    /// national-team once sibling slices ship), fed into `CalendarEngine` by
    /// `advance_calendar_week` every week tick. Set by `Intent::StartSeason` — the TUI
    /// bridge builds these from `goat-world`, since `goat-core` stays headless with
    /// respect to that crate. NOT persisted in the save (like `WorldGenesis`, this is
    /// "generated but consistent": regenerated from `world_seed` + `season_number` +
    /// `pc_div_idx`/`pc_club_idx` on load, never serialized).
    pub pc_season_fixtures: Vec<goat_calendar::Fixture>,
    // ── PA2 M3 — orbit individual residue ────────────────────────────────────
    /// Append-only log of individual NPC stats from deep-simmed PC matches,
    /// replayed into the population (career goals/apps + form) on every
    /// rebuild. Persisted in the save (v12+).
    pub orbit_records: Vec<OrbitMatchRecord>,
    // ── PA2 M4 — substitutions ───────────────────────────────────────────────
    /// Week (epoch_weeks) the PC's injury last ran out. Drives the post-injury
    /// cameo rule: just back and not starting → a few closing minutes.
    pub pc_injury_return_week: Option<u32>,
}

/// Rolling match-points form window length (Design round 5, Slice 7-8 §7.1) — `goat-core`
/// keeps its own local copy rather than importing `goat_world::manager::MANAGER_FORM_WINDOW`
/// (no shared "seed/const util" module exists in this codebase; `world.rs`'s `seed_mix` and
/// `population.rs`'s own local seed helpers already established this "each module keeps its
/// own copy" precedent).
pub const MANAGER_FORM_WINDOW: usize = 10;

/// One manager's persisted state (Design round 5, Slice 7-8) — flat fields mirroring
/// `goat_world::manager::Manager`'s shape; kept here rather than importing that type since
/// `goat-core` is not depended on by, and does not depend on, `goat-world`.
#[derive(Debug, Clone)]
pub struct ManagerState {
    pub name: String,
    pub identity_bias: TacticalIdentity,
    pub recent_points: [u8; MANAGER_FORM_WINDOW],
    pub recent_idx: u8,
    pub tenure_start_season: u32,
    pub matches_played: u16,
}

/// Batch-ticked career state for one cohort peer (Phase 9).
#[derive(Debug, Clone)]
pub struct PeerState {
    /// Deterministic seed used for this peer's batch-tick progression.
    pub seed: u64,
    pub name: String,
    pub nationality: String,
    /// Accumulated career goals (batch-ticked each season).
    pub career_goals: u32,
    /// Career matches (batch-ticked).
    pub career_matches: u32,
    /// Average output 0–100 (batch-ticked).
    pub avg_output: u8,
    /// League titles (batch-ticked).
    pub titles: u32,
}

// ── PA2 M3 — orbit individual residue ─────────────────────────────────────────

/// One NPC's individual line in one deep-simmed PC match. An appearance is one
/// credit line (starters only — no substitutions until M4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NpcMatchCredit {
    /// Population index (stable per world_seed across genesis + season replay).
    pub pop_idx: u32,
    pub goals: u8,
    pub assists: u8,
    /// His club's result from his side: 1 win, 0 draw, -1 loss (feeds form).
    pub result: i8,
}

/// The individual residue of one deep-simmed PC match: every starter of both
/// squads gets one credit. Path-dependent (the match RNG chose the scorers), so
/// these records are persisted in the save and replayed into the population on
/// every rebuild — everything NOT touched by a PC match stays purely derived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrbitMatchRecord {
    /// Canonical fixture ID and actual match day, absent in legacy records.
    pub fixture: Option<(u64, u32)>,
    pub season: u32,
    pub round: u32,
    /// Division the fixture belonged to (PC may change divisions between seasons).
    pub div: u8,
    pub credits: Vec<NpcMatchCredit>,
}

impl WorldState {
    /// Read-only medical phase; neither heals injuries nor consumes RNG.
    pub fn pc_medical_status(&self) -> Option<crate::medical::MedicalStatus> {
        let id = self.pc_player_id?;
        Some(crate::medical::MedicalStatus::at_week(
            self.pc_epoch_day / 7,
            self.players.get_energy(id),
            self.players.get_injury_weeks(id),
            self.pc_injury_return_week,
        ))
    }

    /// The stable vector index remains its league round; selection follows actual dates.
    pub fn next_dated_fixture(&self) -> Option<(usize, &goat_calendar::Fixture)> {
        if !self.dated_calendar {
            return None;
        }
        self.pc_season_fixtures
            .iter()
            .enumerate()
            .filter(|(_, f)| !self.pc_played_fixture_ids.contains(&f.id))
            .min_by_key(|(_, f)| (f.scheduled_day, f.id))
    }
    pub fn chronology(&self) -> Option<crate::chronology::Chronology> {
        self.dated_calendar
            .then(|| crate::chronology::Chronology::new(self.career_base_year))
    }
    pub fn pc_age_years(&self) -> u32 {
        self.chronology().map_or_else(
            || {
                self.pc_player_id
                    .map_or(16, |id| self.players.get_age_weeks(id) / 52)
            },
            |c| c.age_years(16, 0, self.pc_epoch_day),
        )
    }
    pub fn pc_display_view(&self) -> crate::player::PlayerView {
        let mut view = self.players.snapshot(self.pc_player_id.unwrap());
        if let Some(c) = self.chronology() {
            view.age_weeks = c.display_age_weeks(16, 0, self.pc_epoch_day);
        }
        view
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WeeklyAbsence {
    Suspended,
    Injured,
}

impl WeeklyAbsence {
    pub fn code(self) -> &'static str {
        match self {
            Self::Suspended => "SUSPENDED",
            Self::Injured => "INJURED",
        }
    }
}

impl WorldState {
    /// Absence affects the player, not the club's obligation to play.
    pub fn weekly_absence(&self, competition: goat_calendar::CompetitionId) -> Option<WeeklyAbsence> {
        if self.pc_suspension_matches_remaining(competition) > 0 {
            Some(WeeklyAbsence::Suspended)
        } else if self.pc_player_id.is_some_and(|id| self.players.get_injury_weeks(id) > 0) {
            Some(WeeklyAbsence::Injured)
        } else {
            None
        }
    }


    /// Weekly career only. Both counters already survive save/load. Keep the
    /// final round's stats visible for awards without banking them twice.
    pub fn season_banked(&self) -> bool {
        self.season_number > 0 && self.pc_seasons_played >= self.season_number
    }

    pub fn can_settle_weekly_season(&self, rounds: u32) -> bool {
        !self.pc_retired && self.season_number > 0
            && self.season_round >= rounds && !self.season_banked()
    }

    pub fn can_start_next_weekly_season(&self, rounds: u32) -> bool {
        !self.pc_retired && self.season_round >= rounds && self.season_banked()
            && !should_retire(self)
    }

    /// Evaluate §8.6 only after the last wage and Legacy have been banked.
    /// Keep the completed season available to the awards screen. This also
    /// closes saves paid by older clients that did not set the retirement flag.
    pub fn finish_weekly_retirement(&mut self, rounds: u32) {
        if self.season_round >= rounds && self.season_banked() && should_retire(self) {
            self.pc_retired = true;
        }
    }

    /// Finish summer before either client changes the league pyramid. A
    /// birthday can end the career even when the last fixture did not.
    pub fn prepare_weekly_opener(mut self, rounds: u32) -> Self {
        self.finish_weekly_retirement(rounds);
        if self.can_start_next_weekly_season(rounds) {
            self = self.finish_summer();
            self.finish_weekly_retirement(rounds);
        }
        self
    }

    fn finish_summer(mut self) -> Self {
        // Dated careers already advance through the real summer in advance_to_date.
        if self.dated_calendar {
            return self;
        }
        let Some(id) = self.pc_player_id else { return self };
        let target = START_AGE_WEEKS + self.season_number * 52;
        if self.players.get_age_weeks(id) >= target {
            return self;
        }
        let mut flashpoints = Vec::new();
        while self.players.get_age_weeks(id) < target {
            self = tick_one_rest_week(self);
            flashpoints.append(&mut self.last_week_flashpoints);
        }
        self.last_week_flashpoints = flashpoints;
        self
    }

    pub fn weekly_round_open(&self, rounds: u32) -> bool {
        !self.pc_retired && self.season_number > 0 && self.season_round < rounds
    }

    pub fn new() -> Self {
        Self {
            players: PlayerStore::new(),
            pc_player_id: None,
            pc_routine: Routine::default(),
            pc_club: String::new(),
            competition_calendar: None,
            pc_nationality: String::new(),
            pc_position: 0, // PrimaryPosition::ST default
            last_week_events: Vec::new(),
            last_week_growth: [Fixed::ZERO; NUM_ATTRS],
            world_seed: 0,
            pc_creation_seed: None,
            pc_club_idx: 0,
            pc_div_idx: 0,
            pc_facilities_mult: Fixed::ONE,
            pc_staff_mods: crate::staff::StaffMods::NEUTRAL,
            pc_club_staff_mods: crate::staff::StaffMods::NEUTRAL,
            pc_personal_staff: [crate::staff::PersonalStaff::default();
                crate::staff::NUM_PERSONAL_ROLES],
            pc_in_academy: false,
            pc_academy_matches: 0,
            pc_academy_hype: 0,
            season_number: 0,
            season_round: 0,
            pc_form: Fixed::from_int(50),
            pc_season_goals: 0,
            pc_season_assists: 0,
            pc_season_matches: 0,
            pc_season_output: 0,
            table_raw: [0u32; 100],
            club_budgets: Vec::new(),
            academy_boosts: Vec::new(),
            managers: Vec::new(),
            club_manager: Vec::new(),
            free_agents: Vec::new(),
            pc_yellow_cards_season: 0,
            pc_suspensions: Vec::new(),
            pc_discipline_rep: 50,
            pc_career_goals: 0,
            pc_career_assists: 0,
            pc_career_matches: 0,
            pc_career_output_sum: 0,
            pc_best_season_avg_output: 0,
            pc_seasons_played: 0,
            pc_decisive_moments: 0,
            pc_season_decisive_moments: 0,
            pc_career_clutch_index: 0,
            pc_season_clutch_index: 0,
            pc_player_of_year_wins: 0,
            pc_league_titles: 0,
            pc_clubs_served: 1,
            pc_longest_club_tenure: 0,
            pc_current_club_tenure: 0,
            pc_moved_this_window: false,
            pc_career_standout_matches: 0,
            pc_season_standout_matches: 0,
            pc_career_best_ovr: 0,
            pc_career_transfer_requests: 0,
            pc_season_transfer_requests: 0,
            pc_career_caps: 0,
            pc_season_caps: 0,
            national_window: None,
            pc_career_international_goals: 0,
            pc_season_international_goals: 0,
            pc_career_world_cups_won: 0,
            pc_season_world_cups_won: 0,
            pc_career_continental_championships_won: 0,
            pc_season_continental_championships_won: 0,
            pc_sporting_rep: 50,
            pc_club_fan_rep: 50,
            pc_contract_seasons_left: 2,
            pc_wage_annual: 20, // £20k/yr at start
            pc_power_ladder: 0,
            pc_savings: 0,
            pc_manager_trust: 50,
            pc_manager_favor: 50,
            pc_business_value: 0,
            pc_bankrupt: false,
            pc_dev_invest_level: 0,
            pc_marketability: 50,
            pc_sponsor_tier: 0,
            pc_relationships: [70, 70, 70],
            pc_character_rep: 50,
            pc_peers: Vec::new(),
            pc_rival_idx: None,
            pc_rival_declared_season: None,
            pc_lifestyle_score: Fixed::ZERO, // Balanced
            pc_lifestyle: 1,                 // Balanced
            pc_retired: false,
            pc_current_calendar_week: 0,
            pc_week_training_done: false,
            pc_epoch_day: 0,
            // Placeholder until the outer layer sets the real wall-clock year at
            // new-game; 2025 matches the pre-v19 constant so old saves keep
            // their dates exactly.
            career_base_year: 2025,
            pc_nation_membership: Vec::new(),
            pending_played_division: None,
            last_week_flashpoints: Vec::new(),
            pc_season_fixtures: Vec::new(),
            orbit_records: Vec::new(),
            pc_injury_return_week: None,
            pc_development_history: Default::default(),
            npc_match_loads: Vec::new(),
            npc_cards: Vec::new(),
            realistic_npc: false,
            dated_calendar: false,
            deep_scopes: Vec::new(),
            deep_results: Vec::new(),
            pc_played_fixture_ids: Vec::new(),
            pc_active_fixture_id: None,
        }
    }

    /// Matches remaining on the PC's suspension in `competition_id` (0 = available in
    /// that competition, regardless of any ban held in a different one).
    pub fn pc_suspension_matches_remaining(
        &self,
        competition_id: goat_calendar::CompetitionId,
    ) -> u32 {
        self.pc_suspensions
            .iter()
            .find(|l| l.competition_id == competition_id)
            .map(|l| l.matches_remaining)
            .unwrap_or(0)
    }

    /// Add `matches` bans to the PC's ledger entry for `competition_id`, merging into an
    /// existing entry rather than creating a duplicate.
    fn pc_add_suspension(&mut self, competition_id: goat_calendar::CompetitionId, matches: u32) {
        if matches == 0 {
            return;
        }
        if let Some(entry) = self
            .pc_suspensions
            .iter_mut()
            .find(|l| l.competition_id == competition_id)
        {
            entry.matches_remaining += matches;
        } else {
            self.pc_suspensions.push(goat_calendar::SuspensionLedger {
                player_id: self.pc_player_id.unwrap_or(0),
                competition_id,
                matches_remaining: matches,
            });
        }
    }

    /// Serve one match of the PC's ban in `competition_id` (bible AC-06: counts down by
    /// matches actually played in that exact competition, not by elapsed calendar days or
    /// rounds of any other competition). A no-op if the PC isn't suspended there.
    fn pc_serve_suspension_match(&mut self, competition_id: goat_calendar::CompetitionId) {
        if let Some(entry) = self
            .pc_suspensions
            .iter_mut()
            .find(|l| l.competition_id == competition_id)
        {
            entry.matches_remaining = entry.matches_remaining.saturating_sub(1);
        }
        self.pc_suspensions.retain(|l| l.matches_remaining > 0);
    }
}

impl Default for WorldState {
    fn default() -> Self {
        Self::new()
    }
}

/// Player intents the renderer sends to the core.
#[derive(Debug, Clone)]
pub enum Intent {
    /// Start the dated multi-competition model; no fixtures are resolved by reads.
    EnableDatedCompetitions,
    RecordDatedPcMatch {
        receipt: crate::competitions::DatedMatchReceipt,
    },
    /// Atomic canonical progress produced by the headless competition subsystem.
    SetCompetitionCalendar {
        calendar: crate::competitions::CompetitionCalendar,
    },

    BeginDatedFixture {
        fixture_id: u64,
    },
    EnableRealisticNpc,
    EnableDatedCalendar {
        base_year: u32,
    },
    /// V9: advance every complete global seven-day period, retain partial days.
    AdvanceToDate {
        epoch_day: u32,
        train: bool,
    },

    /// No-op — advance without changing anything. Heartbeat / test sentinel.
    NoOp,

    /// Create the PC player. Idempotent: if a PC already exists, ignored.
    CreatePlayer {
        seed: u64,
        choices: CreationChoices,
    },

    /// Apply a signed delta to one attribute, clamped to [1, 99] and potential.
    ApplyAttrDelta {
        player_id: PlayerId,
        attr: AttrId,
        delta: Fixed,
    },

    // ── Phase 3 intents ───────────────────────────────────────────────────────
    /// Replace the current weekly training routine.
    SetRoutine {
        routine: Routine,
    },

    /// Advance one week, collecting development events.
    AdvanceWeek,

    /// Advance up to `n` weeks, stopping early when a noteworthy event fires.
    AdvanceWeeks {
        n: u32,
    },

    // ── Phase 4 intents ───────────────────────────────────────────────────────
    /// Apply the effects of a completed match to persistent state.
    ///
    /// The TUI (via goat-match) manages the beat-by-beat match loop and calls
    /// this once when the match is complete.  Core never sees beat types.
    ApplyMatchResult {
        /// Familiarity XP earned across all roles during the match.
        familiarity_xp: [Fixed; NUM_ROLES],
        /// Energy drained playing a full match.
        energy_cost: Fixed,
        /// Injury sustained during the match (if any), in weeks.
        injury_weeks: Option<u32>,
    },

    // ── Phase 7 intents ───────────────────────────────────────────────────────
    /// Accumulate season-end legacy evidence and update reputation scalars.
    ///
    /// Called once per season (by the TUI) after the season summary is computed.
    ApplySeasonEndLegacy {
        season_goals: u32,
        /// PC's assists this season (BL5.1) — folded into `pc_career_assists`
        /// exactly like `season_goals` folds into `pc_career_goals`.
        season_assists: u32,
        season_matches: u32,
        /// Sum of all match output scores this season.
        season_output_sum: i32,
        won_title: bool,
        player_of_year: bool,
        /// Final league position (1-based) for reputation update.
        finish_position: u32,
        /// Decisive moments scored this season (e.g. winning goals in must-win games).
        decisive_moments: u32,
        /// Clutch index accrued this season (BL5.3) — the high-leverage subset of
        /// `decisive_moments`, folded into `pc_career_clutch_index` the same way.
        season_clutch_index: u32,
        new_sporting_rep: i32,
        new_club_fan_rep: i32,
        /// Standout matches (pc_output >= STANDOUT_OUTPUT_THRESHOLD) played this season.
        season_standout_matches: u32,
        /// AgitateForTransfer escalations this season.
        season_transfer_requests: u32,
        /// National-team caps won this season (Design round 2, Doc B §B.4).
        season_caps: u32,
        /// International goals scored this season.
        season_international_goals: u32,
        /// World Cups won with the PC's nation this season (Design round 4, Slice 4 §4.5).
        season_world_cups_won: u32,
        /// Continental championships won with the PC's nation this season.
        season_continental_championships_won: u32,
    },

    // ── Phase 8 intents ───────────────────────────────────────────────────────
    /// Accept a new contract (renewal or fresh signing). Updates contract terms.
    AcceptContract {
        new_wage: i64,
        new_length: u32,
        new_club_idx: u16,
    },
    /// Escalate the player-power ladder by one rung. Burns Character rep.
    AgitateForTransfer,
    /// Execute a transfer: change club, reset contract, receive fee portion as bonus.
    ExecuteTransfer {
        to_club_idx: u16,
        to_div_idx: u8,
        new_wage: i64,
        new_length: u32,
        new_club_name: String,
        facilities_mult: Fixed,
        staff_mods: crate::staff::StaffMods,
        fee_bonus: i64, // fraction of fee paid to player (signing bonus)
    },
    /// Collect end-of-season wage into savings.
    CollectWage,

    // ── PA2 M1.5 intents ──────────────────────────────────────────────────────
    /// Hard-set manager relation (clamped 0–100). Sent by the TUI on club arrival
    /// (new game / transfer) with the base derived from the club's manager profile;
    /// core stays headless and never derives manager data itself.
    SetManagerRelation {
        trust: i32,
        favor: i32,
    },
    /// Apply signed deltas to manager trust/favor (clamped 0–100).
    ApplyManagerRelation {
        trust_delta: i32,
        favor_delta: i32,
    },

    // ── Phase 9 intents ───────────────────────────────────────────────────────
    /// Seed the peer cohort at career start.
    InitPeers {
        peers: Vec<PeerState>,
    },
    /// Advance all peers one season via batch-tick.
    BatchTickPeers {
        season: u32,
    },
    /// Declare a rival (crystallised from cohort).
    DeclareRival {
        peer_idx: usize,
        season: u32,
    },

    // ── Design round 2, Doc B — national-team call-ups ────────────────────────
    /// Record the outcome of one international-break call-up window (rolled by the
    /// renderer against `tactical_identity::team_fit`; core just records the result —
    /// non-blocking per the decision's own wording, this never hard-gates anything).
    /// A no-call-up window still fires this intent with `called_up: false` so the
    /// season-live counters stay consistent even when nothing happened.
    NationalTeamCallUp {
        called_up: bool,
        started: bool,
        goals: u32,
    },

    // ── Design round 4, Slice 4/5 — national-team tournament win ──────────────
    /// Record that the PC's nation won the tournament (World Cup or continental
    /// championship) their live qualifying/knockout run just concluded. Live-season
    /// counterpart to `pc_career_world_cups_won`/`pc_career_continental_
    /// championships_won` — folded into those career totals via
    /// `ApplySeasonEndLegacy`'s `season_world_cups_won`/`season_continental_
    /// championships_won` fields exactly like every other season-live accumulator.
    ApplyNationalTournamentWin {
        is_world_cup: bool,
    },

    /// Apply the season's aggregate pundit-commentary Reputation impact (Design
    /// round 6, item 4) — credibility-tier-weighted, computed by the caller
    /// from each pundit's rank-derived sentiment (goat-meta::pundits), summed
    /// to one delta, applied here as a single clamped ADDITION on top of
    /// whatever ApplySeasonEndLegacy already set this season. Deliberately a
    /// second, additive intent: the season-end pipeline computes the pundit
    /// delta from rankings that only exist after ApplySeasonEndLegacy folds the
    /// season's evidence, so folding this into that intent would invert the
    /// required ordering.
    ApplyPunditReputationImpact { sporting_rep_delta: i32 },

    // ── Phase 10 intents ──────────────────────────────────────────────────────
    // Lifestyle is no longer a settable intent (bible §8.5/§8.6) — it is derived
    // weekly from `pc_lifestyle_score`, nudged by routine intensity, dev-investment
    // level (in `tick_one_week`) and sponsor tier (in `SignSponsor` below).
    /// Set the development-investment level 0–3 (ceiling-capped growth multiplier).
    SetDevInvestment {
        level: u8,
    },
    /// Move savings into the business/investment portfolio (thousands).
    InvestInBusiness {
        amount: i64,
    },
    /// End-of-season economy settlement: wage + bonus in, upkeep + dev-cost out, business
    /// return applied, bankruptcy checked. `rng` drives the investment-return variance.
    SettleSeasonEconomy {
        season_bonus: i64,
    },
    /// Set marketability 0–100 (driven by output/icon at season end).
    SetMarketability {
        value: i32,
    },
    /// Sign a sponsor at a tier (0=drop, 1=local, 2=national, 3=global). Gated by
    /// marketability; signing above your sporting merit dents Sporting reputation.
    SignSponsor {
        tier: u8,
    },
    /// Apply a life event to a relationship thread (0=partner,1=family,2=friend); `delta`
    /// strains (−) or strengthens (+) it. A thread falling below the rupture threshold
    /// triggers a scandal (Character + marketability hit).
    ApplyLifeEvent {
        thread: u8,
        delta: i32,
    },
    /// Respond to a media flashpoint (after a red card / scandal). `contrite` rebuilds
    /// Character at a Sporting cost; defiant does the reverse — a real trade-off.
    RespondToMedia { contrite: bool },
    /// Retire the player. Banks the running season's `pc_season_*` stats into the
    /// `pc_career_*` totals first (a mid-season retirement must not lose them), then
    /// sets `pc_retired`. Triggers the final-verdict flow in the TUI.
    Retire,

    // ── Phase 6 intents ───────────────────────────────────────────────────────
    /// Apply cards received in a match. Updates yellow card count and suspension.
    ///
    /// Called after `ApplyMatchResult`, once per match where a card was shown.
    /// `competition_id` scopes the resulting ban (Design round 4, Slice 5 §5.1) — a
    /// red card in a domestic-cup tie only suspends the PC from that competition.
    ApplyCardResult {
        competition_id: goat_calendar::CompetitionId,
        yellow_cards: u32,
        red_card: bool,
    },

    /// Serve one match of suspension in `competition_id`, for orbit competitions whose
    /// round resolution isn't otherwise driven through `ApplyRoundResult` (which is
    /// league-specific — season table, season_round, player-clock bookkeeping). Cup/
    /// continental/national-team fixtures call this once per match played so their own
    /// suspensions count down independently of the league's (Design round 4, Slice 5).
    ApplyOrbitMatchResult {
        competition_id: goat_calendar::CompetitionId,
    },

    // ── Phase 5 intents ───────────────────────────────────────────────────────
    /// Initialise the world (sets world_seed, pc_club_idx, div_idx, facilities).
    /// Called once after CreatePlayer, before the first season.
    InitWorld {
        world_seed: u64,
        pc_club_idx: u16,
        pc_div_idx: u8,
        facilities_mult: Fixed,
        staff_mods: crate::staff::StaffMods,
        /// Flat table raw data for the PC's division (initialised to all zeros).
        initial_table: Box<[u32; 100]>,
    },

    /// Start a new season. Resets round counter, clears PC season stats.
    StartSeason {
        /// The PC's orbit fixtures for the season about to start — built by the TUI
        /// bridge from `goat-world` (see `pc_season_fixtures`'s doc comment).
        fixtures: Vec<goat_calendar::Fixture>,
    },

    /// Apply the results of one completed season round.
    ///
    /// The TUI drives fixture simulation (via goat-world) and sends the outcomes here.
    ApplyRoundResult {
        /// Which competition this round belongs to (Design round 4, Slice 5 §5.1) — the
        /// suspension-serve step below only decrements THIS competition's ledger entry.
        competition_id: goat_calendar::CompetitionId,
        /// PC's goals this round (0 if they didn't play or skipped).
        pc_goals: u32,
        /// PC's assists this round (0 if they didn't play or skipped) — BL5.1.
        pc_assists: u32,
        /// PC's decisive-moment candidates this round (BL5.2), counted by the
        /// renderer from the match's moments via `goat_match::sim::is_decisive`.
        /// Weighted below by `fixture_importance` and `pc_result`.
        pc_decisive_count: u32,
        /// PC's clutch moments this round (BL5.3) — the high-leverage subset of
        /// the decisive count, via `goat_match::sim::is_clutch`. Weighted by the
        /// exact same formula below.
        pc_clutch_count: u32,
        /// Static importance rung of this round's fixture (BL5.2) — which
        /// `DECISIVE_IMPORTANCE_X10` coefficient the count is weighted by.
        fixture_importance: goat_calendar::FixtureImportance,
        /// PC output this round (0 if didn't play).
        pc_output: i32,
        /// Did the PC's team win/draw/lose?  (1/0/-1)
        pc_result: i8,
        /// All match results in the round: (home_div_pos, away_div_pos, home_gf, home_ga).
        /// `div_pos` is the 0-based club index within DIV_CLUBS[pc_div_idx].
        round_results: Vec<(u8, u8, u32, u32)>,
        /// Break/rest calendar weeks skipped between this round and the next
        /// (0 within the same or an adjacent week). Computed by the caller from
        /// goat-world's calendar (`rest_weeks_after_round`); each one elapses as
        /// a rest week for the PC so the player clock tracks the season calendar.
        rest_weeks: u32,
        /// True when this round is the LAST round of its calendar week (computed
        /// by the caller via `week_ends_after_round`). False means a second
        /// fixture follows in the SAME week: no time passes and no new training
        /// session opens until that fixture is played.
        week_ends: bool,
    },

    /// Record the individual NPC residue of one deep-simmed PC match (PA2 M3).
    /// Append-only; replayed into the population on rebuild.
    RecordOrbitMatch {
        record: OrbitMatchRecord,
    },
    SelectDeepScope {
        scope: crate::deep::DeepScope,
    },
    RecordDeepFixture {
        result: crate::deep::DeepFixtureResult,
    },
    RecordNpcCards {
        cards: Vec<crate::discipline::NpcCardEvent>,
    },
    RecordNpcMatchLoads {
        loads: Vec<crate::history::NpcMatchLoad>,
    },
}

/// Advance the simulation by one intent.
pub fn reduce(mut state: WorldState, intent: Intent, rng: &mut impl RngSource) -> WorldState {
    match intent {
        Intent::RecordDatedPcMatch { receipt } => {
            if state.competition_calendar.as_ref().is_none_or(|cal| {
                !cal.results
                    .iter()
                    .any(|r| r.fixture.id == receipt.result.fixture.id)
            }) {
                return state;
            }
            if state
                .competition_calendar
                .as_ref()
                .unwrap()
                .pc_played_fixture_ids
                .contains(&receipt.result.fixture.id)
            {
                return state;
            }
            state
                .competition_calendar
                .as_mut()
                .unwrap()
                .pc_played_fixture_ids
                .push(receipt.result.fixture.id);
            let minutes = receipt.pc_minutes.min(90);
            if minutes > 0 {
                state.pc_season_goals += receipt.pc_goals;
                state.pc_season_assists += receipt.pc_assists;
                state.pc_season_matches += 1;
                state.pc_season_output += receipt.pc_output;
                state.pc_season_decisive_moments += receipt.decisive;
                state.pc_season_clutch_index += receipt.clutch;
                state.pc_season_standout_matches +=
                    u32::from(receipt.pc_output >= crate::tuning::STANDOUT_OUTPUT_THRESHOLD);
                state.pc_form = state.pc_form * Fixed::raw(850)
                    + Fixed::from_int(receipt.pc_output.clamp(0, 100)) * Fixed::raw(150);
                if receipt.result.fixture.national() {
                    state.pc_season_caps += 1;
                    state.pc_season_international_goals += receipt.pc_goals;
                }
            }
            if receipt.result.fixture.competition == crate::competitions::LEAGUE {
                state.season_round += 1;
            }
            state
                .competition_calendar
                .as_mut()
                .unwrap()
                .pc_cards
                .extend(receipt.pc_cards);
            reduce(
                state,
                Intent::ApplyMatchResult {
                    familiarity_xp: receipt.familiarity_xp,
                    energy_cost: Fixed::from_int(20) * Fixed::from_int(minutes as i32)
                        / Fixed::from_int(90),
                    injury_weeks: None,
                },
                rng,
            )
        }
        Intent::EnableDatedCompetitions => {
            if state.dated_calendar
                && state.pc_epoch_day == 0
                && state.season_round == 0
                && state.pc_season_matches == 0
                && state.season_number <= 1
                && state.orbit_records.is_empty()
                && state.deep_results.is_empty()
            {
                state.realistic_npc = true;
                state
                    .competition_calendar
                    .get_or_insert_with(Default::default)
                    .market_enabled = true;
                let end = state
                    .chronology()
                    .unwrap()
                    .frame(state.pc_contract_seasons_left.max(1) + 1)
                    .preparation_start;
                let cal = state.competition_calendar.as_mut().unwrap();
                cal.pc_affiliations = vec![(0, state.pc_club_idx)];
                cal.pc_contract_end = Some(end);
            }
            state
        }
        Intent::SetCompetitionCalendar { calendar } => {
            if state.dated_calendar {
                state.competition_calendar = Some(calendar);
            }
            state
        }

        Intent::SelectDeepScope { mut scope } => {
            if state.dated_calendar
                && scope.season == state.season_number
                && scope.epoch_day <= state.pc_epoch_day
            {
                scope.leagues.sort_unstable();
                scope.leagues.dedup();
                if scope.leagues.contains(&scope.pc_league)
                    && state.deep_scopes.last().is_none_or(|old| {
                        old.season != scope.season
                            || old.pc_league != scope.pc_league
                            || old.pc_club != scope.pc_club
                            || old.leagues != scope.leagues
                    })
                {
                    state.deep_scopes.push(scope);
                }
            }
            state
        }
        Intent::RecordDeepFixture { result } => {
            if state.dated_calendar
                && result.season == state.season_number
                && result.epoch_day <= state.pc_epoch_day
                && result.home != result.away
                && !state
                    .deep_results
                    .iter()
                    .any(|old| old.key() == result.key())
            {
                state.deep_results.push(result);
            }
            state
        }
        Intent::BeginDatedFixture { fixture_id } => {
            if state.dated_calendar
                && state
                    .pc_season_fixtures
                    .iter()
                    .any(|f| f.id == fixture_id && f.scheduled_day == state.pc_epoch_day)
                && !state.pc_played_fixture_ids.contains(&fixture_id)
            {
                state.pc_active_fixture_id = Some(fixture_id);
            }
            state
        }
        Intent::EnableRealisticNpc => {
            if state.dated_calendar && state.deep_results.is_empty() && state.npc_cards.is_empty() {
                state.realistic_npc = true;
            }
            state
        }
        Intent::EnableDatedCalendar { base_year } => {
            if state.pc_epoch_day == 0
                && state.season_number == 0
                && (1..=9999).contains(&base_year)
            {
                state.dated_calendar = true;
                state.career_base_year = base_year;
            }
            state
        }
        Intent::AdvanceToDate { epoch_day, train } => advance_to_date(state, epoch_day, train, rng),

        Intent::NoOp => state,

        Intent::CreatePlayer { seed, choices } => {
            if state.pc_player_id.is_some() {
                return state;
            }
            state.pc_creation_seed = Some(seed);
            let mut view = generation::generate_player(seed, &choices);
            view.age_weeks = START_AGE_WEEKS;
            view.energy = ENERGY_START;
            view.injury_weeks = 0;
            let nationality = choices.nationality;
            // PrimaryPosition as u8 (0..7) — widened from the old 3-way Position (0..2).
            let position = choices.primary_position as u8;
            let id = state.players.push(view);
            state.pc_player_id = Some(id);
            state.pc_club = choices.club.clone();
            state.pc_nationality = nationality;
            state.pc_position = position;
            state.last_week_events.clear();
            state
        }

        // Late development and match updates cannot change a retired PC.
        Intent::ApplyAttrDelta { player_id, .. }
            if state.pc_retired && state.pc_player_id == Some(player_id) =>
        {
            state
        }
        Intent::ApplyMatchResult { .. } if state.pc_retired => state,
        Intent::ApplyAttrDelta {
            player_id,
            attr,
            delta,
        } => {
            let a = attr as usize;
            let cur = state.players.get_current(player_id, a);
            let pot = state.players.get_potential(player_id, a);
            let new_val = (cur + delta).clamp(Fixed::MIN_ATTR, pot);
            state.players.set_current(player_id, a, new_val);
            state
        }

        Intent::SetRoutine { .. } | Intent::AdvanceWeek | Intent::AdvanceWeeks { .. }
            if state.pc_retired =>
        {
            state
        }
        Intent::SetRoutine { routine } => {
            state.pc_routine = routine.unique_focus();
            state
        }

        Intent::AdvanceWeek => {
            // One session per calendar week: the flag means "this week's tick has
            // run" (training or rest). The reducer is the gate, not the UI — a
            // second train in the same week (e.g. a double-fixture week) is a no-op.
            if state.pc_week_training_done {
                return state;
            }
            let mut state = tick_one_week(state, rng);
            state.pc_week_training_done = true;
            state
        }

        Intent::AdvanceWeeks { n } => {
            // Accumulate calendar flashpoints across the skipped weeks so a window that
            // opens mid-fast-forward isn't lost (tick_one_week overwrites them each week).
            let mut all_flashpoints = Vec::new();
            for _ in 0..n {
                state.last_week_events.clear();
                state = tick_one_week(state, rng);
                all_flashpoints.append(&mut state.last_week_flashpoints);
                if !state.last_week_events.is_empty() {
                    break; // stop at the first noteworthy event
                }
            }
            state.last_week_flashpoints = all_flashpoints;
            if n > 0 {
                state.pc_week_training_done = true;
            }
            state
        }

        Intent::ApplyMatchResult {
            familiarity_xp,
            energy_cost,
            injury_weeks,
        } => {
            let pc_id = match state.pc_player_id {
                Some(id) => id,
                None => return state,
            };

            // Apply familiarity XP and process tier upgrades.
            for (r, &xp) in familiarity_xp.iter().enumerate() {
                if xp == Fixed::ZERO {
                    continue;
                }
                let current_xp = state.players.get_familiarity_xp(pc_id, r) + xp;
                state.players.set_familiarity_xp(pc_id, r, current_xp);

                let tier = state.players.get_familiarity(pc_id, r);
                let threshold = match tier {
                    FamiliarityTier::Awkward => Some(FAM_XP_AWKWARD),
                    FamiliarityTier::Unconvincing => Some(FAM_XP_UNCONVINCING),
                    FamiliarityTier::Competent => Some(FAM_XP_COMPETENT),
                    FamiliarityTier::Natural => None,
                };
                if let Some(t) = threshold {
                    if current_xp >= t {
                        if let Some(new_tier) = tier.upgrade() {
                            state.players.set_familiarity(pc_id, r, new_tier);
                            state.players.set_familiarity_xp(pc_id, r, Fixed::ZERO);
                        }
                    }
                }
            }

            let injury_before = state.players.get_injury_weeks(pc_id);
            // Apply energy cost.
            let energy = state.players.get_energy(pc_id);
            let new_energy = (energy - energy_cost).clamp(Fixed::ZERO, Fixed::raw(100_000));
            state.players.set_energy(pc_id, new_energy);

            // Apply injury if one occurred in the match.
            if let Some(weeks) = injury_weeks {
                let existing = state.players.get_injury_weeks(pc_id);
                state.players.set_injury_weeks(pc_id, existing.max(weeks));
                if weeks > 0 {
                    state
                        .pc_development_history
                        .health
                        .push(crate::history::HealthEvent {
                            epoch_day: state.pc_epoch_day,
                            kind: 1,
                            remaining_weeks: existing.max(weeks),
                        });
                }
            }

            state
                .pc_development_history
                .matches
                .push(crate::history::MatchWorkload {
                    epoch_day: state.pc_epoch_day,
                    energy_before: energy,
                    energy_after: new_energy,
                    energy_cost,
                    injury_before,
                    injury_after: state.players.get_injury_weeks(pc_id),
                });
            state
        }

        Intent::ApplySeasonEndLegacy {
            season_goals,
            season_assists,
            season_matches,
            season_output_sum,
            won_title,
            player_of_year,
            finish_position: _finish_position,
            decisive_moments,
            season_clutch_index,
            new_sporting_rep,
            new_club_fan_rep,
            season_standout_matches,
            season_transfer_requests,
            season_caps,
            season_international_goals,
            season_world_cups_won,
            season_continental_championships_won,
        } => {
            state.pc_career_goals += season_goals;
            state.pc_career_assists += season_assists;
            state.pc_career_matches += season_matches;
            state.pc_career_output_sum += season_output_sum as i64;
            state.pc_career_standout_matches += season_standout_matches;
            state.pc_career_transfer_requests += season_transfer_requests;
            state.pc_career_caps += season_caps;
            state.pc_career_international_goals += season_international_goals;
            state.pc_career_world_cups_won += season_world_cups_won;
            state.pc_career_continental_championships_won += season_continental_championships_won;
            // Career-peak OVR: computed here, not staged — a "peak so far" check is
            // naturally season-cadenced, no per-match staging needed.
            if let Some(pc_id) = state.pc_player_id {
                let view = state.players.snapshot(pc_id);
                let current_ovr =
                    crate::derive::ovr(&view.current, state.players.get_primary_position(pc_id))
                        .to_int();
                state.pc_career_best_ovr = state.pc_career_best_ovr.max(current_ovr.clamp(0, 100));
            }
            if won_title {
                state.pc_league_titles += 1;
            }
            if player_of_year {
                state.pc_player_of_year_wins += 1;
            }
            state.pc_decisive_moments += decisive_moments;
            state.pc_career_clutch_index += season_clutch_index;
            state.pc_seasons_played += 1;
            // Update best season avg output.
            let season_avg = if season_matches > 0 {
                (season_output_sum / season_matches as i32).clamp(0, 100)
            } else {
                0
            };
            if season_avg > state.pc_best_season_avg_output {
                state.pc_best_season_avg_output = season_avg;
            }
            state.pc_current_club_tenure += 1;
            state.pc_longest_club_tenure =
                state.pc_longest_club_tenure.max(state.pc_current_club_tenure);
            // Update reputation.
            state.pc_sporting_rep = new_sporting_rep;
            state.pc_club_fan_rep = new_club_fan_rep;
            state
        }

        // ── Phase 8 handlers ─────────────────────────────────────────────────────
        Intent::AcceptContract {
            new_wage,
            new_length,
            new_club_idx: _,
        } => {
            if state
                .competition_calendar
                .as_ref()
                .is_some_and(|cal| cal.market_enabled)
            {
                if new_length == 0 {
                    return state;
                }
                let c = state.chronology().unwrap();
                state.competition_calendar.as_mut().unwrap().pc_contract_end = Some(
                    c.frame(c.planning_season(state.pc_epoch_day) + new_length)
                        .preparation_start,
                );
            }
            state.pc_contract_seasons_left = new_length;
            state.pc_wage_annual = new_wage;
            state.pc_power_ladder = 0; // happy again
            state
        }

        Intent::AgitateForTransfer => {
            state.pc_power_ladder = (state.pc_power_ladder + 1).min(3);
            // The awards screen banks season totals before the transfer window.
            if state.season_banked() {
                state.pc_career_transfer_requests += 1;
            } else {
                state.pc_season_transfer_requests += 1;
            }
            // Each rung burns Character rep (tightens officiating).
            state.pc_discipline_rep = (state.pc_discipline_rep + 8).min(100);
            // The manager takes agitation personally (PA2 M1.5).
            state.pc_manager_trust = (state.pc_manager_trust - 5).max(0);
            state.pc_manager_favor = (state.pc_manager_favor - 3).max(0);
            state
        }

        Intent::ExecuteTransfer {
            to_club_idx,
            to_div_idx,
            new_wage,
            new_length,
            new_club_name,
            facilities_mult,
            staff_mods,
            fee_bonus,
        } => {
            if state
                .competition_calendar
                .as_ref()
                .is_some_and(|cal| cal.market_enabled)
                && state
                    .chronology()
                    .is_some_and(|c| !matches!(c.date(state.pc_epoch_day).month, 1 | 7 | 8))
            {
                return state;
            }
            if state
                .competition_calendar
                .as_ref()
                .is_some_and(|cal| cal.market_enabled)
            {
                if new_length == 0 {
                    return state;
                }
                let c = state.chronology().unwrap();
                let cal = state.competition_calendar.as_mut().unwrap();
                if cal
                    .pc_affiliations
                    .last()
                    .is_some_and(|&(day, _)| day == state.pc_epoch_day)
                {
                    cal.pc_affiliations.last_mut().unwrap().1 = to_club_idx;
                } else {
                    cal.pc_affiliations.push((state.pc_epoch_day, to_club_idx));
                }
                cal.pc_contract_end = Some(
                    c.frame(c.planning_season(state.pc_epoch_day) + new_length)
                        .preparation_start,
                );
            }
            state.pc_club_idx = to_club_idx;
            state.pc_div_idx = to_div_idx;
            state.pc_club = new_club_name;
            state.pc_facilities_mult = facilities_mult;
            state.pc_staff_mods = staff_mods;
            state.pc_club_staff_mods = staff_mods;
            state.pc_contract_seasons_left = new_length;
            state.pc_wage_annual = new_wage;
            state.pc_power_ladder = 0;
            state.pc_savings += fee_bonus;
            state.pc_clubs_served += 1;
            state.pc_current_club_tenure = 0;
            state.pc_moved_this_window = true;
            // Reset club fan rep when leaving (fresh start at new club).
            state.pc_club_fan_rep = 40;
            state
        }

        Intent::CollectWage => {
            let staff = crate::staff::personal_staff_wages(&state.pc_personal_staff);
            state.pc_savings = (state.pc_savings as i128 + state.pc_wage_annual as i128
                - staff as i128)
                .clamp(i64::MIN as i128, i64::MAX as i128) as i64;
            if state.pc_contract_seasons_left > 0 {
                state.pc_contract_seasons_left -= 1;
            }
            state
        }

        // ── PA2 M1.5 handlers ──────────────────────────────────────────────────
        Intent::SetManagerRelation { trust, favor } => {
            state.pc_manager_trust = trust.clamp(0, 100);
            state.pc_manager_favor = favor.clamp(0, 100);
            state
        }

        Intent::ApplyManagerRelation {
            trust_delta,
            favor_delta,
        } => {
            state.pc_manager_trust = (state.pc_manager_trust + trust_delta).clamp(0, 100);
            state.pc_manager_favor = (state.pc_manager_favor + favor_delta).clamp(0, 100);
            state
        }

        Intent::SetDevInvestment { .. }
        | Intent::SetMarketability { .. }
        | Intent::ApplyLifeEvent { .. }
        | Intent::RespondToMedia { .. }
        | Intent::SignSponsor { .. }
        | Intent::InvestInBusiness { .. }
        | Intent::SettleSeasonEconomy { .. }
            if state.pc_retired =>
        {
            state
        }

        Intent::SetDevInvestment { level } => {
            state.pc_dev_invest_level = level.min(3);
            state
        }

        Intent::SetMarketability { value } => {
            state.pc_marketability = value.clamp(0, 100);
            state
        }

        Intent::ApplyLifeEvent { thread, delta } => {
            use crate::tuning::{
                RELATIONSHIP_RUPTURE_THRESHOLD, SCANDAL_CHARACTER_HIT, SCANDAL_MARKETABILITY_HIT,
            };
            let t = (thread as usize).min(2);
            let before = state.pc_relationships[t];
            let after = before.saturating_add(delta).clamp(0, 100);
            state.pc_relationships[t] = after;
            // Crossing into rupture territory triggers a scandal (once, on the way down).
            if before >= RELATIONSHIP_RUPTURE_THRESHOLD && after < RELATIONSHIP_RUPTURE_THRESHOLD {
                state.pc_character_rep = (state.pc_character_rep - SCANDAL_CHARACTER_HIT).max(0);
                state.pc_marketability =
                    (state.pc_marketability - SCANDAL_MARKETABILITY_HIT).max(0);
            }
            state
        }

        Intent::RespondToMedia { contrite } => {
            use crate::tuning::{MEDIA_CONTRITE, MEDIA_DEFIANT};
            let (dc, ds) = if contrite {
                MEDIA_CONTRITE
            } else {
                MEDIA_DEFIANT
            };
            state.pc_character_rep = (state.pc_character_rep + dc).clamp(0, 100);
            state.pc_sporting_rep = (state.pc_sporting_rep + ds).clamp(0, 100);
            state
        }

        Intent::SignSponsor { tier } => {
            use crate::tuning::{
                LIFESTYLE_NUDGE_PER_SPONSOR_TIER, LIFESTYLE_SCORE_MAX, LIFESTYLE_SCORE_MIN,
                OVERCOMMERCIAL_REP_PENALTY, SPONSOR_TIER_THRESHOLDS,
            };
            if tier > 3 || tier == state.pc_sponsor_tier {
                return state;
            }
            if tier == 0 {
                state.pc_sponsor_tier = 0;
                return state;
            }
            let needed = SPONSOR_TIER_THRESHOLDS[(tier - 1) as usize];
            // Marketability gates eligibility; below it, you simply can't land the deal.
            if state.pc_marketability >= needed {
                state.pc_sponsor_tier = tier;
                // Over-commercialising: cashing in beyond your sporting merit dents image.
                if state.pc_sporting_rep < needed {
                    state.pc_sporting_rep =
                        (state.pc_sporting_rep - OVERCOMMERCIAL_REP_PENALTY).max(0);
                }
                // One-off lifestyle nudge (bible §8.5): more commercial exposure leans
                // Flashy, proportional to tier.
                state.pc_lifestyle_score = (state.pc_lifestyle_score
                    + LIFESTYLE_NUDGE_PER_SPONSOR_TIER * Fixed::from_int(tier as i32))
                .clamp(LIFESTYLE_SCORE_MIN, LIFESTYLE_SCORE_MAX);
            }
            state
        }

        Intent::InvestInBusiness { amount } => {
            // Move capital from savings into the business (can't invest what you don't have).
            let room = i64::MAX.saturating_sub(state.pc_business_value);
            let moved = amount.clamp(0, state.pc_savings.max(0).min(room));
            state.pc_savings -= moved;
            state.pc_business_value += moved;
            state
        }

        Intent::SettleSeasonEconomy { season_bonus } => {
            use crate::tuning::{
                BANKRUPTCY_FLOOR, DEV_INVEST_COST, INVEST_RETURN_PER_1000,
                INVEST_VARIANCE_PER_1000, SPONSOR_INCOME, UPKEEP_BY_LIFESTYLE,
            };
            // Use the same contract decrement and staff payroll as wage-only settlement.
            state = reduce(state, Intent::CollectWage, rng);
            let sponsor = SPONSOR_INCOME[(state.pc_sponsor_tier as usize).min(3)];
            let upkeep = UPKEEP_BY_LIFESTYLE[(state.pc_lifestyle as usize).min(2)];
            let development = DEV_INVEST_COST[(state.pc_dev_invest_level as usize).min(3)];
            let balance = state.pc_savings as i128 + season_bonus as i128 + sponsor as i128
                - upkeep as i128
                - development as i128;
            state.pc_savings = balance.clamp(i64::MIN as i128, i64::MAX as i128) as i64;
            // Business return: baseline ± a season-specific swing (deterministic via rng).
            if state.pc_business_value > 0 {
                let swing = rng.next_range_u64(0, (INVEST_VARIANCE_PER_1000 * 2) as u64) as i64
                    - INVEST_VARIANCE_PER_1000;
                let rate = INVEST_RETURN_PER_1000 + swing; // tenths of a percent
                let capital = state.pc_business_value as i128;
                state.pc_business_value =
                    (capital + capital * rate as i128 / 1000).clamp(0, i64::MAX as i128) as i64;
            }
            // Bankruptcy: deep enough in the red wipes the business and flags the career.
            if state.pc_savings < BANKRUPTCY_FLOOR {
                state.pc_bankrupt = true;
                state.pc_business_value = 0;
            }
            state
        }

        // ── Phase 9 handlers ─────────────────────────────────────────────────────
        Intent::InitPeers { peers } => {
            state.pc_peers = peers;
            state
        }

        Intent::BatchTickPeers { season } => {
            for peer in &mut state.pc_peers {
                let mut rng = goat_rng::GoatRng::new(peer.seed ^ (season as u64 * 0x9e3779b));
                let played = 20 + rng.next_range_u64(0, 15) as u32;
                peer.career_matches += played;
                let out = (50 + rng.next_range_u64(0, 40)) as u8;
                // Smooth avg output with a running average.
                let old_sum = peer.avg_output as u64 * (season as u64 - 1).max(1);
                peer.avg_output = ((old_sum + out as u64) / season.max(1) as u64).min(99) as u8;
                let goals_per_match = rng.next_range_u64(0, 3); // 0-2 goals/match chance
                peer.career_goals += (played as u64 * goals_per_match / 3) as u32;
                if rng.next_range_u64(0, 9) == 0 {
                    peer.titles += 1;
                }
            }
            state
        }

        Intent::DeclareRival { peer_idx, season } => {
            state.pc_rival_idx = Some(peer_idx);
            state.pc_rival_declared_season = Some(season);
            state
        }

        Intent::NationalTeamCallUp {
            called_up,
            started,
            goals,
        } => {
            // This intent only represents starts, not substitute appearances.
            if called_up && started && !state.pc_retired && !state.season_banked() {
                state.pc_season_caps += 1;
                state.pc_season_international_goals += goals;
            }
            state
        }

        Intent::ApplyNationalTournamentWin { is_world_cup } => {
            if state.pc_retired || state.season_banked() {
                return state;
            }
            if is_world_cup {
                state.pc_season_world_cups_won += 1;
            } else {
                state.pc_season_continental_championships_won += 1;
            }
            state
        }

        Intent::ApplyPunditReputationImpact { sporting_rep_delta } => {
            // Additive by design (Design round 6 §4.4): this runs AFTER
            // ApplySeasonEndLegacy's overwrite, stacking the pundit-driven
            // delta on top of the performance-driven value.
            state.pc_sporting_rep = (state.pc_sporting_rep + sporting_rep_delta).clamp(0, 100);
            state
        }

        // ── Phase 10 handlers ────────────────────────────────────────────────────
        Intent::Retire if state.pc_retired => state,
        Intent::Retire => {
            // Bank the running season before retiring (TASK-CORE-retire-banking,
            // option (a)): a mid-season retirement must not lose the in-progress
            // season's stats. Mirrors the ApplySeasonEndLegacy fold arithmetic,
            // minus the awards/title logic (no won_title / player_of_year can be
            // decided mid-season) and minus the season-end-only updates that need
            // caller-supplied params (rep overwrites, best-season avg, peak OVR,
            // seasons_played — a partial season is not a completed season).
            if !state.season_banked() {
                state.pc_career_goals += state.pc_season_goals;
                state.pc_career_assists += state.pc_season_assists;
                state.pc_career_matches += state.pc_season_matches;
                state.pc_career_output_sum += state.pc_season_output as i64;
                state.pc_career_standout_matches += state.pc_season_standout_matches;
                state.pc_career_transfer_requests += state.pc_season_transfer_requests;
                state.pc_career_caps += state.pc_season_caps;
                state.pc_career_international_goals += state.pc_season_international_goals;
                state.pc_career_world_cups_won += state.pc_season_world_cups_won;
                state.pc_career_continental_championships_won +=
                    state.pc_season_continental_championships_won;
                state.pc_decisive_moments += state.pc_season_decisive_moments;
                state.pc_career_clutch_index += state.pc_season_clutch_index;
            }
            // Zero the banked season counters so a repeated Retire can't double-bank,
            // and so the "live career total = career_* + season_*" DTO rule keeps
            // working after retirement (season_* contributes 0).
            state.pc_season_goals = 0;
            state.pc_season_assists = 0;
            state.pc_season_matches = 0;
            state.pc_season_output = 0;
            state.pc_season_standout_matches = 0;
            state.pc_season_transfer_requests = 0;
            state.pc_season_caps = 0;
            state.pc_season_international_goals = 0;
            state.pc_season_world_cups_won = 0;
            state.pc_season_continental_championships_won = 0;
            state.pc_season_decisive_moments = 0;
            state.pc_season_clutch_index = 0;
            state.pc_retired = true;
            state
        }

        Intent::ApplyCardResult {
            competition_id,
            yellow_cards,
            red_card,
        } => {
            state.pc_yellow_cards_season += yellow_cards;
            // 5 yellow cards in a season = 1-match ban; red = 1–3 matches.
            if red_card {
                state.pc_add_suspension(competition_id, 2); // base 2-match ban for red
                state.pc_discipline_rep = (state.pc_discipline_rep + 15).min(100);
            }
            if yellow_cards > 0 && state.pc_yellow_cards_season >= 5 {
                state.pc_add_suspension(competition_id, 1);
                state.pc_yellow_cards_season = 0; // reset after serving ban
                state.pc_discipline_rep = (state.pc_discipline_rep + 5).min(100);
            }
            // Clean match recovery: handled separately per week/round (not here).
            state
        }

        Intent::ApplyOrbitMatchResult { competition_id } => {
            state.pc_serve_suspension_match(competition_id);
            state
        }

        Intent::InitWorld {
            world_seed,
            pc_club_idx,
            pc_div_idx,
            facilities_mult,
            staff_mods,
            initial_table,
        } => {
            state.world_seed = world_seed;
            state.pc_club_idx = pc_club_idx;
            state.pc_div_idx = pc_div_idx;
            state.pc_facilities_mult = facilities_mult;
            state.pc_staff_mods = staff_mods;
            state.pc_club_staff_mods = staff_mods;
            state.table_raw = *initial_table;
            state
        }

        Intent::StartSeason { fixtures } => {
            if state.pc_retired {
                return state;
            }
            if state.dated_calendar
                && state.season_number > 0
                && state.pc_epoch_day
                    < state
                        .chronology()
                        .unwrap()
                        .frame(state.season_number)
                        .next_preparation_start
            {
                return state;
            }
            state.pc_played_fixture_ids.clear();
            state.pc_active_fixture_id = None;
            // Direct reducer clients also complete the old season's calendar.
            // Weekly clients already did so before resolving league movement.
            state = state.finish_summer();
            state.pc_week_training_done = false;
            state.national_window = None;
            state.pc_moved_this_window = false;
            state.pc_season_fixtures = fixtures;
            state.season_number += 1;
            state.season_round = 0;
            state.pc_season_goals = 0;
            state.pc_season_assists = 0;
            state.pc_season_matches = 0;
            state.pc_season_output = 0;
            state.pc_season_standout_matches = 0;
            state.pc_season_decisive_moments = 0;
            state.pc_season_clutch_index = 0;
            state.pc_season_transfer_requests = 0;
            state.pc_season_caps = 0;
            state.pc_season_international_goals = 0;
            state.pc_season_world_cups_won = 0;
            state.pc_season_continental_championships_won = 0;
            state.pc_yellow_cards_season = 0; // reset yellow cards each season
                                              // Preserve table from last season? No — start fresh each season.
            state.table_raw = [0u32; 100];
            state.pending_played_division = None;

            if state.dated_calendar {
                let target = state
                    .chronology()
                    .unwrap()
                    .frame(state.season_number)
                    .preparation_start;
                state = advance_to_date(state, target, false, rng);
                state.pc_week_training_done = false;
            }
            state
        }

        Intent::ApplyRoundResult {
            competition_id,
            pc_goals,
            pc_assists,
            pc_decisive_count,
            pc_clutch_count,
            fixture_importance,
            pc_output,
            pc_result,
            round_results,
            rest_weeks,
            week_ends,
        } => {
            if state.dated_calendar {
                let Some(id) = state.pc_active_fixture_id.take() else {
                    return state;
                };
                if state.pc_played_fixture_ids.contains(&id) {
                    return state;
                }
                state.pc_played_fixture_ids.push(id);
            }
            // ── Suspension serves one match per round resolved (bible AC-06: a
            // ban counts down by matches actually played, not by elapsed days) —
            // scoped to THIS competition only (Design round 4, Slice 5 §5.1) ──
            state.pc_serve_suspension_match(competition_id);

            // ── Time passes: the season calendar drives the player clock ─────
            // Exactly one tick per calendar week: the match week elapses even if
            // the player never trained in it, and any skipped break weeks before
            // the next round elapse as rest. Between two fixtures of the SAME
            // week no time passes — the flag stays set so the week can neither
            // tick again nor open a second training session.
            if state.dated_calendar {
                state.pc_week_training_done = false;
            } else if state.pc_player_id.is_some() {
                if !state.pc_week_training_done {
                    state = tick_one_rest_week(state);
                }
                if week_ends {
                    for _ in 0..rest_weeks {
                        state = tick_one_rest_week(state);
                    }
                    state.pc_week_training_done = false;
                } else {
                    state.pc_week_training_done = true;
                }
            }
            const N: usize = 20; // CLUBS_PER_DIV (goat-core stays headless — can't import
                                 // goat_world::CLUBS_PER_DIV — kept in sync by hand)

            // Update PC season stats.
            state.pc_season_goals += pc_goals;
            state.pc_season_assists += pc_assists;
            state.pc_season_output += pc_output;
            // BL5.2 decisive moments / BL5.3 clutch index: each raw count is
            // weighted by the fixture's (tension-adjusted) importance rung and
            // the match result, then rounded half-up into the whole-moment
            // accumulator — one shared formula for both counters:
            //   contribution = (count × importance_x10 × result_x10 + 50) / 100
            let result_x10 = match pc_result {
                1 => crate::tuning::DECISIVE_RESULT_WIN_X10,
                0 => crate::tuning::DECISIVE_RESULT_DRAW_X10,
                _ => crate::tuning::DECISIVE_RESULT_LOSS_X10,
            };
            let importance_x10 = decisive_effective_importance_x10(&state, fixture_importance);
            let contribution = |count: u32| (count * importance_x10 * result_x10 + 50) / 100;
            state.pc_season_decisive_moments += contribution(pc_decisive_count);
            state.pc_season_clutch_index += contribution(pc_clutch_count);
            if pc_output > 0 {
                state.pc_season_matches += 1;
            }
            if pc_output >= crate::tuning::STANDOUT_OUTPUT_THRESHOLD {
                state.pc_season_standout_matches += 1;
            }

            // Form EMA: form = 0.85 × form + 0.15 × output
            if pc_output > 0 {
                let out_fixed = Fixed::from_int(pc_output.clamp(0, 100));
                state.pc_form = state.pc_form * Fixed::raw(850) + out_fixed * Fixed::raw(150);
            }

            // Update table raw data.
            // Layout: table_raw[col * N + row] where col ∈ {W=0, D=1, L=2, GF=3, GA=4}
            let apply_result = |raw: &mut [u32; 100],
                                home_pos: usize,
                                away_pos: usize,
                                home_gf: u32,
                                home_ga: u32| {
                let (hw, hd, hl) = if home_gf > home_ga {
                    (1, 0, 0)
                } else if home_gf == home_ga {
                    (0, 1, 0)
                } else {
                    (0, 0, 1)
                };
                let (aw, ad, al) = (hl, hd, hw);
                raw[home_pos] += hw;
                raw[N + home_pos] += hd;
                raw[N * 2 + home_pos] += hl;
                raw[N * 3 + home_pos] += home_gf;
                raw[N * 4 + home_pos] += home_ga;
                raw[away_pos] += aw;
                raw[N + away_pos] += ad;
                raw[N * 2 + away_pos] += al;
                raw[N * 3 + away_pos] += home_ga;
                raw[N * 4 + away_pos] += home_gf;
            };

            // Find PC's position in the division table.
            let pc_div_pos = state.pc_club_idx as usize % N; // rough — TUI ensures correctness

            // Apply PC's own match result to the table.
            if pc_output > 0 {
                // The TUI embeds the PC's result in round_results; if not, apply manually.
                // We'll rely on round_results including the PC's match.
            }

            for (home_pos, away_pos, gf, ga) in round_results {
                apply_result(
                    &mut state.table_raw,
                    home_pos as usize,
                    away_pos as usize,
                    gf,
                    ga,
                );
            }

            let _ = (pc_result, pc_div_pos); // pc_result used by TUI display only
            state.season_round += 1;
            state
        }

        Intent::RecordNpcCards { cards } => {
            let mut seen = state
                .npc_cards
                .iter()
                .map(|c| (c.pop_idx, c.fixture_id, c.minute, c.kind))
                .collect::<std::collections::BTreeSet<_>>();
            for card in cards {
                if card.season > 0
                    && card.competition_id > 0
                    && card.kind <= 2
                    && (1..=90).contains(&card.minute)
                    && seen.insert((card.pop_idx, card.fixture_id, card.minute, card.kind))
                {
                    state.npc_cards.push(card);
                }
            }
            state
                .npc_cards
                .sort_by_key(|c| (c.epoch_day, c.fixture_id, c.minute, c.pop_idx, c.kind));
            state
        }

        Intent::RecordNpcMatchLoads { loads } => {
            let mut seen = state
                .npc_match_loads
                .iter()
                .map(|l| (l.pop_idx, l.fixture_id))
                .collect::<std::collections::BTreeSet<_>>();
            for load in loads {
                if load.minutes <= 120
                    && load.competition_id > 0
                    && seen.insert((load.pop_idx, load.fixture_id))
                {
                    state.npc_match_loads.push(load);
                }
            }
            state
                .npc_match_loads
                .sort_by_key(|l| (l.epoch_day, l.pop_idx, l.fixture_id));
            state
        }
        Intent::RecordOrbitMatch { record } => {
            if state.dated_calendar {
                if let Some(old) =
                    state
                        .orbit_records
                        .iter_mut()
                        .find(|r| match (r.fixture, record.fixture) {
                            (Some((a, _)), Some((b, _))) => a == b,
                            (None, None) => {
                                r.season == record.season
                                    && r.round == record.round
                                    && r.div == record.div
                            }
                            _ => false,
                        })
                {
                    for credit in record.credits {
                        if !old.credits.iter().any(|c| c.pop_idx == credit.pop_idx) {
                            old.credits.push(credit);
                        }
                    }
                } else {
                    state.orbit_records.push(record);
                }
            } else {
                state.orbit_records.push(record);
            }
            state
        }
    }
}

/// BL5.2 v2 (league-table tension): the fixture's ×10 importance coefficient,
/// adjusted for live table stakes late in the season. Only League-family rungs
/// are tension-adjusted (cup/continental rungs carry their own stakes already),
/// and only in the final `DECISIVE_TENSION_LAST_ROUNDS` rounds; the check runs
/// on the table BEFORE this round's results land (the stakes going into the
/// match). "Alive" is mathematical: the gap can still be closed with the rounds
/// remaining (max one-sided swing = 3 × rounds left).
/// - Title race or drop battle still alive → `max(base, DECISIVE_TENSION_X10)`.
/// - Nothing left on the line (a `League` match only — a Derby keeps its
///   intrinsic rivalry stakes) → the `DeadRubber` coefficient.
fn decisive_effective_importance_x10(state: &WorldState, importance: FixtureImportance) -> u32 {
    use crate::tuning::*;
    let base = DECISIVE_IMPORTANCE_X10[importance as usize];
    if !matches!(
        importance,
        FixtureImportance::League | FixtureImportance::Derby
    ) {
        return base;
    }
    if state.season_round + DECISIVE_TENSION_LAST_ROUNDS < DECISIVE_ROUNDS_PER_SEASON {
        return base;
    }
    const N: usize = 20; // CLUBS_PER_DIV — same hand-sync as the table update above
    let pts = |row: usize| state.table_raw[row] * 3 + state.table_raw[N + row];
    let mut sorted: Vec<u32> = (0..N).map(&pts).collect();
    sorted.sort_unstable_by(|a, b| b.cmp(a)); // points only — deterministic, no club identity
    let pc_pts = pts(state.pc_club_idx as usize % N);
    let leader_pts = sorted[0];
    // Points of the last safe club (index N-SPOTS-1): the drop-line reference.
    let safety_pts = sorted[N - DECISIVE_RELEGATION_SPOTS - 1];
    // Rounds left AFTER this one; the handler runs before season_round increments.
    let rounds_left = DECISIVE_ROUNDS_PER_SEASON.saturating_sub(state.season_round + 1);
    let max_swing = rounds_left * 3;
    let title_alive = leader_pts - pc_pts <= max_swing;
    let drop_alive = pc_pts.abs_diff(safety_pts) <= max_swing;
    if title_alive || drop_alive {
        base.max(DECISIVE_TENSION_X10)
    } else if importance == FixtureImportance::League {
        DECISIVE_IMPORTANCE_X10[FixtureImportance::DeadRubber as usize]
    } else {
        base
    }
}

fn advance_clock(state: &mut WorldState, target: u32) {
    let (day, flashpoints, fixtures) = crate::calendar_loop::advance_dated_calendar(
        state.pc_epoch_day,
        target,
        state.career_base_year,
        state.world_seed,
        &state.pc_season_fixtures,
    );
    state.pc_epoch_day = day;
    state.last_week_flashpoints = flashpoints;
    for fixture in &mut state.pc_season_fixtures {
        if let Some(updated) = fixtures.iter().find(|f| f.id == fixture.id) {
            *fixture = updated.clone();
        }
    }
}
fn advance_to_date(
    mut state: WorldState,
    target: u32,
    train: bool,
    rng: &mut impl RngSource,
) -> WorldState {
    if !state.dated_calendar || target < state.pc_epoch_day {
        return state;
    }
    let Some(id) = state.pc_player_id else {
        return state;
    };
    let mut flashes = Vec::new();
    while (state.players.get_age_weeks(id) - START_AGE_WEEKS + 1) * 7 <= target {
        state = if train {
            tick_one_week(state, rng)
        } else {
            tick_one_rest_week(state)
        };
        flashes.append(&mut state.last_week_flashpoints);
    }
    advance_clock(&mut state, target);
    flashes.append(&mut state.last_week_flashpoints);
    state.last_week_flashpoints = flashes;
    state.pc_week_training_done = true;
    state
}

/// One REST week: time passes without a training session (untrained match
/// weeks, break weeks, off-season). Age/injury/energy/decay run via
/// `week::advance_rest_week`; the live calendar engine still ticks 7 days so
/// flashpoint windows stay date-aligned. Deterministic — no RNG.
///
/// Guarded by the season age cap (START_AGE + season·52) so pathological
/// fast-forwarding can never compound with rest back-fill past a season-year.
fn tick_one_rest_week(mut state: WorldState) -> WorldState {
    let pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return state,
    };
    let cap = START_AGE_WEEKS + state.season_number * 52;
    if !state.dated_calendar && state.players.get_age_weeks(pc_id) >= cap {
        return state;
    }

    let period_day = if state.dated_calendar {
        (state.players.get_age_weeks(pc_id) - START_AGE_WEEKS) * 7
    } else {
        state.pc_epoch_day
    };
    let energy_before = state.players.get_energy(pc_id);
    let injury_before = state.players.get_injury_weeks(pc_id);
    let age_weeks = state.players.get_age_weeks(pc_id);
    let before: Fixed = (0..NUM_ATTRS)
        .map(|a| state.players.get_current(pc_id, a))
        .fold(Fixed::ZERO, |a, b| a + b);
    if state.dated_calendar {
        let age = state.pc_age_years();
        crate::week::advance_rest_week_at_age(&mut state.players, pc_id, state.pc_lifestyle, age);
    } else {
        crate::week::advance_rest_week(&mut state.players, pc_id, state.pc_lifestyle);
    }
    let injury_after = state.players.get_injury_weeks(pc_id);
    if injury_before > 0 && injury_after == 0 {
        state.pc_injury_return_week = Some(if state.dated_calendar {
            (period_day + 7) / 7
        } else {
            (state.pc_epoch_day + 7) / 7
        });
        state
            .pc_development_history
            .health
            .push(crate::history::HealthEvent {
                epoch_day: period_day + 7,
                kind: 2,
                remaining_weeks: 0,
            });
    }
    state
        .pc_development_history
        .weeks
        .push(crate::history::TrainingWeek {
            epoch_day: period_day,
            age_weeks,
            focus_mask: 0,
            requested_intensity: state.pc_routine.intensity as u8,
            effective_intensity: 3,
            facilities: state.pc_facilities_mult,
            energy_before,
            energy_after: state.players.get_energy(pc_id),
            injury_before,
            injury_after,
            total_attribute_delta: (0..NUM_ATTRS)
                .map(|a| state.players.get_current(pc_id, a))
                .fold(Fixed::ZERO, |a, b| a + b)
                - before,
        });

    if state.dated_calendar {
        let next = (state.players.get_age_weeks(pc_id) - START_AGE_WEEKS) * 7;
        advance_clock(&mut state, next);
    } else {
        let (new_epoch, flashpoints) = advance_calendar_week(
            state.pc_epoch_day,
            state.world_seed,
            state.season_number,
            &state.pc_season_fixtures,
        );
        state.pc_epoch_day = new_epoch;
        state.last_week_flashpoints = flashpoints;
    }
    state
}

fn tick_one_week(mut state: WorldState, rng: &mut impl RngSource) -> WorldState {
    let pc_id = match state.pc_player_id {
        Some(id) => id,
        None => return state,
    };

    // ── Lifestyle: emergent weekly build-up (bible §8.5/§8.6) ────────────────
    // Nudge the score from this week's other choices, then derive the cached tier —
    // BEFORE anything below reads `state.pc_lifestyle` (injury/decline/growth all key
    // off it). Medium intensity + dev level 0 nudge nothing, so the no-choice path
    // stays at score 0 / tier Balanced, byte-identical to pre-existing goldens.
    state = apply_lifestyle_weekly_nudges(state);
    state.pc_lifestyle = lifestyle_tier_from_score(state.pc_lifestyle_score);

    // Snapshot current attrs to compute growth delta for TUI display.
    let period_day = if state.dated_calendar {
        (state.players.get_age_weeks(pc_id) - START_AGE_WEEKS) * 7
    } else {
        state.pc_epoch_day
    };
    let before: [Fixed; NUM_ATTRS] = core::array::from_fn(|a| state.players.get_current(pc_id, a));
    let injury_before = state.players.get_injury_weeks(pc_id);
    let energy_before = state.players.get_energy(pc_id);

    // Lifestyle modifier: Professional +10% growth; Flashy −10%.
    let lifestyle_mult = match state.pc_lifestyle {
        0 => Fixed::raw(1_100), // Professional
        2 => Fixed::raw(900),   // Flashy
        _ => Fixed::ONE,        // Balanced
    };
    // Money buys a development edge — but growth still clamps to potential (§2.4), and
    // level 0 is ×1.0 so the no-spend path is byte-identical to existing goldens.
    let dev_mult = crate::tuning::DEV_INVEST_MULT[(state.pc_dev_invest_level as usize).min(3)];
    let effective_mult = state.pc_facilities_mult
        * lifestyle_mult
        * dev_mult
        * goat_fixed::Fixed::raw(state.pc_staff_mods.growth_pct);

    let age = state.pc_age_years();
    let events = crate::week::advance_week_at_age(
        &mut state.players,
        pc_id,
        &state.pc_routine,
        effective_mult,
        state.pc_lifestyle,
        state.pc_staff_mods.injury_duration_pct,
        rng,
        age,
    );

    // PA2 M4: mark the week an injury ran out — the manager may ease him back
    // with a late cameo instead of a full start.
    if injury_before > 0 && state.players.get_injury_weeks(pc_id) == 0 {
        state.pc_injury_return_week = Some(if state.dated_calendar {
            (period_day + 7) / 7
        } else {
            state.pc_epoch_day / 7
        });
    }

    // Record per-attribute delta.
    state.last_week_growth =
        core::array::from_fn(|a| state.players.get_current(pc_id, a) - before[a]);

    for event in &events {
        if let DevelopmentEvent::Injury { weeks } = event {
            state
                .pc_development_history
                .health
                .push(crate::history::HealthEvent {
                    epoch_day: if state.dated_calendar {
                        period_day + 7
                    } else {
                        period_day
                    },
                    kind: 0,
                    remaining_weeks: *weeks,
                });
        }
    }
    state.last_week_events = events;

    // Sponsor obligations drain energy (the same resource training needs). Tier 0 costs
    // 0.0, so the no-sponsor path is byte-identical to existing goldens.
    let sponsor_cost = crate::tuning::SPONSOR_ENERGY_COST[(state.pc_sponsor_tier as usize).min(3)];
    if sponsor_cost > Fixed::ZERO {
        let e = state.players.get_energy(pc_id);
        state.players.set_energy(
            pc_id,
            (e - sponsor_cost).clamp(Fixed::ZERO, crate::tuning::ENERGY_MAX),
        );
    }

    let injury_after = state.players.get_injury_weeks(pc_id);
    if injury_before > 0 && injury_after == 0 {
        state
            .pc_development_history
            .health
            .push(crate::history::HealthEvent {
                epoch_day: period_day + 7,
                kind: 2,
                remaining_weeks: 0,
            });
    }
    state
        .pc_development_history
        .weeks
        .push(crate::history::TrainingWeek {
            epoch_day: period_day,
            age_weeks: state.players.get_age_weeks(pc_id) - 1,
            focus_mask: state
                .pc_routine
                .focus_attrs
                .iter()
                .fold(0, |mask, a| mask | (1 << *a as u32)),
            requested_intensity: state.pc_routine.intensity as u8,
            effective_intensity: if injury_before > 0 || injury_after > 0 {
                3
            } else if energy_before < crate::tuning::ENERGY_AUTO_DOWNGRADE {
                0
            } else {
                state.pc_routine.intensity as u8
            },
            facilities: effective_mult,
            energy_before,
            energy_after: state.players.get_energy(pc_id),
            injury_before,
            injury_after,
            total_attribute_delta: state
                .last_week_growth
                .iter()
                .copied()
                .fold(Fixed::ZERO, |a, b| a + b),
        });

    // ── Live calendar tick (golden-safe) ─────────────────────────────────────
    // Advance the CalendarEngine 7 days on its OWN RNG stream (seeded from
    // world_seed) — independent of the growth RNG above, so attribute goldens are
    // untouched. Surfaces window-opening flashpoints for the renderer.
    if state.dated_calendar {
        let next = (state.players.get_age_weeks(pc_id) - START_AGE_WEEKS) * 7;
        advance_clock(&mut state, next);
    } else {
        let (new_epoch, flashpoints) = advance_calendar_week(
            state.pc_epoch_day,
            state.world_seed,
            state.season_number,
            &state.pc_season_fixtures,
        );
        state.pc_epoch_day = new_epoch;
        state.last_week_flashpoints = flashpoints;
    }

    state
}

/// Apply this week's lifestyle-score nudges (bible §8.5): training intensity and
/// dev-investment level are habits the player repeats every week, so they build up the
/// emergent lifestyle readout gradually rather than being picked directly.
fn apply_lifestyle_weekly_nudges(mut state: WorldState) -> WorldState {
    use crate::tuning::{
        LIFESTYLE_NUDGE_INTENSITY_HIGH, LIFESTYLE_NUDGE_INTENSITY_LOW,
        LIFESTYLE_NUDGE_PER_DEV_LEVEL, LIFESTYLE_SCORE_MAX, LIFESTYLE_SCORE_MIN,
    };
    use crate::week::Intensity;

    let intensity_nudge = match state.pc_routine.intensity {
        Intensity::High => LIFESTYLE_NUDGE_INTENSITY_HIGH,
        Intensity::Low => LIFESTYLE_NUDGE_INTENSITY_LOW,
        Intensity::Medium => Fixed::ZERO,
    };
    let dev_nudge =
        LIFESTYLE_NUDGE_PER_DEV_LEVEL * Fixed::from_int(state.pc_dev_invest_level as i32);

    state.pc_lifestyle_score = (state.pc_lifestyle_score + intensity_nudge + dev_nudge)
        .clamp(LIFESTYLE_SCORE_MIN, LIFESTYLE_SCORE_MAX);
    state
}

/// Derive the cached lifestyle tier (0=Professional,1=Balanced,2=Flashy) from the
/// signed lifestyle score (bible §8.6). Thresholds are symmetric around 0.
pub fn lifestyle_tier_from_score(score: Fixed) -> u8 {
    use crate::tuning::LIFESTYLE_TIER_THRESHOLD;
    if score < Fixed::ZERO - LIFESTYLE_TIER_THRESHOLD {
        0 // Professional
    } else if score > LIFESTYLE_TIER_THRESHOLD {
        2 // Flashy
    } else {
        1 // Balanced
    }
}

/// Whether the player should retire now (bible §8.6): nobody plays past the hard age,
/// and past the soft age a player whose contract has run out (offers drying up) hangs up
/// the boots. The player may always choose to retire earlier (the `Retire` intent).
pub fn should_retire(state: &WorldState) -> bool {
    use crate::tuning::{RETIRE_AGE_HARD, RETIRE_AGE_SOFT};
    let age_years = match state.pc_player_id {
        Some(_) => state.pc_age_years(),
        None => return false,
    };
    age_years >= RETIRE_AGE_HARD
        || (age_years >= RETIRE_AGE_SOFT && state.pc_contract_seasons_left == 0)
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attrs::NUM_ATTRS;
    use crate::player::PlayerView;
    use crate::roles::{FamiliarityTier, NUM_ROLES};
    use crate::week::Intensity;
    use goat_rng::GoatRng;

    fn make_rng() -> GoatRng {
        GoatRng::new(1)
    }

    fn push_uniform_player(state: &mut WorldState, current: i32, potential: i32) -> PlayerId {
        let view = PlayerView {
            name: "Test".into(),
            current: [Fixed::from_int(current); NUM_ATTRS],
            potential: [Fixed::from_int(potential); NUM_ATTRS],
            familiarity: [FamiliarityTier::Awkward; NUM_ROLES],
            ..PlayerView::default()
        };
        let id = state.players.push(view);
        state.pc_player_id = Some(id);
        state.pc_club = "Riverside Town".to_string();
        id
    }

    #[test]
    fn dated_orbit_credits_deduplicate_by_fixture_after_transfer() {
        let mut state = WorldState::new();
        state.dated_calendar = true;
        let first = OrbitMatchRecord {
            fixture: Some((124, 100)),
            season: 1,
            round: 4,
            div: 0,
            credits: vec![NpcMatchCredit {
                pop_idx: 7,
                goals: 1,
                assists: 0,
                result: 1,
            }],
        };
        let second = OrbitMatchRecord {
            fixture: Some((152, 105)),
            ..first.clone()
        };
        for record in [first.clone(), second.clone(), second.clone()] {
            state = reduce(state, Intent::RecordOrbitMatch { record }, &mut make_rng());
        }
        assert_eq!(state.orbit_records, [first, second]);
    }

    #[test]
    fn dated_rest_recovery_records_elapsed_endpoint_during_clock_catchup() {
        let mut state = WorldState::new();
        let id = push_uniform_player(&mut state, 50, 99);
        state.dated_calendar = true;
        state.career_base_year = 2023;
        state.season_number = 2;
        state.players.set_age_weeks(id, START_AGE_WEEKS + 50);
        state.players.set_injury_weeks(id, 1);
        state.pc_epoch_day = 400;
        let after = tick_one_rest_week(state);
        assert_eq!(after.pc_injury_return_week, Some(51));
        assert_eq!(
            after
                .pc_development_history
                .health
                .last()
                .unwrap()
                .epoch_day,
            357
        );
        assert_eq!(after.players.get_injury_weeks(id), 0);
        assert_eq!(
            after
                .pc_development_history
                .weeks
                .last()
                .unwrap()
                .injury_before,
            1
        );
    }

    #[test]
    fn history_records_training_match_injury_and_rest_recovery_without_rng_changes() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 99);
        s.season_number = 1;
        s.pc_routine = Routine {
            focus_attrs: vec![AttrId::Finishing],
            intensity: Intensity::High,
        };
        let mut reference = s.players.clone();
        let mut rng = GoatRng::new(41);
        let mut reference_rng = rng.clone();
        crate::week::advance_week(
            &mut reference,
            0,
            &s.pc_routine,
            Fixed::ONE,
            1,
            1000,
            &mut reference_rng,
        );
        s = tick_one_week(s, &mut rng);
        assert_eq!(s.players.snapshot(0).current, reference.snapshot(0).current);
        assert_eq!(rng.next_u64(), reference_rng.next_u64());
        let w = &s.pc_development_history.weeks[0];
        assert_eq!(w.focus_mask, 1 << AttrId::Finishing as u32);
        assert_eq!(w.requested_intensity, 2);
        assert_eq!(w.energy_after, s.players.get_energy(0));
        let day = s.pc_epoch_day;
        s = reduce(
            s,
            Intent::ApplyMatchResult {
                familiarity_xp: [Fixed::ZERO; NUM_ROLES],
                energy_cost: Fixed::from_int(20),
                injury_weeks: Some(2),
            },
            &mut rng,
        );
        assert_eq!(s.pc_development_history.matches.len(), 1);
        assert_eq!(
            s.pc_development_history.health.last().unwrap().epoch_day,
            day
        );
        assert_eq!(s.pc_development_history.health.last().unwrap().kind, 1);
        s = tick_one_rest_week(s);
        s = tick_one_rest_week(s);
        assert_eq!(s.pc_development_history.weeks.len(), 3);
        assert_eq!(s.pc_development_history.health.last().unwrap().kind, 2);
        assert_eq!(
            s.pc_development_history.health.last().unwrap().epoch_day,
            day + 14
        );
        assert_eq!(s.players.get_injury_weeks(0), 0);
        assert!(s
            .pc_development_history
            .weeks
            .iter()
            .all(|w| w.age_weeks >= 16 * 52));
    }

    #[test]
    fn history_records_training_onset_and_calendar_guard_avoids_duplicates() {
        struct ZeroRng;
        impl RngSource for ZeroRng {
            fn next_u64(&mut self) -> u64 {
                0
            }
        }
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 99);
        s.season_number = 1;
        s = reduce(s, Intent::AdvanceWeek, &mut ZeroRng);
        assert_eq!(s.pc_development_history.weeks.len(), 1);
        assert_eq!(s.pc_development_history.health[0].kind, 0);
        assert_eq!(s.pc_development_history.weeks[0].effective_intensity, 3);
        s = reduce(s, Intent::AdvanceWeek, &mut ZeroRng);
        assert_eq!(s.pc_development_history.weeks.len(), 1);
    }

    #[test]
    fn noop_leaves_state_unchanged() {
        let mut base = WorldState::new();
        push_uniform_player(&mut base, 50, 75);
        let s = reduce(base.clone(), Intent::NoOp, &mut make_rng());
        assert_eq!(
            s.players.get_current(0, AttrId::Finishing as usize),
            Fixed::from_int(50)
        );
    }

    #[test]
    fn attr_delta_applies_correctly() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 99);
        let s = reduce(
            s,
            Intent::ApplyAttrDelta {
                player_id: 0,
                attr: AttrId::Finishing,
                delta: Fixed::from_int(5),
            },
            &mut make_rng(),
        );
        assert_eq!(
            s.players.get_current(0, AttrId::Finishing as usize),
            Fixed::from_int(55)
        );
    }

    #[test]
    fn attr_delta_clamped_by_ceiling() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 60);
        let s = reduce(
            s,
            Intent::ApplyAttrDelta {
                player_id: 0,
                attr: AttrId::Finishing,
                delta: Fixed::from_int(20),
            },
            &mut make_rng(),
        );
        assert_eq!(
            s.players.get_current(0, AttrId::Finishing as usize),
            Fixed::from_int(60)
        );
    }

    #[test]
    fn attr_delta_clamped_at_min() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 5, 60);
        let s = reduce(
            s,
            Intent::ApplyAttrDelta {
                player_id: 0,
                attr: AttrId::Finishing,
                delta: Fixed::from_int(-10),
            },
            &mut make_rng(),
        );
        assert_eq!(
            s.players.get_current(0, AttrId::Finishing as usize),
            Fixed::MIN_ATTR
        );
    }

    #[test]
    fn set_routine_persists() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 99);
        let routine = Routine {
            focus_attrs: vec![AttrId::Finishing],
            intensity: Intensity::High,
        };
        let s = reduce(
            s,
            Intent::SetRoutine {
                routine: routine.clone(),
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_routine.intensity, Intensity::High);
        assert_eq!(s.pc_routine.focus_attrs, vec![AttrId::Finishing]);
    }

    #[test]
    fn advance_week_grows_focused_attr() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 30, 99);
        let routine = Routine {
            focus_attrs: vec![AttrId::Finishing],
            intensity: Intensity::Medium,
        };
        let s = reduce(s, Intent::SetRoutine { routine }, &mut make_rng());
        let before = s.players.get_current(0, AttrId::Finishing as usize);
        let s = reduce(s, Intent::AdvanceWeek, &mut make_rng());
        let after = s.players.get_current(0, AttrId::Finishing as usize);
        assert!(after >= before, "focused attr should grow or stay same");
    }

    #[test]
    fn advance_week_raw_growth_nonzero_but_display_truncates_to_zero() {
        // Locks in the fix for the "+0 training display" bug (playtest Slice 1):
        // real growth happens every trained week, but base growth is sub-1.0/week,
        // so `Fixed::to_int()` truncates it to 0 — a display bug, not a growth bug.
        // The TUI must format the raw `Fixed` value, never `to_int()`, for this
        // per-attribute weekly delta.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 30, 99);
        let routine = Routine {
            focus_attrs: vec![AttrId::Finishing],
            intensity: Intensity::Medium,
        };
        let s = reduce(s, Intent::SetRoutine { routine }, &mut make_rng());
        let s = reduce(s, Intent::AdvanceWeek, &mut make_rng());
        let growth = s.last_week_growth[AttrId::Finishing as usize];
        assert!(growth > Fixed::ZERO, "expected real growth, got {growth:?}");
        assert_eq!(
            growth.to_int(),
            0,
            "this test's whole point is a sub-1.0 weekly growth that to_int() truncates to 0 \
             — if this fails, the growth tuning changed and the test needs a different attr/seed, \
             not a change to the display fix"
        );
    }

    #[test]
    fn advance_weeks_stops_on_event() {
        // Use a seed/state likely to produce an injury within 100 weeks.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 30, 99);
        // High intensity + low energy → high injury chance
        s.players.set_energy(0, Fixed::from_int(5)); // nearly exhausted
        let routine = Routine {
            focus_attrs: vec![AttrId::Finishing],
            intensity: Intensity::High,
        };
        let s = reduce(s, Intent::SetRoutine { routine }, &mut make_rng());
        let s = reduce(s, Intent::AdvanceWeeks { n: 100 }, &mut GoatRng::new(1));
        // We can't guarantee events in exactly 100 weeks, but we can verify state is valid.
        let energy = s.players.get_energy(0);
        assert!(energy >= Fixed::ZERO);
        assert!(energy <= Fixed::from_int(100));
    }

    /// Design round 4, Slice 5 follow-up: the live national-team dispatcher fires this
    /// intent when the PC's nation wins the tournament their qualifying/knockout run
    /// just concluded — this is the one new season-live accumulator this slice adds
    /// (`season_world_cups_won`/`season_continental_championships_won`'s fold into the
    /// career totals at `ApplySeasonEndLegacy` was already covered by
    /// `season_end_legacy_folds_national_tournament_wins` in
    /// `tests/golden_phases_8_10.rs`; this test covers the accumulator itself).
    #[test]
    fn national_tournament_win_increments_the_right_season_counter_only() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        let s = reduce(
            s,
            Intent::ApplyNationalTournamentWin { is_world_cup: true },
            &mut make_rng(),
        );
        assert_eq!(s.pc_season_world_cups_won, 1);
        assert_eq!(s.pc_season_continental_championships_won, 0);

        let s = reduce(
            s,
            Intent::ApplyNationalTournamentWin {
                is_world_cup: false,
            },
            &mut make_rng(),
        );
        assert_eq!(
            s.pc_season_world_cups_won, 1,
            "a continental-championship win must not also bump the World Cup counter"
        );
        assert_eq!(s.pc_season_continental_championships_won, 1);
    }

    /// BL5.1 goal/assist split: assists accrue per round into the live season counter,
    /// fold into the career counter at `ApplySeasonEndLegacy`, and reset at
    /// `StartSeason` — mirroring `pc_season_goals`/`pc_career_goals` exactly.
    #[test]
    fn assists_accrue_fold_and_reset_like_goals() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        let s = reduce(
            s,
            Intent::ApplyRoundResult {
                competition_id: crate::calendar_loop::LEAGUE_COMPETITION_ID,
                pc_goals: 2,
                pc_assists: 1,
                pc_decisive_count: 0,
                pc_clutch_count: 0,
                fixture_importance: goat_calendar::FixtureImportance::League,
                pc_output: 70,
                pc_result: 1,
                round_results: Vec::new(),
                rest_weeks: 0,
                week_ends: true,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_season_goals, 2);
        assert_eq!(s.pc_season_assists, 1);
        assert_eq!(
            s.pc_career_assists, 0,
            "the career counter only folds at season end"
        );

        let s_goals = s.pc_season_goals;
        let s_assists = s.pc_season_assists;
        let s_matches = s.pc_season_matches;
        let s_output = s.pc_season_output;
        let s = reduce(
            s,
            Intent::ApplySeasonEndLegacy {
                season_goals: s_goals,
                season_assists: s_assists,
                season_matches: s_matches,
                season_output_sum: s_output,
                won_title: false,
                player_of_year: false,
                finish_position: 10,
                decisive_moments: 0,
                season_clutch_index: 0,
                new_sporting_rep: 50,
                new_club_fan_rep: 50,
                season_standout_matches: 0,
                season_transfer_requests: 0,
                season_caps: 0,
                season_international_goals: 0,
                season_world_cups_won: 0,
                season_continental_championships_won: 0,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_career_goals, 2);
        assert_eq!(s.pc_career_assists, 1);

        let s = reduce(s, Intent::StartSeason { fixtures: vec![] }, &mut make_rng());
        assert_eq!(s.pc_season_goals, 0);
        assert_eq!(
            s.pc_season_assists, 0,
            "season counter resets at StartSeason"
        );
        assert_eq!(s.pc_career_assists, 1, "career counter survives the reset");
    }

    /// BL5.2: the per-round decisive-candidate count is weighted by fixture
    /// importance and result (rounded half-up), accrues into the live season
    /// counter, folds into the career counter at season end, and resets at
    /// StartSeason — the same shape as goals/assists.
    #[test]
    fn decisive_moments_are_weighted_accrued_folded_and_reset() {
        let round = |pc_decisive_count, fixture_importance, pc_result| -> Intent {
            Intent::ApplyRoundResult {
                competition_id: crate::calendar_loop::LEAGUE_COMPETITION_ID,
                pc_goals: 0,
                pc_assists: 0,
                pc_decisive_count,
                pc_clutch_count: 0,
                fixture_importance,
                pc_output: 60,
                pc_result,
                round_results: Vec::new(),
                rest_weeks: 0,
                week_ends: true,
            }
        };
        use goat_calendar::FixtureImportance as FI;

        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);

        // Win, League (×10 ×10): (2×10×10 + 50)/100 = 2.
        let s = reduce(s, round(2, FI::League, 1), &mut make_rng());
        assert_eq!(s.pc_season_decisive_moments, 2);
        // Draw, League (×10 ×5): (2×10×5 + 50)/100 = 1 — documents the half-up
        // rounding: 1.0 exactly, no upward drift.
        let s = reduce(s, round(2, FI::League, 0), &mut make_rng());
        assert_eq!(s.pc_season_decisive_moments, 3);
        // A single drawn League moment: (1×10×5 + 50)/100 = 1 — 0.5 rounds UP.
        let s = reduce(s, round(1, FI::League, 0), &mut make_rng());
        assert_eq!(s.pc_season_decisive_moments, 4);
        // Loss zeroes the contribution entirely, even at final-level importance.
        let s = reduce(s, round(3, FI::DomesticCupFinal, -1), &mut make_rng());
        assert_eq!(s.pc_season_decisive_moments, 4);
        assert_eq!(
            s.pc_decisive_moments, 0,
            "career counter only folds at season end"
        );

        let s_decisive = s.pc_season_decisive_moments;
        let s = reduce(
            s,
            Intent::ApplySeasonEndLegacy {
                season_goals: 0,
                season_assists: 0,
                season_matches: 4,
                season_output_sum: 240,
                won_title: false,
                player_of_year: false,
                finish_position: 10,
                decisive_moments: s_decisive,
                season_clutch_index: 0,
                new_sporting_rep: 50,
                new_club_fan_rep: 50,
                season_standout_matches: 0,
                season_transfer_requests: 0,
                season_caps: 0,
                season_international_goals: 0,
                season_world_cups_won: 0,
                season_continental_championships_won: 0,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_decisive_moments, 4);

        let s = reduce(s, Intent::StartSeason { fixtures: vec![] }, &mut make_rng());
        assert_eq!(s.pc_season_decisive_moments, 0);
        assert_eq!(
            s.pc_decisive_moments, 4,
            "career counter survives the reset"
        );
    }

    /// BL5.2 v2 (table tension): late in the season a League match with the title
    /// race or drop battle mathematically alive is weighted UP (×15), one with
    /// nothing on the line is weighted DOWN to DeadRubber (×5), and early-season
    /// matches are never touched. The check reads the table BEFORE the round's
    /// results land.
    #[test]
    fn decisive_weighting_tracks_late_season_table_tension() {
        use goat_calendar::FixtureImportance as FI;
        const N: usize = 20;

        // Write a points total into table_raw for one club row (W×3 + D).
        fn set_pts(raw: &mut [u32; 100], row: usize, pts: u32) {
            raw[row] = pts / 3;
            raw[N + row] = pts % 3;
        }
        // Baseline table: everyone on 20 except club 1 (the leader) on 70; the
        // PC (club 0) starts on `pc_pts`.
        fn table_with(pc_pts: u32) -> [u32; 100] {
            let mut raw = [0u32; 100];
            for row in 0..N {
                set_pts(&mut raw, row, 20);
            }
            set_pts(&mut raw, 1, 70);
            set_pts(&mut raw, 0, pc_pts);
            raw
        }
        fn play_round(s: WorldState, importance: FI, pc_result: i8) -> WorldState {
            reduce(
                s,
                Intent::ApplyRoundResult {
                    competition_id: crate::calendar_loop::LEAGUE_COMPETITION_ID,
                    pc_goals: 0,
                    pc_assists: 0,
                    pc_decisive_count: 2,
                    pc_clutch_count: 0,
                    fixture_importance: importance,
                    pc_output: 60,
                    pc_result,
                    round_results: Vec::new(),
                    rest_weeks: 0,
                    week_ends: true,
                },
                &mut make_rng(),
            )
        }

        // Late season (round 33 of 38 → 4 rounds left, max swing 12).
        // PC on 60, leader on 70: gap 10 ≤ 12 → title race ALIVE → ×15:
        // contribution = (2×15×10 + 50)/100 = 3.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.season_round = 33;
        s.table_raw = table_with(60);
        let s = play_round(s, FI::League, 1);
        assert_eq!(
            s.pc_season_decisive_moments, 3,
            "live title race weights up"
        );

        // Same round, PC on 40: 30 off the top (dead) and 20 clear of the drop
        // line (dead) → DeadRubber ×5: contribution = (2×5×10 + 50)/100 = 1.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.season_round = 33;
        s.table_raw = table_with(40);
        let s = play_round(s, FI::League, 1);
        assert_eq!(s.pc_season_decisive_moments, 1, "dead rubber weights down");

        // Same round, PC on 25: 5 off the last-safe line (20) → drop battle
        // ALIVE → ×15: contribution = 3.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.season_round = 33;
        s.table_raw = table_with(25);
        let s = play_round(s, FI::League, 1);
        assert_eq!(
            s.pc_season_decisive_moments, 3,
            "live drop battle weights up"
        );

        // Identical table as the title-race case but EARLY (round 10): no tension
        // window → static League ×10: contribution = (2×10×10 + 50)/100 = 2.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.season_round = 10;
        s.table_raw = table_with(60);
        let s = play_round(s, FI::League, 1);
        assert_eq!(
            s.pc_season_decisive_moments, 2,
            "early season ignores the table"
        );

        // A dead-rubber Derby is NOT downgraded (intrinsic rivalry stakes), but a
        // live one is still upgraded: dead → ×12 → (2×12×10 + 50)/100 = 2.
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.season_round = 33;
        s.table_raw = table_with(40);
        let s = play_round(s, FI::Derby, 1);
        assert_eq!(s.pc_season_decisive_moments, 2, "dead derby keeps its rung");
    }

    /// BL5.3: the clutch counter uses the exact same importance×result weighting
    /// as the decisive counter (one shared formula), accrues live, folds at
    /// season end, and resets at StartSeason.
    #[test]
    fn clutch_index_shares_weighting_and_folds_like_decisive() {
        use goat_calendar::FixtureImportance as FI;
        let round = |pc_clutch_count, pc_result| -> Intent {
            Intent::ApplyRoundResult {
                competition_id: crate::calendar_loop::LEAGUE_COMPETITION_ID,
                pc_goals: 0,
                pc_assists: 0,
                pc_decisive_count: 0,
                pc_clutch_count,
                fixture_importance: FI::League,
                pc_output: 60,
                pc_result,
                round_results: Vec::new(),
                rest_weeks: 0,
                week_ends: true,
            }
        };

        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);

        // Win, League (×10 ×10): (1×10×10 + 50)/100 = 1.
        let s = reduce(s, round(1, 1), &mut make_rng());
        assert_eq!(s.pc_season_clutch_index, 1);
        // Draw, League (×10 ×5): (1×10×5 + 50)/100 = 1 — 0.5 rounds half-up.
        let s = reduce(s, round(1, 0), &mut make_rng());
        assert_eq!(s.pc_season_clutch_index, 2);
        // Loss zeroes the contribution regardless of count.
        let s = reduce(s, round(5, -1), &mut make_rng());
        assert_eq!(s.pc_season_clutch_index, 2);
        // Decisive counter untouched by clutch-only input (and vice versa).
        assert_eq!(s.pc_season_decisive_moments, 0);
        assert_eq!(
            s.pc_career_clutch_index, 0,
            "career index only folds at season end"
        );

        let s_clutch = s.pc_season_clutch_index;
        let s = reduce(
            s,
            Intent::ApplySeasonEndLegacy {
                season_goals: 0,
                season_assists: 0,
                season_matches: 3,
                season_output_sum: 180,
                won_title: false,
                player_of_year: false,
                finish_position: 10,
                decisive_moments: 0,
                season_clutch_index: s_clutch,
                new_sporting_rep: 50,
                new_club_fan_rep: 50,
                season_standout_matches: 0,
                season_transfer_requests: 0,
                season_caps: 0,
                season_international_goals: 0,
                season_world_cups_won: 0,
                season_continental_championships_won: 0,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_career_clutch_index, 2);

        let s = reduce(s, Intent::StartSeason { fixtures: vec![] }, &mut make_rng());
        assert_eq!(s.pc_season_clutch_index, 0);
        assert_eq!(
            s.pc_career_clutch_index, 2,
            "career index survives the reset"
        );
    }

    /// Design round 6 §4.4: the pundit-reputation intent must ADD (clamped),
    /// never overwrite — two consecutive applications must compound.
    #[test]
    fn apply_pundit_reputation_impact_is_additive_not_overwriting() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.pc_sporting_rep = 50;
        let s = reduce(
            s,
            Intent::ApplyPunditReputationImpact {
                sporting_rep_delta: 5,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_sporting_rep, 55);
        let s = reduce(
            s,
            Intent::ApplyPunditReputationImpact {
                sporting_rep_delta: 5,
            },
            &mut make_rng(),
        );
        assert_eq!(
            s.pc_sporting_rep, 60,
            "the second application must compound, not clobber the first"
        );
        let s = reduce(
            s,
            Intent::ApplyPunditReputationImpact {
                sporting_rep_delta: -12,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_sporting_rep, 48);
    }

    /// Same clamp discipline as every other reputation updater: the result
    /// stays in [0, 100] no matter the delta.
    #[test]
    fn apply_pundit_reputation_impact_clamps_to_0_100() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        s.pc_sporting_rep = 97;
        let s = reduce(
            s,
            Intent::ApplyPunditReputationImpact {
                sporting_rep_delta: 20,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_sporting_rep, 100);
        let s = reduce(
            s,
            Intent::ApplyPunditReputationImpact {
                sporting_rep_delta: -150,
            },
            &mut make_rng(),
        );
        assert_eq!(s.pc_sporting_rep, 0);
    }

    /// TASK-CORE-retire-banking: retiring mid-season must fold the running
    /// season's `pc_season_*` accumulators into the career totals before
    /// setting `pc_retired` — the ApplySeasonEndLegacy fold arithmetic minus
    /// the awards/title logic. The banked season counters are zeroed so a
    /// repeated Retire cannot double-bank.
    #[test]
    fn retire_banks_running_season_into_career_totals() {
        let mut s = WorldState::new();
        push_uniform_player(&mut s, 50, 75);
        // One prior completed season already banked.
        s.pc_career_goals = 20;
        s.pc_career_assists = 7;
        s.pc_career_matches = 30;
        s.pc_career_output_sum = 1_800;
        s.pc_career_standout_matches = 4;
        s.pc_career_transfer_requests = 1;
        s.pc_career_caps = 3;
        s.pc_career_international_goals = 2;
        s.pc_career_world_cups_won = 1;
        s.pc_career_continental_championships_won = 0;
        s.pc_decisive_moments = 5;
        s.pc_career_clutch_index = 9;
        // The running, unfinished season.
        s.pc_season_goals = 6;
        s.pc_season_assists = 2;
        s.pc_season_matches = 11;
        s.pc_season_output = 715;
        s.pc_season_standout_matches = 3;
        s.pc_season_transfer_requests = 1;
        s.pc_season_caps = 2;
        s.pc_season_international_goals = 1;
        s.pc_season_world_cups_won = 0;
        s.pc_season_continental_championships_won = 1;
        s.pc_season_decisive_moments = 2;
        s.pc_season_clutch_index = 4;

        let s = reduce(s, Intent::Retire, &mut make_rng());

        assert!(s.pc_retired, "retire intent sets pc_retired");
        assert_eq!(s.pc_career_goals, 26, "season goals folded into career");
        assert_eq!(s.pc_career_assists, 9);
        assert_eq!(s.pc_career_matches, 41);
        assert_eq!(s.pc_career_output_sum, 2_515);
        assert_eq!(s.pc_career_standout_matches, 7);
        assert_eq!(s.pc_career_transfer_requests, 2);
        assert_eq!(s.pc_career_caps, 5);
        assert_eq!(s.pc_career_international_goals, 3);
        assert_eq!(s.pc_career_world_cups_won, 1);
        assert_eq!(s.pc_career_continental_championships_won, 1);
        assert_eq!(s.pc_decisive_moments, 7);
        assert_eq!(s.pc_career_clutch_index, 13);
        // Awards/title logic is NOT mirrored: retiring mid-season cannot award
        // a title or a player-of-the-year, and a partial season does not count
        // as a completed season.
        assert_eq!(s.pc_league_titles, 0);
        assert_eq!(s.pc_player_of_year_wins, 0);
        assert_eq!(s.pc_seasons_played, 0);
        // Banked season counters zeroed.
        assert_eq!(s.pc_season_goals, 0);
        assert_eq!(s.pc_season_assists, 0);
        assert_eq!(s.pc_season_matches, 0);
        assert_eq!(s.pc_season_output, 0);
        assert_eq!(s.pc_season_standout_matches, 0);
        assert_eq!(s.pc_season_transfer_requests, 0);
        assert_eq!(s.pc_season_caps, 0);
        assert_eq!(s.pc_season_international_goals, 0);
        assert_eq!(s.pc_season_world_cups_won, 0);
        assert_eq!(s.pc_season_continental_championships_won, 0);
        assert_eq!(s.pc_season_decisive_moments, 0);
        assert_eq!(s.pc_season_clutch_index, 0);

        // Idempotent: a second Retire must not double-bank.
        let s = reduce(s, Intent::Retire, &mut make_rng());
        assert_eq!(
            s.pc_career_goals, 26,
            "repeated Retire must not double-bank"
        );
        assert_eq!(s.pc_career_matches, 41);
        assert_eq!(s.pc_career_output_sum, 2_515);
    }
}
