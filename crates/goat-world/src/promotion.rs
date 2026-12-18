//! Promotion & relegation between tiers (TASK-DESIGN-round2 A3), and — since Design round 5,
//! Slice 9 — the whole club-economy season-tick wiring (budgets, transfers, academy
//! investment, manager evaluation) that hooks into the same season boundary.
//!
//! Design: **replay-from-seed, zero new persisted state** (A3.1's recommended fork) —
//! league membership for season N is derived by replaying promotion/relegation for
//! seasons 1..N from genesis-static membership, purely from `(world_seed, season)`, the
//! same "seed is the universe, recompute the rest" pattern `History` already uses. An
//! in-memory `ReplayCache` (below) avoids re-replaying from season 1 on every call within
//! a session by extending incrementally as `season_number` advances (A3.1 point 2).
//!
//! Round 5's economy fields break the "zero new persisted state" purity a little:
//! `Club.budget`/`Club.academy_boost` are genuinely path-dependent (accumulated income
//! minus wages/spend across seasons) and `WorldGenesis` is regenerated fresh from
//! `world_seed` on every load, so those two `Club` fields only ever hold their genesis
//! *starting* values (see their doc comments in `world.rs`) — the real numbers live in
//! `ReplayCache::club_budgets`/`academy_boosts` below, this cache's own in-memory mirror of
//! what `goat_core::state::WorldState::club_budgets`/`academy_boosts` persists at the save
//! boundary. `ManagerPool` is the same story: `ManagerPool::genesis` is a pure function of
//! `world_seed` (identity/bias only), but *who* manages *which* club, current form, and
//! fire/rehire history are path-dependent and persisted (`goat-save` v14) exactly like the
//! budget fields — `ReplayCache::managers` is this slice's in-memory mirror of that.

use crate::academy::{decay_academy_boost, run_academy_investment_pass};
use crate::batch_tick::batch_tick_season_with_match_points;
use crate::economy::open_transfer_window;
use crate::manager::{hire_replacement, should_fire, Manager, ManagerId, ManagerPool};
use crate::population::{apply_youth_intake, Population};
use crate::season::Table;
use crate::transfers::{run_transfer_pass_with_log, TransferLane, TransferLogEntry};
use crate::world::{ClubId, League, LeagueId, NationId, WorldGenesis, PROMO_RELEGATION_N};
use goat_rng::GoatRng;

/// The per-club outcome of a season boundary — deliberately not a `bool` (A3.2's
/// refinement): a typed enum leaves room for a later round to add variants (playoff
/// promotion, administrative relegation, ...) without rewriting every call site that
/// currently pattern-matches a bool into an if/else.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransitionType {
    DirectPromotion,
    DirectRelegation,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromoRelegationEvent {
    pub club: ClubId,
    pub season: u32,
    pub from_league: LeagueId,
    pub to_league: LeagueId,
    pub transition: TransitionType,
}

/// Apply one tier-boundary's swaps: bottom-N of `upper` drop, top-N of `lower` rise.
/// Shared body of `apply_season_end` (all nations, replay path) and
/// `apply_season_end_for_nation` (PC's nation only, live pipeline).
fn move_between_tiers(
    upper: &League,
    lower: &League,
    membership: &mut [Vec<ClubId>],
    season: u32,
    tables: &[Table],
    events: &mut Vec<PromoRelegationEvent>,
) {
    let upper_sorted = tables[upper.id].sorted();
    let lower_sorted = tables[lower.id].sorted();

    let relegated: Vec<ClubId> = upper_sorted
        .iter()
        .rev()
        .take(PROMO_RELEGATION_N)
        .map(|e| e.club_id)
        .collect();
    let promoted: Vec<ClubId> = lower_sorted
        .iter()
        .take(PROMO_RELEGATION_N)
        .map(|e| e.club_id)
        .collect();

    for &club in &relegated {
        membership[upper.id].retain(|&c| c != club);
        membership[lower.id].push(club);
        events.push(PromoRelegationEvent {
            club,
            season,
            from_league: upper.id,
            to_league: lower.id,
            transition: TransitionType::DirectRelegation,
        });
    }
    for &club in &promoted {
        membership[lower.id].retain(|&c| c != club);
        membership[upper.id].push(club);
        events.push(PromoRelegationEvent {
            club,
            season,
            from_league: lower.id,
            to_league: upper.id,
            transition: TransitionType::DirectPromotion,
        });
    }
}

/// Apply one season's promotion/relegation given that season's final tables (one `Table`
/// per league, indexed the same way as `world.leagues`). Mutates `membership` in place and
/// returns the ordered list of events. Top-`PROMO_RELEGATION_N` of a tier rise into the
/// tier above (within the same nation); bottom-N drop into the tier below. The top tier has
/// no promotion into it and the bottom tier has no relegation out of it — both are simply
/// no-ops at the pyramid's edges (only *adjacent*-tier pairs within a nation are visited).
pub fn apply_season_end(
    world: &WorldGenesis,
    membership: &mut [Vec<ClubId>],
    season: u32,
    tables: &[Table],
) -> Vec<PromoRelegationEvent> {
    let mut events = Vec::new();

    for nation in &world.nations {
        let mut nation_leagues: Vec<&League> = world
            .leagues
            .iter()
            .filter(|l| l.nation == nation.id)
            .collect();
        nation_leagues.sort_by_key(|l| l.tier as usize);

        for pair in nation_leagues.windows(2) {
            move_between_tiers(pair[0], pair[1], membership, season, tables, &mut events);
        }
    }

    events
}

/// PC-orbit variant (A3.3): apply promotion/relegation for ONE nation only. The live
/// season-end pipeline only has real (played) tables for the PC's own league and
/// batch-simmed tables for its two siblings; other nations' drift is the ReplayCache's
/// domain, not the live pipeline's. `tables` is indexed by `LeagueId` like
/// `apply_season_end`'s — only this nation's entries are ever read.
pub fn apply_season_end_for_nation(
    world: &WorldGenesis,
    membership: &mut [Vec<ClubId>],
    nation: NationId,
    season: u32,
    tables: &[Table],
) -> Vec<PromoRelegationEvent> {
    let mut events = Vec::new();
    let mut nation_leagues: Vec<&League> = world
        .leagues
        .iter()
        .filter(|l| l.nation == nation)
        .collect();
    nation_leagues.sort_by_key(|l| l.tier as usize);
    for pair in nation_leagues.windows(2) {
        move_between_tiers(pair[0], pair[1], membership, season, tables, &mut events);
    }
    events
}

/// Batch-sim one league's season table from static club strengths (A3.3) — the live
/// pipeline needs final tables for the two leagues ADJACENT to the PC's (whose own table
/// is played for real). Uses the same strength-only `sim_team_match` idiom the orbit
/// round-sim already uses for non-PC fixtures. Deterministic in
/// `(world_seed, season, league_id)` for a fixed membership.
pub fn sim_league_season(
    world: &WorldGenesis,
    league_id: LeagueId,
    clubs: &[ClubId],
    world_seed: u64,
    season: u32,
) -> Table {
    sim_league_season_with_scores(world, league_id, clubs, world_seed, season, &[])
}

/// Live promotion uses the same played outcomes as replay; missing fixtures stay light.
pub fn sim_league_season_with_scores(
    world: &WorldGenesis,
    league_id: LeagueId,
    clubs: &[ClubId],
    world_seed: u64,
    season: u32,
    scores: &[goat_core::deep::DeepFixtureResult],
) -> Table {
    sim_league_rounds(
        world,
        league_id,
        clubs,
        world_seed,
        season,
        crate::fixtures::ROUNDS_PER_SEASON,
        scores,
    )
}

fn sim_league_rounds(
    world: &WorldGenesis,
    league_id: LeagueId,
    clubs: &[ClubId],
    world_seed: u64,
    season: u32,
    rounds: usize,
    scores: &[goat_core::deep::DeepFixtureResult],
) -> Table {
    let scored = scores
        .iter()
        .filter(|r| r.season == season && r.league as usize == league_id)
        .map(|r| {
            (
                (r.round as usize, r.home as usize, r.away as usize),
                (r.home_goals, r.away_goals),
            )
        })
        .collect::<std::collections::BTreeMap<_, _>>();
    let mut table = Table::new(clubs);
    for round in 0..rounds.min(crate::fixtures::ROUNDS_PER_SEASON) {
        let mut rng = GoatRng::new(
            world_seed
                ^ ((season as u64) << 32)
                ^ ((league_id as u64) << 8)
                ^ (round as u64)
                ^ 0xBA44,
        );
        for f in crate::fixtures::round_fixtures(world_seed, season, league_id, clubs, round) {
            let (gf, ga) = crate::season::sim_team_match(
                world.clubs[f.home].strength,
                world.clubs[f.away].strength,
                &mut rng,
            );
            let (gf, ga) = scored
                .get(&(round, f.home, f.away))
                .copied()
                .unwrap_or((gf, ga));
            table.apply_result(f.home, f.away, gf, ga);
        }
    }
    table
}

/// The club list to treat as `league_id`'s CURRENT membership in the live pipeline:
/// the persisted promotion-advanced `membership` (3 leagues × 20 club ids, flattened
/// in tier order) when it covers this league's nation, else genesis-static.
/// The active nation comes first, followed by frozen pyramids from prior clubs.
/// Club IDs identify each archived nation without an additional save field.
pub fn effective_league_clubs(
    world: &WorldGenesis,
    nation: NationId,
    membership: &[u32],
    league_id: LeagueId,
) -> Vec<ClubId> {
    let league = &world.leagues[league_id];
    let per_league = crate::world::CLUBS_PER_DIV;
    let size = crate::world::TIERS_PER_NATION * per_league;
    let mut blocks = membership.chunks_exact(size);
    let active = blocks.next();
    let selected = if league.nation == nation {
        active
    } else {
        blocks.find(|block| {
            world.clubs.get(block[0] as usize).map(|c| c.nation) == Some(league.nation)
        })
    };
    if let Some(membership) = selected {
        let mut nation_leagues: Vec<&League> = world
            .leagues
            .iter()
            .filter(|l| l.nation == league.nation)
            .collect();
        nation_leagues.sort_by_key(|l| l.tier as usize);
        if let Some(slot) = nation_leagues.iter().position(|l| l.id == league_id) {
            return membership[slot * per_league..(slot + 1) * per_league]
                .iter()
                .map(|&c| c as ClubId)
                .collect();
        }
    }
    league.clubs.clone()
}

/// Resolve one nation's pyramid from the real final standings and two
/// simulated sibling divisions. Called before leaving a country, or by the
/// weekly opener for the destination. A domestic move uses only the latter.
pub fn advance_weekly_pyramid(
    world: &WorldGenesis,
    state: &mut goat_core::state::WorldState,
) -> Vec<PromoRelegationEvent> {
    let active = state.pc_div_idx as usize;
    let nation = world.leagues[active].nation;
    let pending = state.pending_played_division.take();
    let mut ids: Vec<_> = world
        .leagues
        .iter()
        .filter(|l| l.nation == nation)
        .map(|l| l.id)
        .collect();
    ids.sort_by_key(|&id| world.leagues[id].tier as usize);

    let mut membership = vec![Vec::new(); world.leagues.len()];
    let mut tables: Vec<_> = world.leagues.iter().map(|l| Table::new(&l.clubs)).collect();
    for &id in &ids {
        let clubs = effective_league_clubs(world, nation, &state.pc_nation_membership, id);
        tables[id] = match pending.as_deref() {
            Some(old) if old.division as usize == id => Table::from_raw(&old.table_raw, &clubs),
            _ if id == active => Table::from_raw(&state.table_raw, &clubs),
            _ => sim_league_season_with_scores(
                world,
                id,
                &clubs,
                state.world_seed,
                state.season_number,
                &state.deep_results,
            ),
        };
        membership[id] = clubs;
    }
    let events =
        apply_season_end_for_nation(world, &mut membership, nation, state.season_number, &tables);
    let club = state.pc_club_idx as usize;
    if let Some(&id) = ids.iter().find(|&&id| membership[id].contains(&club)) {
        state.pc_div_idx = id as u8;
    }
    let size = crate::world::TIERS_PER_NATION * crate::world::CLUBS_PER_DIV;
    let history = &mut state.pc_nation_membership;
    history.splice(
        ..size.min(history.len()),
        ids.iter()
            .flat_map(|&id| membership[id].iter().map(|&c| c as u32)),
    );
    events
}

/// Apply a weekly-career transfer using the same live league membership as
/// fixture and offer generation. Invalid destinations leave the career intact.
/// Dated competitions have a separate registration and fixture pipeline.
pub fn transfer_weekly_player(
    world: &WorldGenesis,
    state: goat_core::state::WorldState,
    target: ClubId,
    wage: i64,
    length: u32,
) -> goat_core::state::WorldState {
    use goat_core::state::{reduce, Intent};
    let from = state.pc_club_idx as usize;
    let old_league = state.pc_div_idx as usize;
    let (Some(club), Some(source), Some(league)) = (
        world.clubs.get(target),
        world.clubs.get(from),
        world.leagues.get(old_league),
    ) else {
        return state;
    };
    if target == from || length == 0 || wage < 0 {
        return state;
    }
    let destination = world
        .leagues
        .iter()
        .filter(|l| l.nation == club.nation)
        .find_map(|l| {
            let members =
                effective_league_clubs(world, league.nation, &state.pc_nation_membership, l.id);
            members.contains(&target).then_some((l.id, members))
        });
    let Some((division, members)) = destination else {
        return state;
    };
    let mut state = state;
    if state.can_start_next_weekly_season(crate::fixtures::ROUNDS_PER_SEASON as u32) {
        if state.pc_moved_this_window {
            return state;
        }
        if league.nation != club.nation {
            advance_weekly_pyramid(world, &mut state);
        } else if old_league != division {
            state.pending_played_division = Some(Box::new(goat_core::state::PlayedDivision {
                division: state.pc_div_idx,
                table_raw: state.table_raw,
            }));
        }
    }
    let mut next = reduce(
        state,
        Intent::ExecuteTransfer {
            to_club_idx: target as u16,
            to_div_idx: division as u8,
            new_wage: wage,
            new_length: length,
            new_club_name: club.name.clone(),
            facilities_mult: club.facilities_mult(),
            staff_mods: crate::staff::club_staff_mods(club.strength),
            fee_bonus: i64::from(source.strength) * 3,
        },
        &mut GoatRng::new(0),
    );
    if next.pc_club_idx as usize != target {
        return next;
    }
    if league.nation != club.nation && !next.pc_nation_membership.is_empty() {
        let size = crate::world::TIERS_PER_NATION * crate::world::CLUBS_PER_DIV;
        let history = &mut next.pc_nation_membership;
        if let Some(index) = history
            .chunks_exact(size)
            .position(|block| block.contains(&(target as u32)))
        {
            history.rotate_left(index * size);
        } else {
            let mut leagues: Vec<_> = world
                .leagues
                .iter()
                .filter(|l| l.nation == club.nation)
                .collect();
            leagues.sort_by_key(|l| l.tier as usize);
            history.splice(
                0..0,
                leagues
                    .iter()
                    .flat_map(|l| l.clubs.iter().map(|&id| id as u32)),
            );
        }
    }
    if old_league != division {
        // The old table is indexed by club position, not club ID. Reconstruct
        // completed rounds from recorded scores and the same fallback as season end.
        next.table_raw = sim_league_rounds(
            world,
            division,
            &members,
            next.world_seed,
            next.season_number,
            next.season_round as usize,
            &next.deep_results,
        )
        .to_raw();
    }
    next
}

/// Overlay a persisted promotion-advanced membership onto the world's leagues
/// in-place (the TUI's session-owned `WorldGenesis` variant of
/// `effective_league_clubs`): the nation's 3 leagues get their clubs replaced;
/// everything else stays genesis-static. No-op for an empty membership.
pub fn overlay_nation_membership(world: &mut WorldGenesis, nation: NationId, membership: &[u32]) {
    let per_league = crate::world::CLUBS_PER_DIV;
    if membership.len() < crate::world::TIERS_PER_NATION * per_league {
        return;
    }
    let mut nation_leagues: Vec<LeagueId> = world
        .leagues
        .iter()
        .filter(|l| l.nation == nation)
        .map(|l| l.id)
        .collect();
    nation_leagues.sort_by_key(|&id| world.leagues[id].tier as usize);
    for (slot, id) in nation_leagues.iter().enumerate() {
        world.leagues[*id].clubs = membership[slot * per_league..(slot + 1) * per_league]
            .iter()
            .map(|&c| c as ClubId)
            .collect();
    }
}

/// `club_id -> league_id` for the current membership — built once per season-tick (stable
/// for the whole tick; only `apply_season_end` at the very end moves clubs between
/// leagues) rather than linear-scanning `membership` per club, per window, per club-economy
/// slice's own `squads_by_club` idiom (`transfers.rs`, `batch_tick.rs`) for the same reason:
/// O(clubs) once beats O(clubs × leagues) repeated.
fn league_of_club(membership: &[Vec<ClubId>], num_clubs: usize) -> Vec<LeagueId> {
    let mut league_of = vec![0usize; num_clubs];
    for (league_id, clubs) in membership.iter().enumerate() {
        for &club_id in clubs {
            league_of[club_id] = league_id;
        }
    }
    league_of
}

/// `club_id -> Vec<population index>` for the whole population, one pass — this module's
/// own copy of the same tiny helper `batch_tick.rs`/`transfers.rs` each already keep
/// privately (no shared "squads by club" util exists in this crate yet, per those modules'
/// own doc comments).
fn squads_by_club(pop: &Population, num_clubs: usize) -> Vec<Vec<usize>> {
    let mut squads: Vec<Vec<usize>> = vec![Vec::new(); num_clubs];
    for idx in 0..pop.len() {
        squads[pop.club[idx] as usize].push(idx);
    }
    squads
}

/// One transfer window's budget top-up for every club (§9.1 step 1/3): income in, wages
/// out, off each club's *current* tier (looked up via `league_of`, not a genesis-static
/// one — a promoted club earns its new tier's income from the very next window). Squads
/// are rebuilt fresh each call since the prior window's transfer passes can have moved
/// players between clubs.
fn open_transfer_windows(
    world: &mut WorldGenesis,
    pop: &Population,
    league_of: &[LeagueId],
    elapsed_weeks: u32,
) {
    let squads = squads_by_club(pop, world.clubs.len());
    for club_id in 0..world.clubs.len() {
        let tier = world.leagues[league_of[club_id]].tier;
        open_transfer_window(
            &mut world.clubs[club_id],
            pop,
            &squads[club_id],
            tier,
            elapsed_weeks,
        );
    }
}

/// In-memory (never persisted as a whole) replay cache: holds league membership and the
/// events that produced it, as of the highest season fully resolved so far. Extending it
/// one season at a time (rather than replaying from season 1 every call) is what keeps
/// per-season cost bounded as a career gets long (A3.1 point 2's flagged perf concern).
///
/// Since Design round 5 (Slice 9), also holds every other piece of path-dependent
/// club-economy state a season-tick threads through: the population (career accumulators,
/// club assignments), club budgets/academy boosts (this cache's mirror of
/// `WorldState::club_budgets`/`academy_boosts`), and the manager pool (this cache's mirror
/// of `WorldState::managers`/`club_manager`/`free_agents`).
pub struct ReplayCache {
    world_seed: u64,
    market_events: u32,
    /// Highest season whose promotion/relegation has been resolved into `membership`.
    /// `0` means genesis-static membership (no season played yet).
    resolved_through: u32,
    ranking: Option<crate::ranking::RankingHistory>,
    membership: Vec<Vec<ClubId>>,
    /// Population reused across the whole replay — genesis identity/potential columns are
    /// pure functions of `world_seed`, so one `Population` serves the entire cache lifetime.
    pop: Population,
    /// Every club's running transfer/wage war-chest, £k, indexed by `ClubId` — the real,
    /// path-dependent value; `world.clubs[i].budget` only ever holds the genesis starting
    /// point outside of the brief window `advance_one_season` overlays this onto it (module
    /// doc). Seeded from that same starting point at `new()`; overridden by
    /// `overlay_persisted` when resuming a save.
    club_budgets: Vec<i64>,
    /// Every club's academy-boost lever, same "genesis starting point vs. real
    /// path-dependent value" story as `club_budgets`, indexed by `ClubId`.
    academy_boosts: Vec<u8>,
    /// Manager pool: identities are seed-derived (`ManagerPool::genesis`), but assignment,
    /// form, and fire/rehire history are path-dependent — this is the session's live
    /// mirror of `WorldState`'s persisted manager fields, same role `club_budgets` plays
    /// for `Club::budget`.
    managers: ManagerPool,
    /// Every transfer this cache's most recent `advance_one_season` call executed (both
    /// windows, both lanes), most recent call replacing the previous — telemetry/test
    /// observability, not consumed by the tick itself.
    last_transfers: Vec<TransferLogEntry>,
}

impl ReplayCache {
    pub fn new(world: &WorldGenesis, world_seed: u64) -> Self {
        Self {
            world_seed,
            market_events: 0,
            resolved_through: 0,
            ranking: None,
            membership: world.static_league_clubs(),
            pop: crate::population::genesis(world_seed, world),
            club_budgets: world.clubs.iter().map(|c| c.budget).collect(),
            academy_boosts: world.clubs.iter().map(|c| c.academy_boost).collect(),
            managers: ManagerPool::genesis(world_seed, world),
            last_transfers: Vec::new(),
        }
    }

    /// Frozen constant-exposure model (simulation versions 3–5).
    pub fn new_shared(world: &WorldGenesis, world_seed: u64) -> Self {
        let mut cache = Self::new(world, world_seed);
        cache.pop = crate::population::genesis_shared(world_seed, world);
        cache
    }

    /// Current model cache; derived population is regenerated, never added to saves.
    pub fn new_developed(world: &WorldGenesis, world_seed: u64) -> Self {
        let mut cache = Self::new(world, world_seed);
        cache.pop = crate::population::genesis_developed(world_seed, world);
        cache
    }

    pub fn new_lived(world: &WorldGenesis, world_seed: u64) -> Self {
        let mut cache = Self::new(world, world_seed);
        cache.pop = crate::population::genesis_lived(world_seed, world);
        cache
    }

    pub fn new_scheduled(world: &WorldGenesis, world_seed: u64) -> Self {
        let mut cache = Self::new(world, world_seed);
        cache.pop = crate::population::genesis_scheduled(world_seed, world);
        cache
    }
    pub fn new_dated(world: &WorldGenesis, world_seed: u64, base_year: u32) -> Self {
        let mut cache = Self::new(world, world_seed);
        cache.pop = crate::population::genesis_dated(world_seed, world, base_year);
        cache
    }
    /// Ranked deep replay adds derived continental history; old factories stay frozen.
    pub fn new_ranked(world: &WorldGenesis, seed: u64, base_year: u32) -> Self {
        let mut cache = Self::new_dated(world, seed, base_year);
        cache.ranking = Some(Default::default());
        cache
    }
    pub fn league_scores(&self, world: &WorldGenesis) -> Vec<crate::deep::LeagueScore> {
        self.ranking.as_ref().map_or_else(
            || crate::deep::initial_scores(world),
            |history| history.scores(world),
        )
    }
    pub fn ranking_history(&self) -> Option<&crate::ranking::RankingHistory> {
        self.ranking.as_ref()
    }
    pub(crate) fn override_coefficients(
        &mut self,
        years: &[goat_core::competitions::CoefficientYear],
    ) {
        if let Some(ranking) = &mut self.ranking {
            for year in years {
                ranking.replace_year(crate::ranking::AnnualCoefficient {
                    season: year.season,
                    points: year.points.clone(),
                    entrants: year.entrants.clone(),
                });
            }
        }
    }
    pub fn record_match_load(&mut self, load: goat_core::history::NpcMatchLoad) -> bool {
        self.pop.record_match_load(load)
    }

    /// Overlay path-dependent state loaded from an existing save
    /// (`WorldState::club_budgets`/`academy_boosts`/manager-pool fields) onto a
    /// freshly-`new()`-constructed cache, for resuming a career rather than starting one.
    /// Any argument left empty (an old/short save that predates that field, `goat-save`'s
    /// own `old_v11_save_without_club_budgets_defaults_to_empty`-style migration story)
    /// leaves this cache's genesis-derived default in place rather than clobbering it with
    /// nothing.
    pub fn overlay_persisted(
        &mut self,
        club_budgets: Vec<i64>,
        academy_boosts: Vec<u8>,
        managers: Vec<Manager>,
        club_manager: Vec<ManagerId>,
        free_agents: Vec<ManagerId>,
    ) {
        if !club_budgets.is_empty() {
            self.club_budgets = club_budgets;
        }
        if !academy_boosts.is_empty() {
            self.academy_boosts = academy_boosts;
        }
        if !managers.is_empty() {
            self.managers = ManagerPool {
                managers,
                club_manager,
                free_agents,
            };
        }
    }

    pub fn club_budgets(&self) -> &[i64] {
        &self.club_budgets
    }

    pub fn academy_boosts(&self) -> &[u8] {
        &self.academy_boosts
    }

    pub fn managers(&self) -> &ManagerPool {
        &self.managers
    }

    /// Canonical membership after the resolved season boundaries.
    pub fn membership(&self) -> &[Vec<ClubId>] {
        &self.membership
    }

    pub fn pop(&self) -> &Population {
        &self.pop
    }

    pub(crate) fn population_mut(&mut self) -> &mut Population {
        &mut self.pop
    }

    pub(crate) fn into_population(self) -> Population {
        self.pop
    }

    /// Every transfer the most recent `advance_one_season` call executed.
    pub fn last_transfers(&self) -> &[TransferLogEntry] {
        &self.last_transfers
    }

    /// League membership to use for `season` (i.e. as of the most recently resolved
    /// promotion/relegation *before* `season` kicks off). Extends the cache one season at a
    /// time until `season - 1` is resolved.
    pub fn membership_for_season(
        &mut self,
        world: &mut WorldGenesis,
        season: u32,
    ) -> &[Vec<ClubId>] {
        while self.resolved_through + 1 < season {
            self.advance_one_season(world);
        }
        &self.membership
    }

    /// Resolve one season end-to-end: promotion/relegation, and — since Design round 5,
    /// Slice 9 — the whole club-economy season tick (Doc A §9.1's ordering, this function's
    /// own construction, flagged for sign-off — see the task doc's "Decisions" §15):
    ///
    /// 1. Winter transfer window: budgets top up, then both buy-lanes run, then youth
    ///    investment — budgets must top up before any spending pass reads them.
    /// 2. The season's matches, capturing per-match points for manager form.
    /// 3. Summer transfer window: the same three passes again, off the post-match budget
    ///    state, so a club's summer spending reflects what its squad actually did this
    ///    season. Academy boost decays once, after both windows have had a chance to
    ///    reinvest.
    /// 4. Manager evaluation, once per season (not per-window) — after a full season of
    ///    form data, before next season's roster churn.
    /// 5. Existing round-3/round-2 machinery (youth intake, season-end promotion/
    ///    relegation), untouched.
    ///
    /// `world` gains `&mut` access it didn't need before this slice — budgets/academy_boost/
    /// tactical_identity all mutate now (module doc's "wider-than-usual ripple", propagated
    /// to every caller by this slice).
    pub fn advance_one_season(&mut self, world: &mut WorldGenesis) -> Vec<PromoRelegationEvent> {
        self.advance_one_season_with_orbit(world, &[])
    }

    /// Shared reconstruction of market, development and real orbit workload.
    pub fn advance_one_season_with_orbit(
        &mut self,
        world: &mut WorldGenesis,
        records: &[goat_core::state::OrbitMatchRecord],
    ) -> Vec<PromoRelegationEvent> {
        self.advance_one_season_with_deep(world, records, &[])
    }

    /// Preserve played deep scorelines through standings, title and promotion replay.
    pub fn advance_one_season_with_deep(
        &mut self,
        world: &mut WorldGenesis,
        records: &[goat_core::state::OrbitMatchRecord],
        scores: &[goat_core::deep::DeepFixtureResult],
    ) -> Vec<PromoRelegationEvent> {
        self.advance_scored_season(world, records, scores, None)
    }
    /// Dated continental scores replace the batch coefficient simulation.
    pub(crate) fn advance_one_season_with_dated(
        &mut self,
        world: &mut WorldGenesis,
        records: &[goat_core::state::OrbitMatchRecord],
        scores: &[goat_core::deep::DeepFixtureResult],
        calendar: &goat_core::competitions::CompetitionCalendar,
    ) -> Vec<PromoRelegationEvent> {
        let season = self.resolved_through + 1;
        let c = self.pop.calendar_for_replay().unwrap();
        self.advance_market(world, season, c.frame(season).end_day, Some(calendar));
        self.advance_scored_season(world, records, scores, Some(calendar))
    }
    fn advance_scored_season(
        &mut self,
        world: &mut WorldGenesis,
        records: &[goat_core::state::OrbitMatchRecord],
        scores: &[goat_core::deep::DeepFixtureResult],
        dated_calendar: Option<&goat_core::competitions::CompetitionCalendar>,
    ) -> Vec<PromoRelegationEvent> {
        let season = self.resolved_through + 1;
        let elapsed_weeks = self.pop.season_end_week(season);
        let apps_before = self.pop.career_apps.clone();
        if records.iter().any(|r| {
            r.season == season
                && (r.fixture.is_some() || r.round & goat_core::competitions::EXTRA_ROUND != 0)
        }) {
            let calendar = self
                .pop
                .calendar_for_replay()
                .expect("dated competition credits need chronology");
            let loads = (0..self.pop.len())
                .flat_map(|i| self.pop.observed_match_loads(i))
                .collect::<Vec<_>>();
            crate::orbit::apply_dated_records(
                &mut self.pop,
                self.world_seed,
                calendar,
                season,
                records,
                &loads,
            );
        } else {
            for record in records.iter().filter(|r| r.season == season) {
                crate::orbit::apply_orbit_record(&mut self.pop, record);
            }
        }

        let overlay = crate::orbit::season_overlay(records, season);

        // Overlay this cache's own path-dependent budget/academy state onto `world.clubs`
        // for the duration of this call (module doc: every existing Club-mutating function
        // in this round takes `&mut Club`, so this in/out overlay is the cheapest correct
        // fix, rather than rewriting five functions' signatures to thread bare `i64`/`u8`
        // refs through instead).
        for (i, club) in world.clubs.iter_mut().enumerate() {
            club.budget = self.club_budgets[i];
            club.academy_boost = self.academy_boosts[i];
        }

        let league_of = league_of_club(&self.membership, world.clubs.len());
        let mut transfers = Vec::new();

        // Legacy economy keeps its frozen annual ordering. Dated careers already
        // executed these operations through their chronological market cursor.
        if !self.pop.dated_rosters {
            // 1. Winter window: budgets top up, then both buy-lanes run, then youth investment.
            open_transfer_windows(world, &self.pop, &league_of, elapsed_weeks);
            transfers.extend(run_transfer_pass_with_log(
                &mut self.pop,
                world,
                self.world_seed,
                season,
                0,
                TransferLane::WeakestPosition,
            ));
            transfers.extend(run_transfer_pass_with_log(
                &mut self.pop,
                world,
                self.world_seed,
                season,
                0,
                TransferLane::GemHunt,
            ));
            run_academy_investment_pass(world); // Slice 6 §6.4's always-invest-the-cap policy
        }
        // 2. The season's matches — captures per-match points for manager form (Slice 8.1).
        let (_results, tables, match_points) =
            if let Some(cal) = dated_calendar.filter(|cal| cal.market_enabled) {
                crate::market::finish_dated_season(
                    &mut self.pop,
                    world,
                    &self.membership,
                    cal,
                    self.world_seed,
                    season,
                    records,
                )
            } else if overlay.is_some() || !scores.is_empty() {
                crate::batch_tick::batch_tick_season_deep_with_match_points(
                    &mut self.pop,
                    world,
                    &self.membership,
                    self.world_seed,
                    season,
                    elapsed_weeks,
                    overlay.as_ref(),
                    scores,
                )
            } else {
                batch_tick_season_with_match_points(
                    &mut self.pop,
                    world,
                    &self.membership,
                    self.world_seed,
                    season,
                    elapsed_weeks,
                )
            };
        if let Some(history) = &mut self.ranking {
            let year = dated_calendar
                .and_then(|cal| cal.coefficients.iter().find(|y| y.season == season))
                .map(|y| crate::ranking::AnnualCoefficient {
                    season: y.season,
                    points: y.points.clone(),
                    entrants: y.entrants.clone(),
                })
                .unwrap_or_else(|| {
                    crate::ranking::simulate_annual(world, &tables, self.world_seed, season)
                });
            assert!(history.record(year));
        }
        self.managers.record_match_points(&match_points);

        if !self.pop.dated_rosters {
            // 3. Summer window: same three passes again, off the post-season-matches budget
            // state.
            open_transfer_windows(world, &self.pop, &league_of, elapsed_weeks);
            transfers.extend(run_transfer_pass_with_log(
                &mut self.pop,
                world,
                self.world_seed,
                season,
                1,
                TransferLane::WeakestPosition,
            ));
            transfers.extend(run_transfer_pass_with_log(
                &mut self.pop,
                world,
                self.world_seed,
                season,
                1,
                TransferLane::GemHunt,
            ));
            run_academy_investment_pass(world);
        }
        for club in &mut world.clubs {
            decay_academy_boost(club); // once per season, after both windows (Slice 6.3)
        }
        if !self.pop.dated_rosters {
            self.last_transfers = transfers;
        }

        // 4. Manager evaluation — after a full season of form data, before next season's
        //    roster churn (round-3 Slice 4's youth intake) so a freshly-fired club's
        //    replacement manager is in place before intake reads `club.tactical_identity`
        //    at all (it doesn't today, but this ordering is future-proof against that
        //    changing).
        for club_id in 0..world.clubs.len() {
            let mgr_id = self.managers.club_manager[club_id];
            if should_fire(
                &self.managers.managers[mgr_id as usize],
                world.clubs[club_id].strength,
                season,
            ) {
                hire_replacement(
                    &mut self.managers,
                    &mut world.clubs[club_id],
                    club_id,
                    self.world_seed,
                    season,
                );
            }
        }

        for (idx, before) in apps_before.into_iter().enumerate() {
            let apps = self.pop.career_apps[idx].saturating_sub(before);
            let facilities = world.clubs[self.pop.club[idx] as usize].facilities_mult();
            self.pop
                .record_season_workload(idx, elapsed_weeks, apps, facilities);
        }

        // 5. Existing round-3/round-2 machinery, untouched.
        if !self.pop.dated_rosters {
            apply_youth_intake(&mut self.pop, world, self.world_seed, season);
        } // round-3 §4.6
        let events = apply_season_end(world, &mut self.membership, season, &tables);
        self.resolved_through = season;

        // Sync the mutated Club fields back into this cache's own persisted-shape mirror —
        // `WorldState::club_budgets`/`academy_boosts` round-trip *this*, not WorldGenesis's
        // dead-end genesis-only starting fields.
        for (i, club) in world.clubs.iter().enumerate() {
            self.club_budgets[i] = club.budget;
            self.academy_boosts[i] = club.academy_boost;
        }

        events
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::WorldGenesis;

    #[test]
    fn promotion_and_relegation_are_symmetric_counts() {
        let mut world = WorldGenesis::generate(5);
        let mut cache = ReplayCache::new(&world, 5);
        let events = cache.advance_one_season(&mut world);
        let promotions = events
            .iter()
            .filter(|e| e.transition == TransitionType::DirectPromotion)
            .count();
        let relegations = events
            .iter()
            .filter(|e| e.transition == TransitionType::DirectRelegation)
            .count();
        assert_eq!(
            promotions, relegations,
            "every promotion pairs with a relegation"
        );
        assert!(promotions > 0, "some tier boundary must have moved clubs");
    }

    #[test]
    fn top_tier_never_relegated_from_above_bottom_tier_never_promoted_from_below() {
        let mut world = WorldGenesis::generate(5);
        let mut cache = ReplayCache::new(&world, 5);
        let events = cache.advance_one_season(&mut world);
        for e in &events {
            let from = &world.leagues[e.from_league];
            let to = &world.leagues[e.to_league];
            assert_eq!(from.nation, to.nation, "transitions stay within a nation");
            assert_ne!(from.tier, to.tier);
        }
    }

    #[test]
    fn league_sizes_stay_uniform_after_transitions() {
        let mut world = WorldGenesis::generate(9);
        let mut cache = ReplayCache::new(&world, 9);
        cache.advance_one_season(&mut world);
        cache.advance_one_season(&mut world);
        let membership = cache.membership_for_season(&mut world, 3);
        for (id, clubs) in membership.iter().enumerate() {
            assert_eq!(
                clubs.len(),
                world.leagues[id].max_clubs as usize,
                "league {id} size must stay uniform after transitions"
            );
        }
    }

    #[test]
    fn replay_is_deterministic() {
        let mut world = WorldGenesis::generate(21);
        let mut a = ReplayCache::new(&world, 21);
        let mut b = ReplayCache::new(&world, 21);
        for _ in 0..3 {
            let ea = a.advance_one_season(&mut world);
            let eb = b.advance_one_season(&mut world);
            assert_eq!(ea, eb);
        }
    }

    #[test]
    fn idempotent_view_does_not_double_apply() {
        // Viewing the same season's resolution twice (without advancing) must be a no-op —
        // membership_for_season only replays up to `season - 1`, never re-applies a season
        // already resolved.
        let mut world = WorldGenesis::generate(13);
        let mut cache = ReplayCache::new(&world, 13);
        cache.advance_one_season(&mut world);
        let first = cache.membership_for_season(&mut world, 2).to_vec();
        let second = cache.membership_for_season(&mut world, 2).to_vec();
        assert_eq!(first, second);
    }

    // ── Slice 9 TDD anchors ──────────────────────────────────────────────────────

    #[test]
    fn full_season_tick_is_deterministic() {
        let world_seed = 555;
        let mut world_a = WorldGenesis::generate(world_seed);
        let mut world_b = WorldGenesis::generate(world_seed);
        let mut cache_a = ReplayCache::new(&world_a, world_seed);
        let mut cache_b = ReplayCache::new(&world_b, world_seed);

        cache_a.advance_one_season(&mut world_a);
        cache_b.advance_one_season(&mut world_b);

        assert_eq!(
            world_a.clubs, world_b.clubs,
            "budget/academy_boost/tactical_identity must be byte-identical across two \
             identical (world_seed, season) runs"
        );
        assert_eq!(cache_a.club_budgets(), cache_b.club_budgets());
        assert_eq!(cache_a.academy_boosts(), cache_b.academy_boosts());
        assert_eq!(
            cache_a.pop().club,
            cache_b.pop().club,
            "self.pop.club assignments must be byte-identical"
        );
        assert_eq!(
            cache_a.managers().club_manager,
            cache_b.managers().club_manager
        );
        assert_eq!(
            cache_a.managers().free_agents,
            cache_b.managers().free_agents
        );
        assert_eq!(cache_a.managers().managers, cache_b.managers().managers);
    }

    #[test]
    fn total_system_budget_change_equals_total_income_minus_total_wages() {
        // Verified against `advance_one_season`'s own sequencing (§9.1), calling the exact
        // same production functions in the exact same order on one live `(world, pop)`
        // pair, so intermediate checkpoints can be captured directly — the alternative
        // (predicting a shadow run's expected budgets up front) breaks the moment a
        // transfer moves a player between clubs, since that changes the *next* window's
        // wage bill via squad composition. The two transfer-pass checkpoints below are the
        // load-bearing assertions: they confirm fee conservation holds at the whole
        // (~1,200-club) population scale, not just the hand-built 3-club scenario
        // `transfers.rs`'s own `budget_conservation_across_a_transfer` already checks.
        let world_seed = 777;
        let season = 1u32;
        let elapsed_weeks = season * 52;
        let mut world = WorldGenesis::generate(world_seed);
        let mut pop = crate::population::genesis(world_seed, &world);
        let league_of = league_of_club(&world.static_league_clubs(), world.clubs.len());

        let sum_budget = |w: &WorldGenesis| w.clubs.iter().map(|c| c.budget).sum::<i64>();
        let before = sum_budget(&world);

        // Winter window.
        let before_winter_topup = sum_budget(&world);
        open_transfer_windows(&mut world, &pop, &league_of, elapsed_weeks);
        let after_winter_topup = sum_budget(&world);
        let winter_income_minus_wage = after_winter_topup - before_winter_topup;

        run_transfer_pass_with_log(
            &mut pop,
            &mut world,
            world_seed,
            season,
            0,
            TransferLane::WeakestPosition,
        );
        run_transfer_pass_with_log(
            &mut pop,
            &mut world,
            world_seed,
            season,
            0,
            TransferLane::GemHunt,
        );
        let after_winter_transfers = sum_budget(&world);
        assert_eq!(
            after_winter_transfers, after_winter_topup,
            "transfer fees must net to zero system-wide across the whole population \
             (winter window)"
        );

        run_academy_investment_pass(&mut world);
        let after_winter_academy = sum_budget(&world);
        let winter_academy_spend = after_winter_transfers - after_winter_academy;
        assert!(
            winter_academy_spend >= 0,
            "academy investment only ever spends"
        );

        // Summer window (the season's matches don't touch budget, so skipping them here
        // doesn't affect this invariant — this test is scoped to the economy bookkeeping,
        // not the full tick).
        let before_summer_topup = sum_budget(&world);
        open_transfer_windows(&mut world, &pop, &league_of, elapsed_weeks);
        let after_summer_topup = sum_budget(&world);
        let summer_income_minus_wage = after_summer_topup - before_summer_topup;

        run_transfer_pass_with_log(
            &mut pop,
            &mut world,
            world_seed,
            season,
            1,
            TransferLane::WeakestPosition,
        );
        run_transfer_pass_with_log(
            &mut pop,
            &mut world,
            world_seed,
            season,
            1,
            TransferLane::GemHunt,
        );
        let after_summer_transfers = sum_budget(&world);
        assert_eq!(
            after_summer_transfers, after_summer_topup,
            "transfer fees must net to zero system-wide across the whole population \
             (summer window)"
        );

        run_academy_investment_pass(&mut world);
        let after_summer_academy = sum_budget(&world);
        let summer_academy_spend = after_summer_transfers - after_summer_academy;
        assert!(
            summer_academy_spend >= 0,
            "academy investment only ever spends"
        );

        let total_delta = after_summer_academy - before;
        let expected = winter_income_minus_wage + summer_income_minus_wage
            - winter_academy_spend
            - summer_academy_spend;
        assert_eq!(
            total_delta, expected,
            "whole-season budget delta must equal total_income - total_wages - academy \
             spend; transfer fees net to zero and drop out of the equation"
        );
    }

    #[test]
    fn manager_firing_reflects_the_full_season_not_just_one_window() {
        // There is no mid-season fire path (step 4 runs exactly once, after both windows
        // and the season's matches) — confirmed structurally: every manager's
        // `matches_played` after one season-tick is bounded by one season's worth of
        // matches (`ROUNDS_PER_SEASON`), never a partial half-season snapshot evaluated
        // early, and at least one manager actually accrued match points this tick.
        let world_seed = 61;
        let mut world = WorldGenesis::generate(world_seed);
        let mut cache = ReplayCache::new(&world, world_seed);

        cache.advance_one_season(&mut world);

        for &mgr_id in &cache.managers().club_manager {
            let mgr = &cache.managers().managers[mgr_id as usize];
            assert!(
                mgr.matches_played as usize <= crate::fixtures::ROUNDS_PER_SEASON,
                "one season-tick must never record more than one season's worth of \
                 matches for a manager evaluated only once, at season end"
            );
        }
        assert!(
            cache
                .managers()
                .club_manager
                .iter()
                .any(|&id| cache.managers().managers[id as usize].matches_played > 0),
            "at least one manager must have recorded this season's match points"
        );
    }

    // ── Whole-round integration (Definition of done #5) ─────────────────────────────

    #[test]
    fn full_bl3_loop_fires_a_manager_wins_a_contested_auction_and_gem_hunts_an_outlier() {
        // A fixed seed played through several seasons, at the real ~1,200-club scale,
        // asserting every headline BL3 mechanic actually fires end-to-end (not just at
        // the unit level): a manager gets fired and replaced, at least one contested
        // auction pays above valuation, and at least one gem-hunt target is a round-3
        // outlier-style prospect (young, low current OVR, high-ceiling potential — the
        // exact shape `scouting.rs`'s own `gem_hunt_prefers_outlier_style_prospects` test
        // uses, since no stored boolean flags a player as "the outlier roll" after the
        // fact).
        const OUTLIER_STYLE_POTENTIAL: u8 = 85;
        const OUTLIER_STYLE_MAX_AGE: u32 = 23;

        let world_seed = 909_090;
        let mut world = WorldGenesis::generate(world_seed);
        let mut cache = ReplayCache::new(&world, world_seed);

        let mut any_fired = false;
        let mut any_contested_above_valuation = false;
        let mut any_gem_hunt_outlier = false;

        for _ in 0..6u32 {
            let managers_before = cache.managers().club_manager.clone();
            cache.advance_one_season(&mut world);

            if !any_fired {
                any_fired = managers_before
                    .iter()
                    .zip(cache.managers().club_manager.iter())
                    .any(|(before, after)| before != after);
            }

            for &(player_idx, _winner, _seller, fee, valuation, lane) in cache.last_transfers() {
                if fee > valuation {
                    any_contested_above_valuation = true;
                }
                if lane == TransferLane::GemHunt {
                    let potential = cache.pop().potential_ovr[player_idx];
                    let age = cache
                        .pop()
                        .age_years_at(player_idx, cache_elapsed_weeks(&cache));
                    if potential >= OUTLIER_STYLE_POTENTIAL && age <= OUTLIER_STYLE_MAX_AGE {
                        any_gem_hunt_outlier = true;
                    }
                }
            }

            if any_fired && any_contested_above_valuation && any_gem_hunt_outlier {
                break;
            }
        }

        assert!(
            any_fired,
            "expected at least one manager fired/replaced across several seasons at full scale"
        );
        assert!(
            any_contested_above_valuation,
            "expected at least one contested auction to resolve above valuation"
        );
        assert!(
            any_gem_hunt_outlier,
            "expected at least one gem-hunt target to be a round-3-outlier-style prospect"
        );
    }

    /// Test-only helper: the elapsed-weeks value `advance_one_season` used for the season
    /// it most recently resolved — needed above to evaluate a transferred player's age at
    /// (approximately) the time of the transfer, since `last_transfers` doesn't itself
    /// carry the season/window it happened in.
    fn cache_elapsed_weeks(cache: &ReplayCache) -> u32 {
        cache.resolved_through * 52
    }

    // ── A3.3 live-pipeline helpers ─────────────────────────────────────────────

    #[test]
    fn sim_league_season_is_deterministic_and_complete() {
        let world = WorldGenesis::generate(11);
        let clubs = world.leagues[0].clubs.clone();
        let a = sim_league_season(&world, 0, &clubs, 11, 1);
        let b = sim_league_season(&world, 0, &clubs, 11, 1);
        assert_eq!(
            a.to_raw(),
            b.to_raw(),
            "same inputs must give the same table"
        );
        for e in &a.entries {
            assert_eq!(
                e.played() as usize,
                crate::fixtures::ROUNDS_PER_SEASON,
                "every club must play every round"
            );
        }
    }

    #[test]
    fn weekly_table_replays_only_completed_deep_rounds() {
        let world = WorldGenesis::generate(11);
        let clubs = &world.leagues[0].clubs;
        let f = crate::fixtures::round_fixtures(11, 1, 0, clubs, 0)[0];
        let score = goat_core::deep::DeepFixtureResult {
            season: 1,
            league: 0,
            round: 0,
            epoch_day: 0,
            home: f.home as u32,
            away: f.away as u32,
            home_goals: 6, // More than the light simulation's five attempts.
            away_goals: 0,
        };
        let played = sim_league_rounds(&world, 0, clubs, 11, 1, 1, &[score]);
        assert!(played.entries.iter().all(|entry| entry.played() == 1));
        let home = played.entries.iter().find(|e| e.club_id == f.home).unwrap();
        assert_eq!((home.gf, home.ga), (6, 0));
    }

    #[test]
    fn apply_for_nation_only_touches_that_nation() {
        let world = WorldGenesis::generate(5);
        let nation = world.leagues[0].nation;
        // Tables: every league gets a batch-simmed table (any would do — the
        // point is the OTHER nations' membership must not move).
        let tables: Vec<Table> = world
            .leagues
            .iter()
            .map(|l| sim_league_season(&world, l.id, &l.clubs, 5, 1))
            .collect();
        let mut membership = world.static_league_clubs();
        let before_other: Vec<Vec<ClubId>> = membership
            .iter()
            .enumerate()
            .map(|(id, clubs)| (id, world.leagues[id].nation != nation, clubs.clone()))
            .filter(|(_, other, _)| *other)
            .map(|(_, _, clubs)| clubs)
            .collect();

        let events = apply_season_end_for_nation(&world, &mut membership, nation, 1, &tables);

        assert_eq!(
            events.len(),
            2 * PROMO_RELEGATION_N * 2,
            "two boundaries × {PROMO_RELEGATION_N} each way"
        );
        for e in &events {
            assert_eq!(
                world.leagues[e.from_league].nation, nation,
                "events must stay inside the nation"
            );
            assert_eq!(world.leagues[e.to_league].nation, nation);
        }
        let after_other: Vec<Vec<ClubId>> = membership
            .iter()
            .enumerate()
            .filter(|(id, _)| world.leagues[*id].nation != nation)
            .map(|(_, clubs)| clubs.clone())
            .collect();
        assert_eq!(before_other, after_other, "other nations must be untouched");
        // The nation's own leagues are all still full.
        for (id, clubs) in membership.iter().enumerate() {
            if world.leagues[id].nation == nation {
                assert_eq!(clubs.len(), crate::world::CLUBS_PER_DIV);
            }
        }
    }

    #[test]
    fn effective_and_overlay_membership_round_trip() {
        let mut world = WorldGenesis::generate(3);
        let nation = world.leagues[0].nation;
        let mut nation_leagues: Vec<LeagueId> = world
            .leagues
            .iter()
            .filter(|l| l.nation == nation)
            .map(|l| l.id)
            .collect();
        nation_leagues.sort_by_key(|&id| world.leagues[id].tier as usize);

        // Synthetic membership: swap the first clubs of the top two tiers.
        let mut flat: Vec<u32> = nation_leagues
            .iter()
            .flat_map(|&id| world.leagues[id].clubs.iter().map(|&c| c as u32))
            .collect();
        flat.swap(0, crate::world::CLUBS_PER_DIV);
        let promoted_club = flat[0] as usize; // tier-2's first club now heads the top tier

        // effective_ reads the overlaid list for the nation's leagues only.
        let top = nation_leagues[0];
        let via_fn = effective_league_clubs(&world, nation, &flat, top);
        assert_eq!(via_fn[0], promoted_club);
        let other_nation_league = (0..world.leagues.len())
            .find(|&id| world.leagues[id].nation != nation)
            .unwrap();
        assert_eq!(
            effective_league_clubs(&world, nation, &flat, other_nation_league),
            world.leagues[other_nation_league].clubs,
            "other nations always fall back to static"
        );

        // overlay_ writes the same list into the world itself.
        overlay_nation_membership(&mut world, nation, &flat);
        assert_eq!(world.leagues[top].clubs[0], promoted_club);

        // Empty membership is a no-op (pre-first-promotion / pre-v18 saves).
        overlay_nation_membership(&mut world, nation, &[]);
        assert_eq!(world.leagues[top].clubs[0], promoted_club);
    }
}

crate::checkpoint::fields!(ReplayCache {
    world_seed,
    market_events,
    resolved_through,
    ranking,
    membership,
    pop,
    club_budgets,
    academy_boosts,
    managers,
    last_transfers
});

impl ReplayCache {
    pub(crate) fn checkpoint_valid(
        &self,
        world: &WorldGenesis,
        seed: u64,
        season: u32,
        calendar: goat_core::chronology::Chronology,
    ) -> bool {
        let clubs = world.clubs.len();
        let managers = &self.managers;
        if self.world_seed != seed
            || self.resolved_through.checked_add(1) != Some(season)
            || self.membership.len() != world.leagues.len()
            || self.club_budgets.len() != clubs
            || self.academy_boosts.len() != clubs
            || self
                .academy_boosts
                .iter()
                .any(|&v| v > crate::world::ACADEMY_BOOST_MAX)
            || managers.club_manager.len() != clubs
            || managers.managers.len() != clubs + crate::manager::MANAGER_POOL_SIZE
            || !self.pop.checkpoint_valid(clubs, seed, calendar)
        {
            return false;
        }
        let mut seen = vec![false; clubs];
        for (league, members) in self.membership.iter().enumerate() {
            if members.len() != world.leagues[league].max_clubs as usize {
                return false;
            }
            for &club in members {
                if club >= clubs
                    || seen[club]
                    || world.clubs[club].nation != world.leagues[league].nation
                {
                    return false;
                }
                seen[club] = true;
            }
        }
        let mut hired = vec![false; managers.managers.len()];
        for &id in managers.club_manager.iter().chain(&managers.free_agents) {
            let i = id as usize;
            if i >= hired.len() || hired[i] {
                return false;
            }
            hired[i] = true;
        }
        if !hired.into_iter().all(|v| v) {
            return false;
        }
        if managers.managers.iter().enumerate().any(|(i, m)| {
            m.id as usize != i
                || m.recent_idx as usize >= crate::manager::MANAGER_FORM_WINDOW
                || m.recent_points.iter().any(|&p| p > 3)
        }) {
            return false;
        }
        if let Some(history) = &self.ranking {
            let years = history.years();
            let count = (season.saturating_sub(1) as usize).min(crate::ranking::WINDOW);
            if years.len() != count
                || years.iter().enumerate().any(|(i, y)| {
                    y.season != season - count as u32 + i as u32
                        || y.points.len() != world.nations.len()
                        || y.entrants.len() != world.nations.len()
                })
            {
                return false;
            }
        } else {
            return false;
        }
        true
    }
}

impl ReplayCache {
    pub(crate) fn enable_dated_market(&mut self) {
        self.pop.enable_dated_rosters();
    }
    pub(crate) fn applied_market_events(&self) -> u32 {
        self.market_events
    }
    /// Fixed domain dates, independent of fixture count and renderer reads.
    pub(crate) fn advance_market(
        &mut self,
        world: &mut WorldGenesis,
        season: u32,
        through: u32,
        calendar: Option<&goat_core::competitions::CompetitionCalendar>,
    ) {
        if !self.pop.dated_rosters {
            return;
        }
        let c = self.pop.calendar_for_replay().unwrap();
        for (index, event) in crate::market::events(c, season).into_iter().enumerate() {
            let serial = (season - 1) * crate::market::EVENTS_PER_SEASON + index as u32;
            if serial < self.market_events || event.day > through {
                continue;
            }
            assert_eq!(
                serial, self.market_events,
                "market dates must advance monotonically"
            );
            for (i, club) in world.clubs.iter_mut().enumerate() {
                club.budget = self.club_budgets[i];
                club.academy_boost = self.academy_boosts[i];
            }
            let week = event.day / 7;
            if event.kind == crate::market::MarketEventKind::SummerOpen {
                for idx in 0..self.pop.len() {
                    if self.pop.contract_ends[idx] <= event.day && !self.pop.is_retired(idx, week) {
                        self.pop.contract_ends[idx] = self.pop.initial_contract_end(idx, event.day);
                    }
                }
                if season > 1 {
                    crate::population::apply_youth_intake_at(
                        &mut self.pop,
                        world,
                        self.world_seed,
                        season - 1,
                        week,
                        Some(event.day),
                    );
                }
            }
            let opening = matches!(
                event.kind,
                crate::market::MarketEventKind::SummerOpen
                    | crate::market::MarketEventKind::WinterOpen
            );
            let league_of = league_of_club(&self.membership, world.clubs.len());
            if opening {
                open_transfer_windows(world, &self.pop, &league_of, week);
            }
            let window = u8::from(matches!(
                event.kind,
                crate::market::MarketEventKind::SummerOpen
                    | crate::market::MarketEventKind::SummerClose
            ));
            let lane = if opening {
                TransferLane::WeakestPosition
            } else {
                TransferLane::GemHunt
            };
            self.last_transfers = crate::transfers::run_transfer_pass_at(
                &mut self.pop,
                world,
                self.world_seed,
                season,
                window,
                lane,
                week,
                Some(event.day),
            );
            if !opening {
                run_academy_investment_pass(world);
            }
            for (i, club) in world.clubs.iter().enumerate() {
                self.club_budgets[i] = club.budget;
                self.academy_boosts[i] = club.academy_boost;
            }
            if let Some(cal) = calendar {
                self.pop.apply_fixture_dates(cal, season);
            }
            self.market_events += 1;
        }
    }
}
