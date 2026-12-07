//! Match simulation: the Match Flow engine.
//!
//! A match is no longer a pre-generated sequence of 15 beats. It is a live flow:
//! each tick advances the clock, decides possession from both teams' tactical
//! profiles, drifts the ball between pitch zones, and — when the PC's role zone
//! is involved — stops to offer the player (or the auto-picker) a choice.
//! Outcomes carry transitions (possession / zone / momentum / chain) that shape
//! the next tick, so the match unfolds from the two teams' stats, not from a
//! static script.

use goat_core::attrs::{
    AttrId, ATTR_NAMES, DEFENDING_ATTRS, DRIBBLING_ATTRS, NUM_ATTRS, PASSING_ATTRS, SHOOTING_ATTRS,
};
use goat_core::derive::role_rating;
use goat_core::roles::{
    FamiliarityTier, PitchZone, PositionFamily, RoleId, NUM_ROLES, ROLE_POSITION_FAMILY,
    ROLE_WEIGHT_TABLE, ROLE_ZONE,
};
use goat_core::tactical::{TacticalProfile, TacticalStyle};
use goat_core::tuning::{FAM_XP_IMP_PER_WEEK, FAM_XP_KEY_PER_WEEK, W_IMP, W_KEY};
use goat_fixed::Fixed;
use goat_rng::{GoatRng, RngSource};
use goat_traits::PlayerTraits;

use crate::beats::{
    DisciplineEvent, GeneratedBeat, GeneratedChoice, GeneratedOutcome, GoalActor, GoalCredit,
    HeadspaceDelta, Possession, ScoreEvent,
};
use crate::beats_data::{RawAction, RawBeatLibrary, RawOutcome, RawSituation};
use crate::contest::{auto_pick_generated_choice, resolve_contest};
use crate::discipline::{red_mist_roll, resolve_card, FoulRisk, RefPersonality};
use crate::headspace::Headspace;
use crate::squad::{SquadPlayer, SquadSheet, POS_DEF, POS_FWD, POS_MID};

#[path = "live.rs"]
mod live;
pub use live::Temperament;

// ── Tuning ────────────────────────────────────────────────────────────────────

const BASE_STAMINA_COST: u8 = 3;
const STARTING_STAMINA: Fixed = Fixed::raw(100_000);
const FAM_MATCH_BONUS: Fixed = Fixed::raw(60);

/// Minutes advanced per flow tick (inclusive range) — match length is dynamic.
const TICK_MIN_MINUTES: u32 = 3;
const TICK_MAX_MINUTES: u32 = 8;
const FULL_TIME: u32 = 90;
/// Minute from which the "late" context activates.
const LATE_MINUTE: u32 = 75;

/// Momentum bounds (user spec: −100..=100, reset to 0 at kickoff).
const MOMENTUM_MAX: i32 = 100;
/// Momentum decays by 1/8th toward zero each tick.
const MOMENTUM_DECAY_DIV: i32 = 8;
/// Momentum swing when an auto-resolved (non-player) beat produces a goal.
const MOMENTUM_GOAL: i32 = 40;
/// `momentum / MOMENTUM_SHARE_DIV` feeds the possession share (±10 pp max).
/// Deliberately weak: the PC's hot streak should not single-handedly tilt the
/// whole match — that is what keeps "starred in defeat" possible.
const MOMENTUM_SHARE_DIV: i32 = 10;
/// PC contest outcomes move match momentum at 1/PC_MOMENTUM_DIV strength —
/// one player shouldn't swing the whole match's momentum on his own.
const PC_MOMENTUM_DIV: i32 = 2;
/// `momentum / MOMENTUM_CONTEST_DIV` feeds the contest roll (±5 pp max).
/// Deliberately weak: match momentum is a TEAM state — letting it dominate the
/// PC's contest roll would couple his output to the scoreline and kill
/// "starred in defeat" (a star on a battered team still plays his own game).
const MOMENTUM_CONTEST_DIV: i32 = 20;

/// `(own.midfield − opp.midfield) / MIDFIELD_SHARE_DIV` tilts possession (±24 pp max).
const MIDFIELD_SHARE_DIV: i32 = 2;
/// Possession share clamps (percent).
const SHARE_MIN: i32 = 10;
const SHARE_MAX: i32 = 90;

/// Base percent chance the possessing side advances one zone per tick, adjusted
/// by `(attack − defense) / 2` of the two relevant lines. On failure the ball
/// stays put — zones are sticky so play can build.
const ZONE_ADVANCE_BASE: i32 = 55;

/// Player-involvement chance per tick: base + quality bonus (better players
/// find the ball — `role_rating` driven).
const INVOLVE_BASE: u32 = 35;
/// Star funnel: when trailing, everything goes through the protagonist —
/// chasing teams lean on their star (+involvement, +zone pull). This is what
/// lets a PC rack up a big rating in a losing effort.
const TRAIL_INVOLVE_BONUS: u32 = 20;
const TRAIL_ZONE_PULL_BONUS: u32 = 15;
/// When the PC is involved, the camera (and the ball) comes to HIS zone this
/// share of the time — a star forward is found in attack even when his team is
/// pinned back. Without this pull, global zone time dominates and protagonists
/// starve.
const ZONE_PULL_PCT: u32 = 55;
/// When a defender's zone is pulled, possession flips to the opposition this
/// share of the time (he is mostly involved to stop them, not to attack).
const DEF_PULL_OPP_PCT: u32 = 70;
/// `(role_rating − 50) / 2`, clamped to this cap — better players find the ball.
const INVOLVE_QUALITY_CAP: i32 = 20;

/// Max auto-resolved chain beats in a single tick before control returns
/// to the player (user spec: 3).
const CHAIN_MAX: u8 = 3;

/// Auto-beat goal probability = AUTO_GOAL_SCALE × att / (att + def + 1), percent.
const AUTO_GOAL_SCALE: u32 = 33;
/// Mercy rule: each goal of lead divides the attacking side's goal chance by
/// (100 + MERCY_DAMPEN)/100 — a team 3 up scores at ~36% of its base rate, so
/// 8-0 blowouts become rare without a hard cap.
const MERCY_DAMPEN: u32 = 60;
/// Trailing boost: each goal BEHIND multiplies the attacking side's goal chance
/// by (100 + TRAIL_BOOST)/100 — teams chasing the game throw bodies forward and
/// score more often. Caps at +3 goals behind; this is also what lets a PC's
/// goals coexist with a team loss (starred-in-defeat).
const TRAIL_BOOST: u32 = 90;
/// Late-game push: from LATE_MINUTE on, the trailing side's goal chance gets an
/// extra (100 + LATE_TRAIL_BOOST)/100 multiplier per goal behind (same cap) —
/// real goals cluster in the final 15 minutes as the losing side goes all-in.
const LATE_TRAIL_BOOST: u32 = 90;
/// Level-late boost: when the score is tied from LATE_MINUTE on, both sides
/// chase the winner — converts passive draws into decisive endings.
const LATE_LEVEL_BOOST: u32 = 300;
/// Score effect on possession: each goal behind adds TRAIL_SHARE_PCT pp to the
/// trailing side's share (capped at TRAIL_SHARE_GOALS goals).
const TRAIL_SHARE_PCT: i32 = 6;
const TRAIL_SHARE_GOALS: i32 = 3;
/// Response surge: in the minutes right after conceding, the stung side pours
/// forward (real matches cluster goals shortly after a goal). For
/// RESPONSE_TICKS ticks the conceding side gets +RESPONSE_SHARE_PCT possession
/// and a (100 + RESPONSE_GOAL_BOOST)/100 goal-chance multiplier. This is also a
/// decoupler: a PC goal invites an opposition reply, so a big PC game can still
/// end in defeat ("starred in defeat").
const RESPONSE_TICKS: u8 = 2;
const RESPONSE_GOAL_BOOST: u64 = 40;
const RESPONSE_SHARE_PCT: i32 = 8;
/// PC contest outcomes: goal outcomes are dropped from the pool entirely once
/// the scoring side leads by this much (text stays coherent — no disallowed
/// "GOAL!" lines).
const MERCY_LEAD: u32 = 4;

/// Style-match: each shared style tag contributes
/// `(own_style + opp_style) / STYLE_MATCH_DIVISOR` percent to a situation's weight.
const STYLE_MATCH_DIVISOR: u64 = 10;
const STYLE_MATCH_MAX: u64 = 40;

/// Opponent-stat difficulty scaling: `(opp_stat − 50) / OPP_DIFFICULTY_DIV`.
const OPP_DIFFICULTY_DIV: i32 = 2;

/// Frustration above this can force a reckless defend beat on the next tick.
const RECKLESS_FRUSTRATION: i32 = 75;

/// BL5.2 decisive-moment detection: only beats at or after this minute can count
/// as decisive candidates (late-game window; placeholder cutoff, tune with data).
pub const DECISIVE_MINUTE_CUTOFF: u32 = 80;

// ── Beat library ──────────────────────────────────────────────────────────────

/// Compiled, ready-to-use beat library loaded from the JSON data file.
///
/// Call `BeatLibrary::load(json_str)` once at startup and pass a reference
/// into every `start_match` call. The library is read-only after construction.
#[derive(Debug, Clone)]
pub struct BeatLibrary {
    temperament: Option<Temperament>,
    raw: RawBeatLibrary,
}

/// Scoreline context for situation filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rel {
    Leading,
    Trailing,
    Level,
}

/// Match-context flags for one pick (by value — no borrows, no leaks).
#[derive(Debug, Clone, Copy)]
struct MatchContext {
    rel: Rel,
    late: bool,
    /// Late and within one goal — the clutch context.
    key: bool,
}

impl MatchContext {
    fn matches(&self, contexts: &[String]) -> bool {
        contexts.is_empty()
            || contexts.iter().any(|c| {
                c == "any"
                    || (c == "late" && self.late)
                    || (c == "key" && self.key)
                    || (c == "leading" && self.rel == Rel::Leading)
                    || (c == "trailing" && self.rel == Rel::Trailing)
                    || (c == "level" && self.rel == Rel::Level)
            })
    }
}

/// Lens for one pick: what the flow currently looks like.
struct FlowLens<'a> {
    zone: PitchZone,
    side: Possession,
    context: MatchContext,
    own: &'a TacticalProfile,
    opp: &'a TacticalProfile,
    traits: &'a PlayerTraits,
    setpiece_bonus: i32,
}

impl BeatLibrary {
    /// Experimental minute simulation for web and bridge previews.
    /// Career setups with substitutions use the authored match flow instead.
    pub fn live(temperament: Temperament) -> Self {
        Self {
            temperament: Some(temperament),
            raw: RawBeatLibrary {
                opportunity_text: Default::default(),
                situations: vec![],
                actions: vec![],
                outcomes: vec![],
            },
        }
    }

    /// Load the authored situation and outcome pools for the tactical match flow.
    pub fn load(json: &str) -> Result<Self, serde_json::Error> {
        Ok(Self {
            temperament: None,
            raw: RawBeatLibrary::from_json(json)?,
        })
    }

    /// Weight of a situation under the current lens: base weight × style match
    /// (both teams' profiles) × trait bonus. Zero when the situation doesn't fit
    /// the zone / side / context — that is the filter.
    fn situation_weight(&self, s: &RawSituation, lens: &FlowLens) -> u64 {
        let base = s.weight as u64;
        if base == 0 {
            return 0;
        }
        if let Some(z) = parse_zone(&s.zone) {
            if z != lens.zone {
                return 0;
            }
        }
        if let Some(side) = parse_side(&s.side) {
            if side != lens.side {
                return 0;
            }
        }
        if !lens.context.matches(&s.context) {
            return 0;
        }

        let style_match: u64 = s
            .style
            .iter()
            .filter_map(|t| parse_style(t))
            .map(|st| (lens.own.style(st) as u64 + lens.opp.style(st) as u64) / STYLE_MATCH_DIVISOR)
            .sum::<u64>()
            .min(STYLE_MATCH_MAX);
        // Beat-summoner traits hook onto the situation's style tags.
        let trait_bonus = lens.traits.beat_summoner_bonus_pct(&s.style) as u64;

        base * (100 + style_match) * (100 + trait_bonus)
    }

    /// Weighted pick of a commentary situation under the lens.
    fn pick_situation<'a>(
        &'a self,
        lens: &FlowLens,
        rng: &mut impl RngSource,
    ) -> Option<&'a RawSituation> {
        let total: u64 = self
            .raw
            .situations
            .iter()
            .map(|s| self.situation_weight(s, lens))
            .sum();
        if total == 0 {
            return None;
        }
        let mut roll = rng.next_range_u64(0, total - 1);
        self.raw.situations.iter().find(|s| {
            let w = self.situation_weight(s, lens);
            if roll < w {
                true
            } else {
                roll -= w;
                false
            }
        })
    }

    /// Pick an outcome for a contest result on the given side. Polarity-matched
    /// outcomes are preferred; "any" outcomes fill in when a pool is empty.
    /// Goal outcomes are suppressed once the scoring side leads by MERCY_LEAD.
    fn pick_outcome(
        &self,
        success: bool,
        side: Possession,
        suppress_for: bool,
        suppress_against: bool,
        rng: &mut impl RngSource,
    ) -> Option<GeneratedOutcome> {
        let side_str = side_str(side);
        let polarity = if success { "success" } else { "failure" };
        let allowed = |o: &&RawOutcome| {
            !o.auto_commentary
                && match o.score_event.as_deref() {
                    Some("goal_for") | Some("assist_for") => !suppress_for,
                    Some("goal_against") => !suppress_against,
                    _ => true,
                }
        };
        // Prefer polarity-matched outcomes; "any" outcomes are a fallback pool so
        // contest results stay specific ("buried it", not "the crowd roars").
        let pool: Vec<&RawOutcome> = self
            .raw
            .outcomes
            .iter()
            .filter(|o| {
                allowed(o) && o.polarity == polarity && (o.side == side_str || o.side == "any")
            })
            .collect();
        let pool: Vec<&RawOutcome> = if pool.is_empty() {
            self.raw
                .outcomes
                .iter()
                .filter(|o| {
                    allowed(o) && o.polarity == "any" && (o.side == side_str || o.side == "any")
                })
                .collect()
        } else {
            pool
        };
        if pool.is_empty() {
            return None;
        }
        let raw = pool[rng.next_range_u64(0, pool.len() as u64 - 1) as usize];
        Some(convert_outcome(raw))
    }

    /// Build an interactive beat for the PC under the current lens: commentary
    /// situation + 2–4 actions filtered by zone / role family / side.
    /// Goal outcomes are suppressed per the mercy flags (see pick_outcome).
    ///
    /// PA2 M2 (MATCH.md A.5): the contest has a specific opponent on the far
    /// side — drawn from `opp_squad`, his real counter-attrs blend 50/50 with
    /// the team line into the difficulty, and his name fills `{opponent}`.
    /// `{scorer}`/`{assist}` are filled with real teammates from `own_squad`.
    fn build_beat(
        &self,
        lens: &FlowLens,
        role: RoleId,
        setup: &MatchSetup,
        suppress_for: bool,
        suppress_against: bool,
        rng: &mut impl RngSource,
    ) -> Option<GeneratedBeat> {
        let situation = self.pick_situation(lens, rng)?;

        // The beat's cast: the man opposite the PC, plus the teammates behind
        // the {scorer}/{assist} slots. Draw order is load-bearing — the danger
        // scan itself is deterministic and consumes no RNG.
        let (own_squad, opp_squad) = (&setup.own_squad, &setup.opp_squad);
        let danger_idx = opp_squad.danger_man_in(&matchup_pool(opp_squad, lens.side, lens.zone));
        let matchup_idx = pick_matchup(opp_squad, lens.side, lens.zone, rng);
        let matchup = matchup_idx.map(|i| &opp_squad.players[i]);
        let danger_man = if matchup_idx.is_some() && matchup_idx == danger_idx {
            matchup.map(|m| m.name.clone())
        } else {
            None
        };
        let opponent_name = matchup.map(|m| m.name.as_str()).unwrap_or("their man");
        let teammate = own_squad.pick_teammate(rng);
        let assist_pick = own_squad.pick_teammate(rng);
        let teammate_name = teammate
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "a teammate".into());
        let assist = assist_pick
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "a teammate".into());
        // M3 goal-credit actors for this cast (identity rides along with the
        // names; no extra RNG draws).
        let teammate_actor = GoalActor::Npc(teammate.and_then(|p| p.id));
        let matchup_actor = GoalActor::Npc(matchup.and_then(|m| m.id));
        // On the defensive side, the man who beats you IS the scorer.
        let scorer = if lens.side == Possession::Opp {
            opponent_name.to_string()
        } else {
            teammate_name
        };

        let family = role_family_str(ROLE_POSITION_FAMILY[role as usize]);
        let zone_str = zone_str(lens.zone);
        let side = side_str(lens.side);
        let eligible: Vec<&RawAction> = self
            .raw
            .actions
            .iter()
            .filter(|a| {
                a.side == side
                    && a.roles.iter().any(|r| r == family)
                    && a.zones.iter().any(|z| z == zone_str || z == "any")
            })
            .collect();
        if eligible.is_empty() {
            return None;
        }

        let n = (rng.next_range_u64(2, 4) as usize).min(eligible.len());
        let mut pool: Vec<usize> = (0..eligible.len()).collect();
        let mut choices: Vec<GeneratedChoice> = Vec::with_capacity(n);
        for _ in 0..n {
            if pool.is_empty() {
                break;
            }
            let pick = rng.next_range_u64(0, pool.len() as u64 - 1) as usize;
            let raw_action = eligible[pool[pick]];
            pool.remove(pick);

            let Some(attr) = parse_attr(&raw_action.attr) else {
                continue;
            };
            let (Some(mut success), Some(mut failure)) = (
                self.pick_outcome(true, lens.side, suppress_for, suppress_against, rng),
                self.pick_outcome(false, lens.side, suppress_for, suppress_against, rng),
            ) else {
                continue;
            };
            // M3: attribute the goal BEFORE slot fill erases the raw text.
            // `{scorer}` in a goal_for text = the teammate finishes (PC assists);
            // no slot = the PC scored himself. goal_against = the matchup scored.
            let credit_of = |o: &GeneratedOutcome| {
                o.score_event.map(|event| match event {
                    ScoreEvent::GoalFor => {
                        if o.text.contains("{scorer}") {
                            GoalCredit {
                                event,
                                scorer: teammate_actor,
                                assist: Some(GoalActor::Pc),
                            }
                        } else {
                            GoalCredit {
                                event,
                                scorer: GoalActor::Pc,
                                assist: None,
                            }
                        }
                    }
                    ScoreEvent::GoalAgainst => GoalCredit {
                        event,
                        scorer: matchup_actor,
                        assist: None,
                    },
                    // A PC-assisted goal: the teammate finishes, the PC sets it up.
                    ScoreEvent::AssistFor => GoalCredit {
                        event,
                        scorer: teammate_actor,
                        assist: Some(GoalActor::Pc),
                    },
                })
            };
            let (success_credit, failure_credit) = (credit_of(&success), credit_of(&failure));
            success.text = fill_slots(&success.text, opponent_name, &scorer, &assist);
            failure.text = fill_slots(&failure.text, opponent_name, &scorer, &assist);
            choices.push(GeneratedChoice {
                text: raw_action.text.clone(),
                primary: attr,
                difficulty: scaled_difficulty(
                    raw_action.difficulty,
                    attr,
                    &setup.opp_profile,
                    matchup,
                    lens.setpiece_bonus,
                ),
                foul_chance: raw_action.foul_chance,
                foul_serious: raw_action.foul_serious,
                success,
                failure,
                success_credit,
                failure_credit,
            });
        }
        if choices.is_empty() {
            return None;
        }

        Some(GeneratedBeat {
            situation_id: situation.id.clone(),
            setup: fill_slots(&situation.text, opponent_name, &scorer, &assist),
            zone: lens.zone,
            side: lens.side,
            choices,
            danger_man,
        })
    }

    /// Pick a goal commentary outcome for an auto-resolved score event.
    fn pick_goal_text(&self, event: ScoreEvent, rng: &mut impl RngSource) -> Option<String> {
        let (ev, side) = match event {
            ScoreEvent::GoalFor | ScoreEvent::AssistFor => ("goal_for", "attack"),
            ScoreEvent::GoalAgainst => ("goal_against", "defend"),
        };
        let pool: Vec<&RawOutcome> = self
            .raw
            .outcomes
            .iter()
            .filter(|o| {
                o.auto_commentary
                    && o.score_event.as_deref() == Some(ev)
                    && (o.side == side || o.side == "any")
            })
            .collect();
        if pool.is_empty() {
            return None;
        }
        Some(
            pool[rng.next_range_u64(0, pool.len() as u64 - 1) as usize]
                .text
                .clone(),
        )
    }
}

// ── Public types ──────────────────────────────────────────────────────────────

/// Substitution inputs the engine needs (PA2 M4). All manager concepts arrive
/// as plain numbers — goat-match stays world-independent. `seed` drives a
/// SIDE-STREAM RNG for every sub decision: the match RNG is never consumed,
/// so a match with `sub_context: None` (all harnesses/golden) is untouched and
/// a match with one differs ONLY by the substitution itself. Opposition bench
/// subs (M4 follow-up) ride a second side-stream derived from the same seed,
/// so they never shift the PC's sub decisions either.
#[derive(Debug, Clone, Copy)]
pub struct SubContext {
    /// Side-stream seed (caller derives it, e.g. `match_seed ^ salt`).
    pub seed: u64,
    /// True when the manager left the PC on the bench at kickoff (M1.5 selection).
    pub pc_starts_on_bench: bool,
    /// 0–100. High trust: earlier sub-on, later hook.
    pub manager_trust: i32,
    /// 0–100. Low patience (Strict): hooks a misfiring starter early.
    pub manager_patience: i32,
    /// Tùng's post-injury cameo: just back from injury and not starting → a few
    /// closing minutes to find his legs, whatever the scoreline says.
    pub pc_returning_from_injury: bool,
}

/// Everything the match engine needs to run a match.
#[derive(Debug, Clone)]
pub struct MatchSetup {
    pub player_role: RoleId,
    pub player_attrs: [Fixed; NUM_ATTRS],
    pub player_familiarity: [FamiliarityTier; NUM_ROLES],
    /// Tactical profile of the PC's team — drives possession, zone drift, situation weights.
    pub own_profile: TacticalProfile,
    /// Tactical profile of the opposition — drives the same, plus contest difficulty.
    pub opp_profile: TacticalProfile,
    pub opp_name: &'static str,
    pub form: Fixed,
    pub player_aggression: u8,
    pub ref_personality: RefPersonality,
    pub dirty_rep: i32,
    pub player_traits: PlayerTraits,
    /// Club-staff effects on this match (stamina, headspace, set pieces).
    /// `StaffMods::NEUTRAL` = no staff influence.
    pub staff_mods: goat_core::staff::StaffMods,
    /// The PC's team's starting XI (PA2 M2): the PC's own entry is flagged
    /// `is_pc`. Teammate names fill {scorer}/{assist}; the squad's individuals
    /// are not read for contest math (the PC contests against the OPPONENT).
    pub own_squad: SquadSheet,
    /// The opposition's starting XI (PA2 M2): the specific man on the far side
    /// of each PC contest (MATCH.md A.5) and the names behind {opponent} and
    /// conceded-goal {scorer}.
    pub opp_squad: SquadSheet,
    /// Substitution context (PA2 M4). `None` = the PC plays the whole match and
    /// is never subbed — every harness and the golden match take this path, so
    /// their output is byte-identical to pre-M4.
    pub sub_context: Option<SubContext>,
}

/// Summary of a single flow moment for the commentary feed / post-match recap.
#[derive(Debug, Clone)]
pub struct MomentSummary {
    pub beat_id: String,
    pub minute: u32,
    pub choice_idx: usize,
    pub success: bool,
    pub setup_text: String,
    pub outcome_text: String,
    pub goal_event: Option<ScoreEvent>,
    /// True when the PC made (or auto-picked) a choice; false = pure commentary.
    pub is_action: bool,
    /// Score going INTO this moment (BL5.2): decisive-ness is judged against the
    /// score the moment broke, not the score it created.
    pub goals_for_before: u32,
    pub goals_against_before: u32,
    /// Score event on the taken choice's success/failure branch (BL5.2 stakes
    /// check). `None`/`None` for commentary moments — they are never decisive.
    pub success_event: Option<ScoreEvent>,
    pub failure_event: Option<ScoreEvent>,
}

/// Controls diagnostic ablations without changing the team opportunity budget.
#[derive(Clone, Copy, Debug)]
pub struct UnifiedOptions {
    pub context: goat_core::match_model::MatchContext,
    pub zone_pull: bool,
    pub chains: bool,
    pub first_choice: bool,
}
impl Default for UnifiedOptions {
    fn default() -> Self {
        Self {
            context: goat_core::match_model::MatchContext {
                venue: goat_core::match_model::Venue::Neutral,
                ..Default::default()
            },
            zone_pull: true,
            chains: true,
            first_choice: false,
        }
    }
}

/// A closed opportunity, including no-chance intervals and missed attempts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedOpportunity {
    pub minute: u32,
    pub opportunity: goat_core::match_model::TeamOpportunity,
    /// Resolver of the interval; scorer/assist identities remain in goal_credits.
    pub actor: GoalActor,
    /// Some for a finishing/defensive contest; None for NPC flow or a turnover.
    pub execution_success: Option<bool>,
    pub goal: bool,
}

/// Final result of a completed match.
#[derive(Debug, Clone)]
pub struct MatchResult {
    pub npc_cards: Vec<goat_core::discipline::NpcCardEvent>,
    pub pc_cards: Vec<goat_core::discipline::NpcCardEvent>,
    pub npc_substitutions: [Vec<goat_core::npc_match::Substitution>; 2],
    pub keeper_ids: [Option<u32>; 2],
    pub team_observations: goat_core::match_model::MatchObservations,
    pub opportunities: Vec<ResolvedOpportunity>,
    /// Automatic NPC opportunities only; authored PC contests are separate.
    pub npc_observations: goat_core::match_model::MatchObservations,
    pub player_output: i32,
    pub goals_for: u32,
    pub goals_against: u32,
    pub moments: Vec<MomentSummary>,
    pub familiarity_xp: [Fixed; NUM_ROLES],
    pub yellow_cards: u8,
    pub red_card: bool,
    /// Attribution of every goal scored (PA2 M3) — the live game persists
    /// these against real population players.
    pub goal_credits: Vec<GoalCredit>,
    /// Minutes the PC was actually on the pitch (PA2 M4). 90 for every
    /// `sub_context: None` match without a dismissal; 0 = never came on.
    pub minutes_played: u32,
    /// Population ids of opposition players subbed ON during the match (M4
    /// follow-up) — the live game owes them appearances/goal credits too.
    /// Empty for stub sheets (ids are None) and every harness/golden match.
    pub opp_subs_on: Vec<u32>,
    pub npc_minutes: Vec<goat_core::history::NpcMinutes>,
    /// PC contests won/lost against the opposition danger man (per-match
    /// only). Both zero when the opposition had no danger man or the PC never
    /// drew him. `danger_man_name` names the man last faced, for the recap.
    pub danger_duels_won: u8,
    pub danger_duels_lost: u8,
    pub danger_man_name: Option<String>,
}

/// BL5.2: is this moment a "decisive candidate"? Pure predicate over the recorded
/// moment — no position bias by construction (replaces the rejected curated-`"key"`-tag
/// approach, which skewed 6-attacking/1-defensive). All of:
/// 1. The beat was stakes-bearing: the taken choice's success OR failure branch
///    carries a `score_event` (a goal was plausibly on the line either way).
/// 2. Late game: `minute >= DECISIVE_MINUTE_CUTOFF`.
/// 3. Close score going in: |goals_for_before − goals_against_before| <= 1.
/// 4. The outcome mattered: either the PC's side scored (GoalFor/AssistFor on a
///    success), or a threatened concession was prevented (the failure branch
///    carries GoalAgainst, but no GoalAgainst actually happened — whether a card
///    was shown on the beat is deliberately irrelevant: the card roll is
///    independent of and runs after contest resolution).
pub fn is_decisive(m: &MomentSummary) -> bool {
    let stakes_bearing = m.success_event.is_some() || m.failure_event.is_some();
    if !stakes_bearing || m.minute < DECISIVE_MINUTE_CUTOFF {
        return false;
    }
    let gap = m.goals_for_before as i32 - m.goals_against_before as i32;
    if gap.abs() > 1 {
        return false;
    }
    let scored = m.success
        && matches!(
            m.goal_event,
            Some(ScoreEvent::GoalFor) | Some(ScoreEvent::AssistFor)
        );
    let stopped_threat = matches!(m.failure_event, Some(ScoreEvent::GoalAgainst))
        && !matches!(m.goal_event, Some(ScoreEvent::GoalAgainst));
    scored || stopped_threat
}

/// BL5.3: is this decisive moment also CLUTCH — the high-leverage subset that
/// actually moved the needle (so the clutch index isn't a duplicate of the
/// decisive count)?
/// - Scored (GoalFor/AssistFor) while level or trailing going in: an equalizer
///   or go-ahead goal. An insurance goal while already ahead (gap_before = +1)
///   stays decisive but is NOT clutch.
/// - A threatened concession prevented: always clutch — any late stop in a
///   one-goal game keeps points/hope alive.
pub fn is_clutch(m: &MomentSummary) -> bool {
    if !is_decisive(m) {
        return false;
    }
    let scored = m.success
        && matches!(
            m.goal_event,
            Some(ScoreEvent::GoalFor) | Some(ScoreEvent::AssistFor)
        );
    if scored {
        let gap = m.goals_for_before as i32 - m.goals_against_before as i32;
        gap <= 0
    } else {
        true
    }
}

/// Live match state, advanced tick by tick through the flow.
#[derive(Debug, Clone)]
pub struct ActiveMatchState {
    realistic: Option<DatedMatch>,
    pub setup: MatchSetup,
    beat_idx: usize,
    live: Option<live::Pitch>,
    /// Experimental minute engine only: history plus the pending decision.
    beats: Vec<GeneratedBeat>,
    shared_model: bool,
    unified: Option<UnifiedOptions>,
    pending_opportunity: Option<goat_core::match_model::TeamOpportunity>,
    opportunities: Vec<ResolvedOpportunity>,
    team_observations: goat_core::match_model::MatchObservations,
    shared_context: goat_core::match_model::MatchContext,
    tick_minutes: u32,
    npc_observations: goat_core::match_model::MatchObservations,
    pub minute: u32,
    pub possession: Possession,
    pub zone: PitchZone,
    pub momentum: i32,
    pub player_output: i32,
    pub headspace: Headspace,
    pub stamina: Fixed,
    pub goals_for: u32,
    pub goals_against: u32,
    pub yellow_cards: u8,
    pub red_card: bool,
    pub moments: Vec<MomentSummary>,
    /// Attribution of every goal so far (PA2 M3).
    pub goal_credits: Vec<GoalCredit>,
    // ── Danger-man duels (Tùng-locked, per-match only) ───────────────────────
    /// PC contests won/lost when his matchup was the opposition danger man.
    danger_duels_won: u8,
    danger_duels_lost: u8,
    /// The danger man last faced (for the post-match recap line).
    danger_man_name: Option<String>,
    // ── PA2 M4 substitutions ─────────────────────────────────────────────────
    /// False while the PC is off the pitch (benched at kickoff and not yet on,
    /// or hooked/sent off). Off-pitch ticks are pure auto-beats.
    pub pc_on_pitch: bool,
    /// True if he was in the starting XI (a sub who came on is never hooked).
    pc_started_match: bool,
    /// Once subbed off he does not re-enter.
    sub_exhausted: bool,
    /// Minutes accumulated on the pitch (closed at each flip + at finalise).
    minutes_played: u32,
    /// Kickoff/sub-on minute of the current on-pitch stint.
    last_on_minute: Option<u32>,
    /// Side-stream RNG for sub decisions — never the match RNG (golden-safe).
    sub_rng: Option<GoatRng>,
    /// Separate side-stream for OPPOSITION bench subs (M4 follow-up) — derived
    /// from the same seed with a salt, so their rolls never shift the PC's sub
    /// decisions. None whenever `sub_context` is None (all harnesses/golden).
    opp_sub_rng: Option<GoatRng>,
    /// Opposition substitutions made so far (capped at OPP_SUB_MAX).
    opp_subs_done: u8,
    /// Population ids of opposition players subbed on (for the live game's
    /// appearance/goal-credit bookkeeping).
    opp_subs_on: Vec<u32>,
    /// id, stint start (None when substituted off), accumulated minutes.
    npc_stints: std::collections::BTreeMap<u32, (Option<u32>, u32)>,
    pub familiarity_xp: [Fixed; NUM_ROLES],
    pub is_complete: bool,
    pub final_result: Option<MatchResult>,
    /// Beat waiting for a player decision; `None` while the flow auto-runs.
    current: Option<GeneratedBeat>,
    /// Frustration flag: next tick forces a reckless defend beat.
    force_reckless: bool,
    /// Response surge: ticks remaining of the conceding side's post-goal push.
    response_ticks: u8,
    response_side: Possession,
}

impl ActiveMatchState {
    /// Zone of the live situation, from our box (0) to their box (4).
    pub fn pitch_zone(&self) -> Option<u8> {
        self.live.as_ref().map(|p| p.zone as u8)
    }

    pub fn current_beat(&self) -> Option<&GeneratedBeat> {
        if self.live.is_some() {
            return (!self.is_complete)
                .then(|| self.beats.get(self.beat_idx))
                .flatten();
        }
        self.current.as_ref()
    }

    pub fn current_minute(&self) -> u32 {
        self.live.as_ref().map_or(self.minute, |p| p.minute)
    }
}

// ── Match initialisation ──────────────────────────────────────────────────────

/// Start a new match: initialise the flow at kickoff and run it until the first
/// player decision (or full time).
pub fn start_match(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> ActiveMatchState {
    start_match_model(lib, setup, rng, false)
}

/// Start the shared chance/conversion version; legacy goldens remain on start_match.
pub fn start_match_shared(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> ActiveMatchState {
    start_match_model(lib, setup, rng, true)
}

fn start_match_model(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
    shared_model: bool,
) -> ActiveMatchState {
    initialize_match(
        lib,
        setup,
        rng,
        shared_model,
        true,
        goat_core::match_model::MatchContext {
            venue: goat_core::match_model::Venue::Neutral,
            ..Default::default()
        },
        None,
        None,
    )
}

#[allow(clippy::too_many_arguments)]
fn initialize_match(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
    shared_model: bool,
    allow_pc: bool,
    shared_context: goat_core::match_model::MatchContext,
    unified: Option<UnifiedOptions>,
    realistic: Option<DatedMatch>,
) -> ActiveMatchState {
    let headspace = Headspace::from_form(setup.form);
    let live = lib.temperament.map(live::Pitch::new);
    debug_assert!(
        live.is_none() || setup.sub_context.is_none(),
        "the minute engine does not support substitutions"
    );
    // Kickoff possession: the midfield battle decides.
    let share = if shared_model {
        shared_possession_share(
            &manpower_profile(&setup.own_profile, shared_context.own_players),
            &manpower_profile(&setup.opp_profile, shared_context.opp_players),
            0,
        )
    } else {
        possession_share(setup.own_profile.midfield, setup.opp_profile.midfield, 0, 0)
    };
    let possession = if live.is_some() || rng.next_range_u64(1, 100) <= share {
        Possession::Own
    } else {
        Possession::Opp
    };
    let npc_stints = setup
        .own_squad
        .players
        .iter()
        .chain(setup.opp_squad.players.iter())
        .filter(|p| !p.is_pc)
        .filter_map(|p| p.id)
        .map(|id| (id, (Some(0), 0)))
        .chain(
            setup
                .own_squad
                .bench
                .iter()
                .chain(setup.opp_squad.bench.iter())
                .filter(|p| !p.is_pc)
                .filter_map(|p| p.id)
                .map(|id| (id, (None, 0))),
        )
        .collect();
    let mut ms = ActiveMatchState {
        live,
        beats: Vec::new(),
        beat_idx: 0,
        realistic,
        shared_model,
        unified,
        pending_opportunity: None,
        opportunities: Vec::new(),
        team_observations: goat_core::match_model::MatchObservations::default(),
        shared_context,
        tick_minutes: 0,
        npc_observations: goat_core::match_model::MatchObservations::default(),
        headspace,
        pc_on_pitch: allow_pc
            && setup
                .sub_context
                .as_ref()
                .map(|c| !c.pc_starts_on_bench)
                .unwrap_or(true),
        pc_started_match: allow_pc
            && setup
                .sub_context
                .as_ref()
                .map(|c| !c.pc_starts_on_bench)
                .unwrap_or(true),
        sub_exhausted: !allow_pc,
        minutes_played: 0,
        last_on_minute: if allow_pc
            && setup
                .sub_context
                .as_ref()
                .map(|c| !c.pc_starts_on_bench)
                .unwrap_or(true)
        {
            Some(0)
        } else {
            None
        },
        sub_rng: setup.sub_context.as_ref().map(|c| GoatRng::new(c.seed)),
        opp_sub_rng: setup
            .sub_context
            .as_ref()
            .map(|c| GoatRng::new(c.seed ^ OPP_SUB_STREAM_SALT)),
        opp_subs_done: 0,
        opp_subs_on: Vec::new(),
        npc_stints,
        setup,
        minute: 0,
        possession,
        zone: PitchZone::Midfield,
        momentum: 0,
        player_output: 50,
        stamina: STARTING_STAMINA,
        goals_for: 0,
        goals_against: 0,
        yellow_cards: 0,
        red_card: false,
        moments: Vec::new(),
        goal_credits: Vec::new(),
        danger_duels_won: 0,
        danger_duels_lost: 0,
        danger_man_name: None,
        familiarity_xp: [Fixed::ZERO; NUM_ROLES],
        is_complete: false,
        final_result: None,
        current: None,
        force_reckless: false,
        response_ticks: 0,
        response_side: Possession::Opp,
    };
    if ms.live.is_some() {
        live::resume(&mut ms, rng);
    } else {
        run_until_decision(&mut ms, lib, rng);
    }
    ms
}

/// Advance the flow with the player's choice for the pending beat, then run on
/// until the next decision point or full time.
pub fn advance_beat(
    mut ms: ActiveMatchState,
    choice_idx: usize,
    lib: &BeatLibrary,
    rng: &mut impl RngSource,
) -> ActiveMatchState {
    if ms.live.is_some() {
        return advance_live(ms, choice_idx, rng);
    }
    let Some(beat) = ms.current.take() else {
        run_until_decision(&mut ms, lib, rng);
        return ms;
    };

    let choice_idx = choice_idx.min(beat.choices.len().saturating_sub(1));
    resolve_choice(&mut ms, &beat, choice_idx, lib, rng, 0);
    if ms.is_complete {
        return ms; // explicit legacy red-card stopping behavior
    }

    // Red mist: extreme frustration can produce a card without any tactical choice.
    if ms.pc_on_pitch && !ms.red_card {
        if let Some(card) = red_mist_roll(
            ms.headspace.frustration,
            ms.setup.player_aggression,
            ms.setup.dirty_rep,
            ms.setup.ref_personality,
            ms.yellow_cards,
            rng,
        ) {
            apply_card(&mut ms, card);
            if ms.is_complete {
                return ms;
            }
        }
        // Frustration injection: temper forces a reckless defend beat next tick.
        if ms.headspace.frustration > RECKLESS_FRUSTRATION && rng.next_range_u64(0, 9) < 3 {
            ms.force_reckless = true;
        }
    }

    ms.headspace
        .tick(ms.setup.player_attrs[AttrId::Composure as usize]);

    if ms.unified.is_some() {
        finish_pending_opportunity(&mut ms, lib, rng);
        if ms.minute >= FULL_TIME {
            finalize(&mut ms);
            return ms;
        }
    }
    run_until_decision(&mut ms, lib, rng);
    ms
}

/// Auto-play an entire match (skip-match / idle path).
pub fn auto_play_match(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> MatchResult {
    auto_play_model(lib, setup, rng, false)
}

/// Automatic play of the shared model, also used by noninteractive adapters.
pub fn auto_play_match_shared(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> MatchResult {
    auto_play_model(lib, setup, rng, true)
}

/// Diagnostic observer: run the detailed flow with eleven NPCs and no protagonist
/// decisions or substitutions. This isolates resolution effects from PC abilities.
pub fn observe_npc_match(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> MatchResult {
    observe_npc_match_with_context(
        lib,
        setup,
        goat_core::match_model::MatchContext {
            venue: goat_core::match_model::Venue::Neutral,
            ..Default::default()
        },
        rng,
    )
}

/// Observer with explicit venue and initial manpower; active default play remains
/// neutral with eleven players until adapters supply venue/availability inputs.
pub fn observe_npc_match_with_context(
    lib: &BeatLibrary,
    mut setup: MatchSetup,
    context: goat_core::match_model::MatchContext,
    rng: &mut impl RngSource,
) -> MatchResult {
    setup.sub_context = None;
    for player in &mut setup.own_squad.players {
        player.is_pc = false;
    }
    setup
        .own_squad
        .players
        .truncate(context.own_players.min(11) as usize);
    setup
        .opp_squad
        .players
        .truncate(context.opp_players.min(11) as usize);
    let ms = initialize_match(lib, setup, rng, true, false, context, None, None);
    ms.final_result
        .expect("NPC observer always runs to full time")
}

/// Version-5 interactive flow: protagonist decisions share the team's opportunities.
pub fn start_match_unified(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> ActiveMatchState {
    let options = UnifiedOptions::default();
    initialize_match(
        lib,
        setup,
        rng,
        true,
        true,
        options.context,
        Some(options),
        None,
    )
}

/// Version-5 default decision policy, also used by production skip-match adapters.
pub fn auto_play_match_unified(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
) -> MatchResult {
    auto_play_match_unified_with_options(lib, setup, UnifiedOptions::default(), rng)
}

/// Diagnostic policy/zone/chain ablations on the same version-5 engine.
pub fn auto_play_match_unified_with_options(
    lib: &BeatLibrary,
    setup: MatchSetup,
    options: UnifiedOptions,
    rng: &mut impl RngSource,
) -> MatchResult {
    let mut ms = initialize_match(
        lib,
        setup,
        rng,
        true,
        true,
        options.context,
        Some(options),
        None,
    );
    while !ms.is_complete {
        let idx = if options.first_choice {
            0
        } else {
            ms.current_beat()
                .map(|b| auto_pick_generated_choice(&b.choices, &ms.setup.player_attrs))
                .unwrap_or(0)
        };
        ms = advance_beat(ms, idx, lib, rng);
    }
    ms.final_result.expect("unified match finishes")
}

/// Observer counterpart of the version-5 opportunity ledger.
pub fn observe_npc_match_unified_with_context(
    lib: &BeatLibrary,
    mut setup: MatchSetup,
    context: goat_core::match_model::MatchContext,
    rng: &mut impl RngSource,
) -> MatchResult {
    setup.sub_context = None;
    for player in &mut setup.own_squad.players {
        player.is_pc = false;
    }
    setup
        .own_squad
        .players
        .truncate(context.own_players.min(11) as usize);
    setup
        .opp_squad
        .players
        .truncate(context.opp_players.min(11) as usize);
    let options = UnifiedOptions {
        context,
        ..Default::default()
    };
    let ms = initialize_match(lib, setup, rng, true, false, context, Some(options), None);
    ms.final_result.expect("unified observer finishes")
}

fn auto_play_model(
    lib: &BeatLibrary,
    setup: MatchSetup,
    rng: &mut impl RngSource,
    shared_model: bool,
) -> MatchResult {
    let mut ms = start_match_model(lib, setup, rng, shared_model);
    while !ms.is_complete {
        let choice_idx = ms
            .current_beat()
            .map(|b| {
                ms.live.as_ref().map_or_else(
                    || auto_pick_generated_choice(&b.choices, &ms.setup.player_attrs),
                    |p| p.pick(&ms, b),
                )
            })
            .unwrap_or(0);
        ms = advance_beat(ms, choice_idx, lib, rng);
    }
    let fallback = build_result(&ms);
    ms.final_result.unwrap_or(fallback)
}

// ── The flow ──────────────────────────────────────────────────────────────────

fn advance_live(
    mut ms: ActiveMatchState,
    choice_idx: usize,
    rng: &mut impl RngSource,
) -> ActiveMatchState {
    let Some(beat) = ms.current_beat().cloned() else {
        return ms;
    };
    if choice_idx >= beat.choices.len() {
        return ms;
    }
    let choice = &beat.choices[choice_idx];

    let goals_behind = ms.goals_against as i32 - ms.goals_for as i32;
    let minutes_remaining = 90u32.saturating_sub(ms.current_minute());
    let desp_mod = Headspace::desperation_mod(
        goals_behind,
        minutes_remaining,
        ms.setup.player_attrs[AttrId::Composure as usize],
    );

    let action = ms.live.as_ref().unwrap().actions[choice_idx];
    let success = action.certain()
        || resolve_contest(
            ms.setup.player_attrs[choice.primary as usize],
            choice.difficulty,
            &ms.headspace,
            ms.stamina,
            desp_mod,
            rng,
        );

    let outcome = if success {
        &choice.success
    } else {
        &choice.failure
    };

    ms.player_output = (ms.player_output + outcome.output_delta as i32).clamp(0, 100);
    ms.headspace.apply(
        &outcome.headspace,
        ms.setup.player_attrs[AttrId::Composure as usize],
    );
    let stamina_cost = Fixed::from_int((BASE_STAMINA_COST + outcome.stamina_cost) as i32);
    ms.stamina = (ms.stamina - stamina_cost).clamp(Fixed::ZERO, STARTING_STAMINA);

    // Capture the score BEFORE this beat's own event lands (BL5.2): a decisive
    // moment is judged against the score it broke, not the score it created.
    let goals_for_before = ms.goals_for;
    let goals_against_before = ms.goals_against;

    if let Some(ev) = outcome.score_event {
        match ev {
            ScoreEvent::GoalFor | ScoreEvent::AssistFor => ms.goals_for += 1,
            ScoreEvent::GoalAgainst => ms.goals_against += 1,
        }
        ms.goal_credits.push(GoalCredit {
            event: ev,
            scorer: if ev == ScoreEvent::GoalFor {
                GoalActor::Pc
            } else {
                GoalActor::Npc(None)
            },
            assist: (ev == ScoreEvent::AssistFor).then_some(GoalActor::Pc),
        });
    }

    if !action.social() {
        award_familiarity_xp(&mut ms, choice.primary);
    }

    ms.moments.push(MomentSummary {
        beat_id: beat.situation_id.clone(),
        minute: ms.current_minute(),
        choice_idx,
        success,
        setup_text: beat.setup.clone(),
        outcome_text: outcome.text.clone(),
        goal_event: outcome.score_event,
        is_action: true,
        goals_for_before,
        goals_against_before,
        success_event: choice.success.score_event,
        failure_event: choice.failure.score_event,
    });

    ms.beat_idx += 1;
    if let Some(risk) = action.risk(success) {
        match resolve_card(
            &risk,
            ms.setup.player_aggression,
            ms.headspace.frustration,
            ms.setup.dirty_rep,
            ms.setup.ref_personality,
            ms.yellow_cards,
            rng,
        ) {
            Some(DisciplineEvent::YellowCard) => ms.yellow_cards += 1,
            Some(DisciplineEvent::RedCard) => {
                ms.red_card = true;
                ms.minutes_played = ms.current_minute();
                ms.pc_on_pitch = false;
                live::resume(&mut ms, rng);
                return ms;
            }
            None => {}
        }
    }
    live::react(&mut ms, action, success, rng);
    ms
}

/// Run tick after tick until the PC is involved (a beat waits for a decision)
/// or the match ends.
fn run_until_decision(ms: &mut ActiveMatchState, lib: &BeatLibrary, rng: &mut impl RngSource) {
    while !ms.is_complete && ms.current.is_none() {
        tick(ms, lib, rng);
    }
}

fn tick(ms: &mut ActiveMatchState, lib: &BeatLibrary, rng: &mut impl RngSource) {
    // 1. Clock.
    let previous_minute = ms.minute;
    ms.minute = (ms.minute + rng.next_range_u32(TICK_MIN_MINUTES, TICK_MAX_MINUTES)).min(FULL_TIME);
    ms.tick_minutes = ms.minute - previous_minute;

    // 1.5 Substitutions (PA2 M4): side-stream rolls only — never the match RNG.
    if ms.realistic.is_some() {
        // Hit legal roster decision boundaries exactly in the new model only.
        for boundary in [30, 45, 60, 75, 85, 90] {
            if previous_minute < boundary && ms.minute > boundary {
                ms.minute = boundary;
                break;
            }
        }
        ms.tick_minutes = ms.minute - previous_minute;
        dated_roster_tick(ms, previous_minute);
    } else {
        maybe_substitute(ms);
        maybe_opp_substitute(ms);
    }

    // 2. Momentum decays toward zero; the conceding side's surge winds down.
    ms.momentum -= ms.momentum / MOMENTUM_DECAY_DIV;
    ms.response_ticks = ms.response_ticks.saturating_sub(1);

    // 3. Possession battle.
    let mut share = if ms.shared_model {
        shared_possession_share(
            &manpower_profile(
                &ms.setup.own_profile,
                ms.shared_context
                    .own_players
                    .saturating_sub(u8::from(ms.red_card)),
            ),
            &manpower_profile(&ms.setup.opp_profile, ms.shared_context.opp_players),
            ms.momentum,
        )
    } else {
        possession_share(
            ms.setup.own_profile.midfield,
            ms.setup.opp_profile.midfield,
            ms.momentum,
            ms.goals_for as i32 - ms.goals_against as i32,
        )
    } as i32;
    if !ms.shared_model && ms.response_ticks > 0 {
        share += match ms.response_side {
            Possession::Own => RESPONSE_SHARE_PCT,
            Possession::Opp => -RESPONSE_SHARE_PCT,
        };
    }
    let share = share.clamp(SHARE_MIN, SHARE_MAX) as u64;
    ms.possession = if rng.next_range_u64(1, 100) <= share {
        Possession::Own
    } else {
        Possession::Opp
    };

    if ms.unified.is_some() {
        use goat_core::match_model::{allocate_opportunity, AttackContext, Venue};
        let own = ms.possession == Possession::Own;
        let side = usize::from(!own);
        let opportunity = allocate_opportunity(
            side as u8,
            AttackContext {
                minutes: ms.tick_minutes,
                home: ms.shared_context.venue == if own { Venue::Home } else { Venue::Away },
                players: if own {
                    ms.shared_context
                        .own_players
                        .saturating_sub(u8::from(ms.red_card))
                } else {
                    ms.shared_context.opp_players
                },
            },
            rng,
        );
        ms.team_observations.attacking_minutes[side] += opportunity.minutes;
        ms.team_observations.chances[side] += u32::from(opportunity.created);
        ms.pending_opportunity = Some(opportunity);
    }

    // 4. Zone drift for the possessing side.
    drift_zone(ms, rng);

    // 5. Frustration override: a reckless beat hijacks the tick (on-pitch only).
    if ms.pc_on_pitch && ms.force_reckless {
        ms.force_reckless = false;
        if ms.unified.is_none() {
            ms.possession = Possession::Opp;
        }
        ms.zone = PitchZone::Defense;
        let lens = make_lens(ms);
        let (sf, sa) = mercy_flags(ms);
        if let Some(beat) = lib.build_beat(&lens, ms.setup.player_role, &ms.setup, sf, sa, rng) {
            if let Some(beat) = eligible_unified_beat(ms, beat) {
                ms.current = Some(beat);
                return;
            }
        }
    }

    // 6. Player involvement — the camera (and the ball) comes to the protagonist.
    //    Only while he is actually on the pitch (PA2 M4).
    if ms.pc_on_pitch && involved(ms, rng) {
        let role = ms.setup.player_role;
        // Pull the action to his zone most of the time; possession follows the
        // role's natural side (a forward is found up front, a defender is mostly
        // found stopping the opposition). When chasing the game, the team looks
        // for him even more.
        let pull = ZONE_PULL_PCT
            + if ms.goals_for < ms.goals_against {
                TRAIL_ZONE_PULL_BONUS
            } else {
                0
            };
        if ms.unified.is_none_or(|o| o.zone_pull) && rng.next_range_u64(1, 100) <= pull as u64 {
            ms.zone = ROLE_ZONE[role as usize];
            if ms.unified.is_none() {
                match ROLE_POSITION_FAMILY[role as usize] {
                    PositionFamily::Forward => ms.possession = Possession::Own,
                    PositionFamily::Defender => {
                        if rng.next_range_u64(1, 100) <= DEF_PULL_OPP_PCT as u64 {
                            ms.possession = Possession::Opp;
                        }
                    }
                    PositionFamily::Midfielder => {}
                }
            }
        }
        let lens = make_lens(ms);
        let (sf, sa) = mercy_flags(ms);
        if let Some(beat) = lib.build_beat(&lens, ms.setup.player_role, &ms.setup, sf, sa, rng) {
            if let Some(beat) = eligible_unified_beat(ms, beat) {
                ms.current = Some(beat);
                return;
            }
        }
    }

    // 7. The world moves on without the PC: commentary + possible goal.
    auto_beat(ms, lib, rng);

    if ms.minute >= FULL_TIME {
        finalize(ms);
    }
}

/// Mercy flags for beat building: suppress goal outcomes for a side already
/// leading by MERCY_LEAD or more.
fn mercy_flags(ms: &ActiveMatchState) -> (bool, bool) {
    if ms.unified.is_some() {
        return (false, false);
    }
    (
        ms.goals_for >= ms.goals_against + MERCY_LEAD,
        ms.goals_against >= ms.goals_for + MERCY_LEAD,
    )
}

// ── Substitutions (PA2 M4) ────────────────────────────────────────────────────

/// Earliest minute the manager considers throwing a benched PC on.
const SUB_ON_EARLIEST: u32 = 50;
/// Base sub-on chance per tick (percent) once the window opens.
const SUB_ON_BASE: u32 = 12;
/// Extra sub-on chance per goal behind (cap 3) — chasing managers act earlier.
const SUB_ON_TRAIL: u32 = 8;
/// Earliest minute a misfiring starter can be hooked.
const SUB_HOOK_EARLIEST: u32 = 55;
/// Hook chance per tick once the output is below the manager's threshold.
const SUB_HOOK_CHANCE: u32 = 12;
/// Post-injury cameo: earliest minute for the "find his legs" run-out.
const SUB_CAMEO_EARLIEST: u32 = 80;

/// Push a non-action commentary moment (sub on/off) into the feed.
fn push_sub_moment(ms: &mut ActiveMatchState, text: String) {
    ms.moments.push(MomentSummary {
        beat_id: "sub".to_string(),
        minute: ms.minute,
        choice_idx: 0,
        success: false,
        setup_text: text.clone(),
        outcome_text: text,
        goal_event: None,
        is_action: false,
        goals_for_before: ms.goals_for,
        goals_against_before: ms.goals_against,
        success_event: None,
        failure_event: None,
    });
}

fn sub_pc_on(ms: &mut ActiveMatchState, text: &str) {
    ms.pc_on_pitch = true;
    ms.last_on_minute = Some(ms.minute);
    push_sub_moment(ms, text.to_string());
}

fn sub_pc_off(ms: &mut ActiveMatchState, text: &str) {
    ms.pc_on_pitch = false;
    if let Some(on) = ms.last_on_minute.take() {
        ms.minutes_played += ms.minute.saturating_sub(on);
    }
    ms.sub_exhausted = true;
    push_sub_moment(ms, text.to_string());
}

/// The manager's substitution decision, evaluated once per tick on the
/// SIDE-STREAM RNG (`sub_rng`) — the match RNG never sees these rolls, so the
/// underlying match is identical with or without the substitution layer.
fn maybe_substitute(ms: &mut ActiveMatchState) {
    let (Some(ctx), Some(srng)) = (&ms.setup.sub_context, ms.sub_rng.as_mut()) else {
        return;
    };
    let minute = ms.minute;
    if ms.pc_on_pitch {
        // Hook rule: starters only, playing below the manager's bar.
        if ms.pc_started_match && minute >= SUB_HOOK_EARLIEST {
            let threshold = 45 + (50 - ctx.manager_patience) / 10 - (ctx.manager_trust - 50) / 10;
            if ms.player_output < threshold && srng.next_range_u32(1, 100) <= SUB_HOOK_CHANCE {
                sub_pc_off(
                    ms,
                    "Your number goes up. The manager has seen enough — you're coming off.",
                );
            }
        }
        return;
    }
    if ms.sub_exhausted {
        return;
    }
    // Post-injury cameo: gentle closing minutes, whatever the scoreline.
    // A returning player is NEVER thrown on earlier by the normal rule — the
    // manager is protecting his fitness (Tùng's locked note).
    if ctx.pc_returning_from_injury {
        if minute >= SUB_CAMEO_EARLIEST {
            sub_pc_on(
                ms,
                "Gentle minutes to find your legs again — you're on for the closing stages.",
            );
        }
        return;
    }
    if minute < SUB_ON_EARLIEST {
        return;
    }
    let behind = (ms.goals_against as i32 - ms.goals_for as i32).clamp(0, 3) as u32;
    let lead = ms.goals_for as i32 - ms.goals_against as i32;
    let mut chance = (SUB_ON_BASE + behind * SUB_ON_TRAIL) as i32 + (ctx.manager_trust - 50) / 5;
    if lead >= 2 {
        chance /= 2; // comfortable lead — the manager rests him
    }
    // Guarantees: chasing sides act by 72', level games by 78', anything but a
    // big lead by 84'. A comfortable lead to the end can mean a DNP.
    if (minute >= 72 && behind > 0) || (minute >= 78 && lead == 0) || (minute >= 84 && lead <= 1) {
        chance = 100;
    }
    if chance > 0 && srng.next_range_u32(1, 100) <= chance.max(1) as u32 {
        sub_pc_on(ms, "The board goes up — your number. You're on.");
    }
}

// ── Opposition substitutions (PA2 M4 follow-up) ──────────────────────────────
//
// Deliberately crude — the opposition stays "đại đại": no trust, no favor, no
// manager personality. A chasing manager hooks his weakest starter for the
// best same-position man on his bench. The swap mutates `opp_squad`, so the
// new man shows up in later contest matchups (A.5), commentary names, and —
// via his population id — goal credits, exactly like a starter.

/// Salt deriving the opposition sub stream from the PC's sub seed.
const OPP_SUB_STREAM_SALT: u64 = 0x0FF0_51DE_5EED_5EED;
/// Earliest minute a trailing opposition manager reaches for his bench.
const OPP_SUB_EARLIEST: u32 = 60;
/// Base opposition-sub chance per tick (percent) once the window opens.
const OPP_SUB_BASE: u32 = 10;
/// Extra chance per goal the opposition is behind (cap 3).
const OPP_SUB_TRAIL: u32 = 8;
/// Maximum opposition substitutions per match.
const OPP_SUB_MAX: u8 = 2;
/// A chasing manager has always acted by this minute.
const OPP_SUB_LATEST: u32 = 82;

/// The opposition manager's substitution decision: once per tick on its own
/// side-stream, only while his side is trailing and only if the sheet actually
/// carries a bench (the live game; harnesses/golden have none → no-op).
fn maybe_opp_substitute(ms: &mut ActiveMatchState) {
    let Some(srng) = ms.opp_sub_rng.as_mut() else {
        return;
    };
    if ms.minute < OPP_SUB_EARLIEST || ms.opp_subs_done >= OPP_SUB_MAX {
        return;
    }
    let behind = (ms.goals_for as i32 - ms.goals_against as i32).clamp(0, 3) as u32;
    if behind == 0 || ms.setup.opp_squad.bench.is_empty() {
        return;
    }
    let chance = if ms.minute >= OPP_SUB_LATEST {
        100
    } else {
        OPP_SUB_BASE + behind * OPP_SUB_TRAIL
    };
    if srng.next_range_u32(1, 100) > chance {
        return;
    }
    // Weakest starter off — but only if the bench holds a man in his position
    // group; otherwise try the next-weakest, and so on.
    let mut starters: Vec<usize> = (0..ms.setup.opp_squad.players.len()).collect();
    starters.sort_by_key(|&i| {
        ms.setup.opp_squad.players[i]
            .attrs
            .iter()
            .map(|a| a.to_int() as i64)
            .sum::<i64>()
    });
    let swap = starters.into_iter().find_map(|off| {
        let pos = ms.setup.opp_squad.players[off].position;
        ms.setup.opp_squad.best_bench_at(pos).map(|on| (off, on))
    });
    if let Some((off, on)) = swap {
        let on_p = ms.setup.opp_squad.bench.remove(on);
        if let Some(id) = ms.setup.opp_squad.players[off].id {
            if let Some((start, total)) = ms.npc_stints.get_mut(&id) {
                if let Some(start) = start.take() {
                    *total += ms.minute.saturating_sub(start);
                }
            }
        }
        if let Some(id) = on_p.id {
            ms.npc_stints.insert(id, (Some(ms.minute), 0));
        }
        if let Some(id) = on_p.id {
            ms.opp_subs_on.push(id);
        }
        let off_p = std::mem::replace(&mut ms.setup.opp_squad.players[off], on_p);
        ms.opp_subs_done += 1;
        push_sub_moment(
            ms,
            format!(
                "Substitution for {}: {} replaces {}.",
                ms.setup.opp_name, ms.setup.opp_squad.players[off].name, off_p.name
            ),
        );
    }
}

/// A goal was just scored: the conceding side surges for the next few ticks.
fn set_response_surge(ms: &mut ActiveMatchState, conceding_side: Possession) {
    ms.response_side = conceding_side;
    ms.response_ticks = RESPONSE_TICKS;
}

/// Soft-capped rating movement: deltas shrink as output nears the 0/100 rails,
/// so ratings taper off instead of piling up at the ceiling. The positive
/// factor is 0.875 at output 50 and falls linearly to 0 at 100 — the old
/// asymptote at 200 let strong PCs grind out a 100 via the ±1 minimum, piling
/// 2% of star matches onto the top clamp. The ±1 floor now only applies in the
/// mid band (10..=90); near the rails a beat can be a no-op, which is exactly
/// what makes 100 a rare, earned rating.
fn apply_output_delta(output: i32, delta: i32) -> i32 {
    let scaled = if delta >= 0 {
        (delta * (100 - output) * 7 + 200) / 400
    } else {
        (delta * (output + 50) * 3 - 200) / 400
    };
    // Keep at least ±1 of movement in the mid band so a beat never feels like
    // a no-op; near the rails, rounding to 0 is the taper working as intended.
    let scaled = if delta != 0 && scaled == 0 && (10..=90).contains(&output) {
        delta.signum()
    } else {
        scaled
    };
    (output + scaled).clamp(0, 100)
}

/// Possession share for the own team, in percent. Includes the score effect:
/// the trailing side sees more of the ball (desperation football), capped at
/// ±TRAIL_SHARE_GOALS goals of difference.
// Numerical shortage lowers midfield coverage and defensive coverage. Attack
// creation gets the same shortage separately through AttackContext::players.
fn manpower_profile(profile: &TacticalProfile, players: u8) -> TacticalProfile {
    let mut effective = *profile;
    let lines = goat_core::match_model::available_lines(
        goat_core::match_model::TeamLines {
            attack: profile.attack,
            midfield: profile.midfield,
            defense: profile.defense,
        },
        players,
    );
    effective.midfield = lines.midfield;
    effective.defense = lines.defense;
    effective
}

fn shared_possession_share(own: &TacticalProfile, opp: &TacticalProfile, momentum: i32) -> u64 {
    use goat_core::match_model::{possession_per_1000, TeamLines};
    let lines = |p: &TacticalProfile| TeamLines {
        attack: p.attack,
        midfield: p.midfield,
        defense: p.defense,
    };
    (possession_per_1000(lines(own), lines(opp)) as i32 / 10 + momentum / MOMENTUM_SHARE_DIV)
        .clamp(SHARE_MIN, SHARE_MAX) as u64
}

fn possession_share(own_mid: u8, opp_mid: u8, momentum: i32, goal_diff: i32) -> u64 {
    let trail = (-goal_diff).clamp(-TRAIL_SHARE_GOALS, TRAIL_SHARE_GOALS) * TRAIL_SHARE_PCT;
    let share = 50
        + (own_mid as i32 - opp_mid as i32) / MIDFIELD_SHARE_DIV
        + momentum / MOMENTUM_SHARE_DIV
        + trail;
    share.clamp(SHARE_MIN, SHARE_MAX) as u64
}

/// Move the ball one step toward the possessing side's attack (or back).
fn drift_zone(ms: &mut ActiveMatchState, rng: &mut impl RngSource) {
    let (att, def) = match ms.possession {
        Possession::Own => (ms.setup.own_profile.attack, ms.setup.opp_profile.defense),
        Possession::Opp => (ms.setup.opp_profile.attack, ms.setup.own_profile.defense),
    };
    let advance_pct = ZONE_ADVANCE_BASE + (att as i32 - def as i32) / 2;
    let advance = rng.next_range_u64(1, 100) <= advance_pct.clamp(5, 95) as u64;

    ms.zone = match (ms.possession, ms.zone, advance) {
        // Own ball: push toward their third; zones are sticky on failure.
        (Possession::Own, PitchZone::Defense, true) => PitchZone::Midfield,
        (Possession::Own, PitchZone::Midfield, true) => wide_or_central(&ms.setup.own_profile, rng),
        (Possession::Own, PitchZone::AttackWide, true) => PitchZone::AttackCentral,
        (Possession::Own, PitchZone::AttackCentral, true) => PitchZone::AttackCentral,
        (Possession::Own, _, false) => ms.zone,
        // Opp ball (their attack is our third): press into our defense.
        (Possession::Opp, PitchZone::Midfield, true) => PitchZone::Defense,
        (Possession::Opp, PitchZone::AttackWide | PitchZone::AttackCentral, true) => {
            PitchZone::Defense
        }
        (Possession::Opp, _, false) => ms.zone,
        // Opp already deep: stays camped regardless.
        (Possession::Opp, PitchZone::Defense, true) => PitchZone::Defense,
    };
}

/// Wing-play weight decides whether an attack develops wide or centrally.
fn wide_or_central(profile: &TacticalProfile, rng: &mut impl RngSource) -> PitchZone {
    let wide_pct =
        (profile.wing_play as u64 * 100) / (profile.wing_play + profile.possession + 1) as u64;
    if rng.next_range_u64(1, 100) <= wide_pct {
        PitchZone::AttackWide
    } else {
        PitchZone::AttackCentral
    }
}

/// Does the PC get into this tick's action? Base rate plus quality — better
/// players find the ball (stars bend the game toward them). When the team is
/// trailing, the ball is funnelled to the protagonist.
fn involved(ms: &ActiveMatchState, rng: &mut impl RngSource) -> bool {
    let role = ms.setup.player_role;
    let rating = role_rating(
        &ms.setup.player_attrs,
        role,
        ms.setup.player_familiarity[role as usize],
    )
    .to_int();
    let mut chance =
        INVOLVE_BASE.saturating_add(((rating - 50) / 2).clamp(0, INVOLVE_QUALITY_CAP) as u32);
    if ms.goals_for < ms.goals_against {
        chance = chance.saturating_add(TRAIL_INVOLVE_BONUS);
    }
    rng.next_range_u64(1, 100) <= chance as u64
}

/// Scoring choices require the interval's allocated opening and matching side.
fn eligible_unified_beat(ms: &ActiveMatchState, mut beat: GeneratedBeat) -> Option<GeneratedBeat> {
    if ms.unified.is_some() {
        beat.choices.retain(|choice| {
            let events = [choice.success.score_event, choice.failure.score_event];
            if events.iter().all(Option::is_none) {
                return true;
            }
            let Some(opportunity) = ms.pending_opportunity else {
                return false;
            };
            opportunity.created
                && events.iter().flatten().all(|event| {
                    opportunity.side
                        == match event {
                            ScoreEvent::GoalFor | ScoreEvent::AssistFor => 0,
                            ScoreEvent::GoalAgainst => 1,
                        }
                })
                && !(events[0].is_some() && events[1].is_some())
        });
    }
    (!beat.choices.is_empty()).then_some(beat)
}

fn close_opportunity(
    ms: &mut ActiveMatchState,
    mut opportunity: goat_core::match_model::TeamOpportunity,
    actor: GoalActor,
    goal: bool,
    quality: Fixed,
    execution_success: Option<bool>,
) {
    opportunity.quality = quality;
    let side = opportunity.side as usize;
    ms.team_observations.goals[side] += u32::from(goal);
    if matches!(actor, GoalActor::Npc(_)) {
        ms.npc_observations.attacking_minutes[side] += opportunity.minutes;
        ms.npc_observations.chances[side] += u32::from(opportunity.created);
        ms.npc_observations.goals[side] += u32::from(goal);
    }
    ms.opportunities.push(ResolvedOpportunity {
        minute: ms.minute,
        opportunity,
        actor,
        execution_success,
        goal,
    });
}

fn finish_pending_opportunity(
    ms: &mut ActiveMatchState,
    lib: &BeatLibrary,
    rng: &mut impl RngSource,
) {
    if let Some(opportunity) = ms.pending_opportunity {
        let side = if ms.possession == Possession::Own {
            0
        } else {
            1
        };
        if opportunity.created && opportunity.side != side {
            ms.pending_opportunity = None;
            close_opportunity(ms, opportunity, GoalActor::Pc, false, Fixed::ONE, None);
        } else {
            auto_beat(ms, lib, rng);
        }
    }
}

// Semantic pressure changes the quality of the existing chance, not its count.
const OPPORTUNITY_PRESSURE_PER_POINT: i32 = 5;
const EXECUTION_QUALITY_SWING: Fixed = Fixed::raw(200);
const OPPORTUNITY_QUALITY_MIN: i32 = 500;
const OPPORTUNITY_QUALITY_MAX: i32 = 1500;
fn unified_scoring_contest(
    ms: &ActiveMatchState,
    choice: &GeneratedChoice,
    context_mod: i32,
    execution_success: bool,
) -> Option<(bool, Fixed)> {
    let opportunity = ms.pending_opportunity?;
    if !opportunity.created {
        return None;
    }
    use goat_core::match_model::conversion_per_1000;
    let attr = ms.setup.player_attrs[choice.primary as usize]
        .to_int()
        .clamp(1, 99) as u8;
    let stamina_mod = if ms.stamina.to_int() < 30 {
        (ms.stamina.to_int() - 30) / 2
    } else {
        0
    };
    let modifiers = ms.headspace.contest_mod() + stamina_mod + context_mod;
    if choice.success.score_event.is_some() {
        let defense =
            manpower_profile(&ms.setup.opp_profile, ms.shared_context.opp_players).defense;
        let quality = Fixed::raw(
            (1000
                + (defense as i32 - choice.difficulty as i32 + modifiers)
                    * OPPORTUNITY_PRESSURE_PER_POINT)
                .clamp(OPPORTUNITY_QUALITY_MIN, OPPORTUNITY_QUALITY_MAX),
        );
        let quality = quality
            * (if execution_success {
                Fixed::ONE + EXECUTION_QUALITY_SWING
            } else {
                Fixed::ONE - EXECUTION_QUALITY_SWING
            });
        Some((
            opportunity.conversion_roll < conversion_per_1000(attr, defense, quality),
            quality,
        ))
    } else if choice.failure.score_event.is_some() {
        let attack = ms.setup.opp_profile.attack;
        let quality = Fixed::raw(
            (1000
                + (choice.difficulty as i32 - attack as i32 - modifiers)
                    * OPPORTUNITY_PRESSURE_PER_POINT)
                .clamp(OPPORTUNITY_QUALITY_MIN, OPPORTUNITY_QUALITY_MAX),
        );
        let quality = quality
            * (if execution_success {
                Fixed::ONE - EXECUTION_QUALITY_SWING
            } else {
                Fixed::ONE + EXECUTION_QUALITY_SWING
            });
        Some((
            opportunity.conversion_roll >= conversion_per_1000(attack, attr, quality),
            quality,
        ))
    } else {
        None
    }
}

/// NPC commentary and finishing; unified play consumes the reserved opportunity.
fn auto_beat(ms: &mut ActiveMatchState, lib: &BeatLibrary, rng: &mut impl RngSource) {
    let (possession, zone) = (ms.possession, ms.zone);
    let (beat_id, mut text, opp_name, scorer_name, assist_name, scorer_actor) = {
        let situation = {
            let lens = make_lens(ms);
            lib.pick_situation(&lens, rng)
        };
        // M2 cast for this tick's commentary: the opponent in frame, plus the
        // possessing side's scorer/assist names (drawn even when no goal
        // follows, so the draw sequence stays fixed).
        let (os, ot) = (&ms.setup.own_squad, &ms.setup.opp_squad);
        let on = pick_matchup(ot, possession, zone, rng)
            .map(|i| ot.players[i].name.clone())
            .unwrap_or_else(|| "their man".into());
        let acting = match possession {
            Possession::Own => os,
            Possession::Opp => ot,
        };
        let scorer_pick = acting.pick_teammate(rng);
        let scorer_actor = GoalActor::Npc(scorer_pick.and_then(|p| p.id));
        let sc = scorer_pick
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "a teammate".into());
        let as_ = acting
            .pick_teammate(rng)
            .map(|p| p.name.clone())
            .unwrap_or_else(|| "a teammate".into());
        let id = situation.map(|s| s.id.clone()).unwrap_or_default();
        let text = situation
            .map(|s| fill_slots(&s.text, &on, &sc, &as_))
            .unwrap_or_default();
        (id, text, on, sc, as_, scorer_actor)
    };

    let attacking = matches!(
        (ms.possession, ms.zone),
        (Possession::Own, PitchZone::AttackWide)
            | (Possession::Own, PitchZone::AttackCentral)
            | (Possession::Opp, PitchZone::Defense)
    );
    let mut goal_event = None;
    // Score going into this commentary moment (BL5.2 before-fields; commentary
    // moments are never decisive, but keep the record accurate for the recap).
    let goals_for_before = ms.goals_for;
    let goals_against_before = ms.goals_against;
    if attacking || ms.shared_model {
        let (att, def) = match ms.possession {
            Possession::Own => (ms.setup.own_profile.attack, ms.setup.opp_profile.defense),
            Possession::Opp => (ms.setup.opp_profile.attack, ms.setup.own_profile.defense),
        };
        let p = AUTO_GOAL_SCALE as u64 * att as u64 / (att as u64 + def as u64 + 1);
        // Mercy rule: the side already leading gets its goal chance dampened,
        // the side chasing gets a boost (desperation football).
        let diff = match ms.possession {
            Possession::Own => ms.goals_for as i64 - ms.goals_against as i64,
            Possession::Opp => ms.goals_against as i64 - ms.goals_for as i64,
        };
        let p = if diff > 0 {
            p * 100 / (100 + diff as u64 * MERCY_DAMPEN as u64)
        } else if diff < 0 {
            let behind = (-diff).min(3) as u64;
            let mut boost = behind * TRAIL_BOOST as u64;
            if ms.minute >= LATE_MINUTE {
                boost += behind * LATE_TRAIL_BOOST as u64;
            }
            p * (100 + boost) / 100
        } else if ms.minute >= LATE_MINUTE {
            // Level late: both sides chase the winner instead of settling.
            p * (100 + LATE_LEVEL_BOOST as u64) / 100
        } else {
            p
        };
        // Response surge: the side that just conceded is stung into a reply.
        let p = if ms.response_ticks > 0 && ms.possession == ms.response_side {
            p * (100 + RESPONSE_GOAL_BOOST) / 100
        } else {
            p
        };
        let scored = if ms.unified.is_some() {
            let opportunity = ms
                .pending_opportunity
                .take()
                .expect("one opportunity per tick");
            let (attack, defense) = match opportunity.side {
                0 => (
                    ms.setup.own_profile.attack,
                    manpower_profile(&ms.setup.opp_profile, ms.shared_context.opp_players).defense,
                ),
                _ => (
                    ms.setup.opp_profile.attack,
                    manpower_profile(
                        &ms.setup.own_profile,
                        ms.shared_context
                            .own_players
                            .saturating_sub(u8::from(ms.red_card)),
                    )
                    .defense,
                ),
            };
            let goal = opportunity.created
                && opportunity.conversion_roll
                    < goat_core::match_model::conversion_per_1000(
                        attack,
                        defense,
                        opportunity.quality,
                    );
            close_opportunity(
                ms,
                opportunity,
                scorer_actor,
                goal,
                opportunity.quality,
                None,
            );
            goal
        } else if ms.shared_model {
            use goat_core::match_model::{sample_attack, AttackContext, TeamLines};
            let lines = |profile: &TacticalProfile| TeamLines {
                attack: profile.attack,
                midfield: profile.midfield,
                defense: profile.defense,
            };
            let (own, opp) = match possession {
                Possession::Own => (
                    lines(&manpower_profile(
                        &ms.setup.own_profile,
                        ms.shared_context
                            .own_players
                            .saturating_sub(u8::from(ms.red_card)),
                    )),
                    lines(&manpower_profile(
                        &ms.setup.opp_profile,
                        ms.shared_context.opp_players,
                    )),
                ),
                Possession::Opp => (
                    lines(&manpower_profile(
                        &ms.setup.opp_profile,
                        ms.shared_context.opp_players,
                    )),
                    lines(&manpower_profile(
                        &ms.setup.own_profile,
                        ms.shared_context
                            .own_players
                            .saturating_sub(u8::from(ms.red_card)),
                    )),
                ),
            };
            // Detailed decisions account for PC opportunities separately; background
            // flow uses the same NPC attack kernel, without legacy mercy multipliers.
            let (chance, goal) = sample_attack(
                own,
                opp,
                AttackContext {
                    minutes: ms.tick_minutes,
                    home: match possession {
                        Possession::Own => {
                            ms.shared_context.venue == goat_core::match_model::Venue::Home
                        }
                        Possession::Opp => {
                            ms.shared_context.venue == goat_core::match_model::Venue::Away
                        }
                    },
                    players: match possession {
                        Possession::Own => ms
                            .shared_context
                            .own_players
                            .saturating_sub(u8::from(ms.red_card)),
                        Possession::Opp => ms.shared_context.opp_players,
                    },
                },
                rng,
            );
            let side = usize::from(possession == Possession::Opp);
            ms.npc_observations.attacking_minutes[side] += ms.tick_minutes;
            ms.npc_observations.chances[side] += u32::from(chance);
            ms.npc_observations.goals[side] += u32::from(goal);
            goal
        } else {
            rng.next_range_u64(1, 100) <= p.max(1)
        };
        if scored {
            let ev = match ms.possession {
                Possession::Own => ScoreEvent::GoalFor,
                Possession::Opp => ScoreEvent::GoalAgainst,
            };
            match ev {
                ScoreEvent::GoalFor | ScoreEvent::AssistFor => {
                    ms.goals_for += 1;
                    ms.momentum += MOMENTUM_GOAL;
                }
                ScoreEvent::GoalAgainst => {
                    ms.goals_against += 1;
                    ms.momentum -= MOMENTUM_GOAL;
                }
            }
            ms.momentum = ms.momentum.clamp(-MOMENTUM_MAX, MOMENTUM_MAX);
            // Kickoff: the conceding side restarts with the ball — and surges.
            ms.possession = match ev {
                ScoreEvent::GoalFor | ScoreEvent::AssistFor => Possession::Opp,
                ScoreEvent::GoalAgainst => Possession::Own,
            };
            ms.zone = PitchZone::Midfield;
            set_response_surge(ms, ms.possession);
            if let Some(t) = lib.pick_goal_text(ev, rng) {
                text = fill_slots(&t, &opp_name, &scorer_name, &assist_name);
            }
            goal_event = Some(ev);
            ms.goal_credits.push(GoalCredit {
                event: ev,
                scorer: scorer_actor,
                assist: None,
            });
        }
    }

    ms.moments.push(MomentSummary {
        beat_id,
        minute: ms.minute,
        choice_idx: 0,
        success: false,
        setup_text: text.clone(),
        outcome_text: text,
        goal_event,
        is_action: false,
        goals_for_before,
        goals_against_before,
        success_event: None,
        failure_event: None,
    });
}

/// Resolve one choice (player-made or auto-picked in a chain): contest, outcome
/// application, discipline, then any chained follow-up beats.
fn resolve_choice(
    ms: &mut ActiveMatchState,
    beat: &GeneratedBeat,
    choice_idx: usize,
    lib: &BeatLibrary,
    rng: &mut impl RngSource,
    chain_depth: u8,
) {
    let choice = &beat.choices[choice_idx.min(beat.choices.len() - 1)];

    let goals_behind = ms.goals_against as i32 - ms.goals_for as i32;
    let minutes_remaining = FULL_TIME.saturating_sub(ms.minute);
    let desp_mod = Headspace::desperation_mod(
        goals_behind,
        minutes_remaining,
        ms.setup.player_attrs[AttrId::Composure as usize],
    );
    let context_mod = desp_mod + ms.momentum / MOMENTUM_CONTEST_DIV;

    let execution_success = resolve_contest(
        ms.setup.player_attrs[choice.primary as usize],
        choice.difficulty,
        &ms.headspace,
        ms.stamina,
        context_mod,
        rng,
    );
    let scoring = if ms.unified.is_some() {
        unified_scoring_contest(ms, choice, context_mod, execution_success)
    } else {
        None
    };
    let success = scoring
        .map(|(success, _)| success)
        .unwrap_or(execution_success);
    let semantic_outcome = if success {
        &choice.success
    } else {
        &choice.failure
    };
    let mut resolved_outcome = (if execution_success {
        &choice.success
    } else {
        &choice.failure
    })
    .clone();
    if scoring.is_some() {
        resolved_outcome.score_event = semantic_outcome.score_event;
        resolved_outcome.text = semantic_outcome.text.clone();
        if semantic_outcome.score_event.is_none() && execution_success != success {
            resolved_outcome.text = if choice.success.score_event.is_some() {
                if choice
                    .success_credit
                    .is_some_and(|credit| credit.assist == Some(GoalActor::Pc))
                {
                    lib.raw.opportunity_text.delivery_unconverted.clone()
                } else {
                    lib.raw.opportunity_text.finish_unconverted.clone()
                }
            } else {
                lib.raw.opportunity_text.defence_unconverted.clone()
            };
        }
    }
    let outcome = &resolved_outcome;

    if let Some((_, quality)) = scoring {
        if let Some(opportunity) = ms.pending_opportunity.take() {
            close_opportunity(
                ms,
                opportunity,
                GoalActor::Pc,
                outcome.score_event.is_some(),
                quality,
                Some(execution_success),
            );
        }
    }

    // Danger-man duel accounting (counter-only — no RNG, no output effect).
    if let Some(name) = &beat.danger_man {
        if execution_success {
            ms.danger_duels_won += 1;
        } else {
            ms.danger_duels_lost += 1;
        }
        ms.danger_man_name = Some(name.clone());
    }

    ms.player_output = apply_output_delta(ms.player_output, outcome.output_delta as i32);
    {
        let mods = &ms.setup.staff_mods;
        let d = &outcome.headspace;
        // Club psychologist: amplify the good days, take the edge off the bad ones.
        let scaled = crate::beats::HeadspaceDelta {
            confidence: if d.confidence > 0 {
                d.confidence as i32 * mods.headspace_gain_pct / 1000
            } else {
                d.confidence as i32
            } as i8,
            frustration: if d.frustration > 0 {
                d.frustration as i32 * mods.frustration_gain_pct / 1000
            } else {
                d.frustration as i32
            } as i8,
            flow: if d.flow > 0 {
                d.flow as i32 * mods.headspace_gain_pct / 1000
            } else {
                d.flow as i32
            } as i8,
        };
        ms.headspace
            .apply(&scaled, ms.setup.player_attrs[AttrId::Composure as usize]);
    }
    let stamina_cost = Fixed::from_int(
        (BASE_STAMINA_COST + outcome.stamina_cost) as i32 * ms.setup.staff_mods.stamina_cost_pct
            / 1000,
    );
    ms.stamina = (ms.stamina - stamina_cost).clamp(Fixed::ZERO, STARTING_STAMINA);

    // Capture the score BEFORE this beat's own event lands (BL5.2): a decisive
    // moment is judged against the score it broke, not the score it created.
    let goals_for_before = ms.goals_for;
    let goals_against_before = ms.goals_against;

    if let Some(ev) = outcome.score_event {
        match ev {
            // An assist is still a goal for the PC's team — a teammate finished it.
            ScoreEvent::GoalFor | ScoreEvent::AssistFor => ms.goals_for += 1,
            ScoreEvent::GoalAgainst => ms.goals_against += 1,
        }
        let credit = if success {
            choice.success_credit
        } else {
            choice.failure_credit
        };
        if let Some(c) = credit {
            ms.goal_credits.push(c);
        }
        // Kickoff: the side that conceded restarts with the ball (real-football
        // rule — and a natural decoupler: PC goals hand the initiative to the
        // opposition, so a great PC game can still end in defeat).
        ms.possession = match ev {
            ScoreEvent::GoalFor | ScoreEvent::AssistFor => Possession::Opp,
            ScoreEvent::GoalAgainst => Possession::Own,
        };
        ms.zone = PitchZone::Midfield;
        set_response_surge(ms, ms.possession);
    }

    // The PC is 1 of 11 players: his outcomes move match momentum at half
    // strength, so a hot streak helps but doesn't run the whole game.
    ms.momentum = (ms.momentum + outcome.momentum_delta as i32 / PC_MOMENTUM_DIV)
        .clamp(-MOMENTUM_MAX, MOMENTUM_MAX);
    if ms.unified.is_none() || outcome.score_event.is_none() {
        if let Some(p) = outcome.possession_to {
            ms.possession = p;
        }
        if let Some(z) = outcome.zone_to {
            ms.zone = z;
        }
    }

    award_familiarity_xp(ms, choice.primary);

    ms.moments.push(MomentSummary {
        beat_id: beat.situation_id.clone(),
        minute: ms.minute,
        choice_idx,
        success,
        setup_text: beat.setup.clone(),
        outcome_text: outcome.text.clone(),
        goal_event: outcome.score_event,
        is_action: true,
        goals_for_before,
        goals_against_before,
        success_event: choice.success.score_event,
        failure_event: choice.failure.score_event,
    });

    // Discipline: foul review from the action's own foul data.
    if !ms.red_card && choice.foul_chance > 0 {
        let risk = FoulRisk {
            foul_chance: choice.foul_chance,
            serious: choice.foul_serious,
        };
        if let Some(card) = resolve_card(
            &risk,
            ms.setup.player_aggression,
            ms.headspace.frustration,
            ms.setup.dirty_rep,
            ms.setup.ref_personality,
            ms.yellow_cards,
            rng,
        ) {
            apply_card(ms, card);
            if ms.is_complete {
                return;
            }
        }
    }

    // Chain: the outcome springs an immediate follow-up beat (auto-resolved,
    // capped at CHAIN_MAX per tick so the player always gets control back).
    if let Some(chain_side) = outcome.chain {
        if (ms.unified.is_none() || outcome.score_event.is_none())
            && ms.unified.is_none_or(|o| o.chains)
            && chain_depth < CHAIN_MAX
            && !ms.red_card
            && ms.minute < FULL_TIME
        {
            ms.possession = chain_side;
            let lens = make_lens(ms);
            let (sf, sa) = mercy_flags(ms);
            if let Some(next) = lib.build_beat(&lens, ms.setup.player_role, &ms.setup, sf, sa, rng)
            {
                if let Some(next) = eligible_unified_beat(ms, next) {
                    let idx = if ms.unified.is_some_and(|o| o.first_choice) {
                        0
                    } else {
                        auto_pick_generated_choice(&next.choices, &ms.setup.player_attrs)
                    };
                    resolve_choice(ms, &next, idx, lib, rng, chain_depth + 1);
                }
            }
        }
    }
}

fn apply_card(ms: &mut ActiveMatchState, card: DisciplineEvent) {
    if let Some(live) = ms.realistic.as_mut() {
        live.cards.push(goat_core::discipline::NpcCardEvent {
            season: live.fixture.season,
            competition_id: live.fixture.competition,
            pop_idx: PC_MATCH_ID,
            fixture_id: live.fixture.workload_id,
            epoch_day: live.fixture.day,
            minute: ms.minute as u8,
            kind: match card {
                DisciplineEvent::YellowCard => 0,
                DisciplineEvent::RedCard if ms.yellow_cards > 0 => 1,
                DisciplineEvent::RedCard => 2,
            },
        });
    }
    match card {
        DisciplineEvent::YellowCard => ms.yellow_cards += 1,
        DisciplineEvent::RedCard => {
            ms.red_card = true;
            // Sent off: his minutes close here and he is done for the day.
            if ms.pc_on_pitch {
                ms.pc_on_pitch = false;
                if let Some(on) = ms.last_on_minute.take() {
                    ms.minutes_played += ms.minute.saturating_sub(on);
                }
                ms.sub_exhausted = true;
            }
            if ms.shared_model {
                // Dismissal is not a substitution: remove the PC without a replacement.
                ms.setup.own_squad.players.retain(|player| !player.is_pc);
                ms.current = None;
                ms.force_reckless = false;
                ms.sub_exhausted = true;
            } else {
                // Explicit legacy replay keeps its frozen stopping behavior.
                finalize(ms);
            }
        }
    }
}

fn finalize(ms: &mut ActiveMatchState) {
    ms.is_complete = true;
    ms.current = None;
    ms.final_result = Some(build_result(ms));
}

fn build_result(ms: &ActiveMatchState) -> MatchResult {
    // Close any open on-pitch stint (full time, or whatever stopped the match).
    let mut minutes = ms.minutes_played;
    if ms.pc_on_pitch {
        minutes += ms
            .current_minute()
            .saturating_sub(ms.last_on_minute.unwrap_or(0));
    }
    let minutes_played = minutes.min(FULL_TIME);
    // Linear opportunity weighting (PA2 M4, locked): a player can only move his
    // rating while on the pitch — the minutes he missed blend him back toward
    // the neutral 50. Gated on sub_context so harness/golden matches (always
    // 90') stay byte-identical even when a red card ends them early.
    let player_output = if ms.setup.sub_context.is_some() && minutes_played < FULL_TIME {
        50 + (ms.player_output - 50) * minutes_played as i32 / FULL_TIME as i32
    } else {
        ms.player_output
    };
    MatchResult {
        npc_cards: ms.realistic.as_ref().map_or_else(Vec::new, |live| {
            live.cards
                .iter()
                .filter(|c| c.pop_idx != PC_MATCH_ID)
                .copied()
                .collect()
        }),
        pc_cards: ms.realistic.as_ref().map_or_else(Vec::new, |live| {
            live.cards
                .iter()
                .filter(|c| c.pop_idx == PC_MATCH_ID)
                .copied()
                .collect()
        }),
        npc_substitutions: ms.realistic.as_ref().map_or_else(
            || [Vec::new(), Vec::new()],
            |live| {
                live.teams
                    .each_ref()
                    .map(|team| team.substitutions().to_vec())
            },
        ),
        keeper_ids: ms.realistic.as_ref().map_or([None, None], |live| {
            live.teams.each_ref().map(|team| team.keeper_id())
        }),
        team_observations: ms.team_observations,
        opportunities: ms.opportunities.clone(),
        npc_observations: ms.npc_observations,
        player_output,
        goals_for: ms.goals_for,
        goals_against: ms.goals_against,
        moments: ms.moments.clone(),
        familiarity_xp: ms.familiarity_xp,
        yellow_cards: ms.yellow_cards,
        red_card: ms.red_card,
        goal_credits: ms.goal_credits.clone(),
        minutes_played,
        opp_subs_on: ms.opp_subs_on.clone(),
        npc_minutes: if let Some(live) = &ms.realistic {
            live.teams
                .iter()
                .flat_map(|team| team.appearances().iter())
                .filter(|a| a.player != PC_MATCH_ID)
                .map(|a| goat_core::history::NpcMinutes {
                    pop_idx: a.player,
                    minutes: a.minutes,
                })
                .collect()
        } else {
            ms.npc_stints
                .iter()
                .map(
                    |(&pop_idx, &(start, total))| goat_core::history::NpcMinutes {
                        pop_idx,
                        minutes: (total + start.map_or(0, |start| ms.minute.saturating_sub(start)))
                            .min(FULL_TIME) as u16,
                    },
                )
                .collect()
        },
        danger_duels_won: ms.danger_duels_won,
        danger_duels_lost: ms.danger_duels_lost,
        danger_man_name: ms.danger_man_name.clone(),
    }
}

/// Form-input adjustment from the danger-man duels (Tùng-locked): a light
/// nudge on the per-match output that feeds the pc_form EMA — the PC who
/// keeps the danger man quiet in a defeat still gains a little, the PC the
/// danger man runs rings around loses a little extra. ±3 net duels × 2
/// points = ±6 max on a 0–100 input (≤0.9 form points after the 0.15 EMA).
pub fn danger_form_delta(duels_won: u8, duels_lost: u8) -> i32 {
    (duels_won as i32 - duels_lost as i32).clamp(-3, 3) * 2
}

fn award_familiarity_xp(ms: &mut ActiveMatchState, primary: AttrId) {
    let a = primary as usize;
    for (r, weights) in ROLE_WEIGHT_TABLE.iter().enumerate() {
        let xp = if weights[a] == W_KEY {
            FAM_MATCH_BONUS + FAM_XP_KEY_PER_WEEK
        } else if weights[a] == W_IMP {
            FAM_MATCH_BONUS + FAM_XP_IMP_PER_WEEK
        } else {
            Fixed::ZERO
        };
        if xp != Fixed::ZERO {
            ms.familiarity_xp[r] = ms.familiarity_xp[r] + xp;
        }
    }
}

// ── Lens & parsing helpers ────────────────────────────────────────────────────

fn make_lens(ms: &ActiveMatchState) -> FlowLens<'_> {
    let late = ms.minute >= LATE_MINUTE;
    let rel = match ms.goals_for.cmp(&ms.goals_against) {
        std::cmp::Ordering::Greater => Rel::Leading,
        std::cmp::Ordering::Less => Rel::Trailing,
        std::cmp::Ordering::Equal => Rel::Level,
    };
    let key = late && (ms.goals_for as i32 - ms.goals_against as i32).abs() <= 1;
    FlowLens {
        zone: ms.zone,
        side: ms.possession,
        context: MatchContext { rel, late, key },
        own: &ms.setup.own_profile,
        opp: &ms.setup.opp_profile,
        traits: &ms.setup.player_traits,
        setpiece_bonus: ms.setup.staff_mods.setpiece_bonus,
    }
}

fn parse_zone(s: &str) -> Option<PitchZone> {
    match s {
        "defense" => Some(PitchZone::Defense),
        "midfield" => Some(PitchZone::Midfield),
        "attack_wide" => Some(PitchZone::AttackWide),
        "attack_central" => Some(PitchZone::AttackCentral),
        _ => None, // "any"
    }
}

fn zone_str(z: PitchZone) -> &'static str {
    match z {
        PitchZone::Defense => "defense",
        PitchZone::Midfield => "midfield",
        PitchZone::AttackWide => "attack_wide",
        PitchZone::AttackCentral => "attack_central",
    }
}

fn parse_side(s: &str) -> Option<Possession> {
    match s {
        "attack" => Some(Possession::Own),
        "defend" => Some(Possession::Opp),
        _ => None, // "any"
    }
}

fn side_str(p: Possession) -> &'static str {
    match p {
        Possession::Own => "attack",
        Possession::Opp => "defend",
    }
}

fn parse_style(s: &str) -> Option<TacticalStyle> {
    match s {
        "pressing" => Some(TacticalStyle::Pressing),
        "possession" => Some(TacticalStyle::Possession),
        "counter" => Some(TacticalStyle::Counter),
        "wing_play" => Some(TacticalStyle::WingPlay),
        _ => None,
    }
}

fn role_family_str(f: PositionFamily) -> &'static str {
    match f {
        PositionFamily::Defender => "defender",
        PositionFamily::Midfielder => "midfielder",
        PositionFamily::Forward => "forward",
    }
}

/// Contest difficulty scaled by the opponent's relevant stat: attacking attrs
/// test against their defense, defensive attrs against their attack, everything
/// else against the midpoint. PA2 M2 (A.5): the specific matchup's real
/// counter-attrs blend 50/50 with the team line — a 90-rated CB is genuinely
/// harder to beat than his 60-rated partner. Set-piece attrs (FreeKickAcc,
/// Heading) get a flat reduction from the set-piece coach.
fn scaled_difficulty(
    base: u8,
    attr: AttrId,
    opp: &TacticalProfile,
    matchup: Option<&SquadPlayer>,
    setpiece_bonus: i32,
) -> u8 {
    let idx = attr as usize;
    let line = if DEFENDING_ATTRS.contains(&idx) {
        opp.attack as i32
    } else if SHOOTING_ATTRS.contains(&idx)
        || PASSING_ATTRS.contains(&idx)
        || DRIBBLING_ATTRS.contains(&idx)
    {
        opp.defense as i32
    } else {
        (opp.attack as i32 + opp.defense as i32) / 2
    };
    let stat = match matchup {
        Some(m) => (line + matchup_counter_stat(m, attr)) / 2,
        None => line,
    };
    let sp = if attr == AttrId::FreeKickAcc || attr == AttrId::Heading {
        setpiece_bonus
    } else {
        0
    };
    (base as i32 + (stat - 50) / OPP_DIFFICULTY_DIV - sp).clamp(1, 99) as u8
}

/// Mean of a player's attributes over the given groups (integer).
fn attr_group_mean(attrs: &[Fixed; NUM_ATTRS], groups: &[&[usize]]) -> i32 {
    let (sum, n) = groups.iter().fold((0i32, 0i32), |(s, n), g| {
        (
            s + g.iter().map(|&a| attrs[a].to_int()).sum::<i32>(),
            n + g.len() as i32,
        )
    });
    sum / n.max(1)
}

/// The individual counter-stat a matchup brings to a contest on this attr
/// (MATCH.md A.5): his defending tests our attacking attrs, his attacking
/// threat tests our defending attrs.
fn matchup_counter_stat(m: &SquadPlayer, attr: AttrId) -> i32 {
    let idx = attr as usize;
    if DEFENDING_ATTRS.contains(&idx) {
        attr_group_mean(&m.attrs, &[SHOOTING_ATTRS, DRIBBLING_ATTRS])
    } else if SHOOTING_ATTRS.contains(&idx)
        || PASSING_ATTRS.contains(&idx)
        || DRIBBLING_ATTRS.contains(&idx)
    {
        attr_group_mean(&m.attrs, &[DEFENDING_ATTRS])
    } else {
        attr_group_mean(
            &m.attrs,
            &[SHOOTING_ATTRS, DRIBBLING_ATTRS, DEFENDING_ATTRS],
        )
    }
}

/// Position group of the man opposite the PC: attacking PC meets their
/// defenders (midfield: their midfielders), defending PC meets their forwards.
fn matchup_position(side: Possession, zone: PitchZone) -> u8 {
    match (side, zone) {
        (Possession::Own, PitchZone::Midfield) => POS_MID,
        (Possession::Own, _) => POS_DEF,
        (Possession::Opp, PitchZone::Midfield) => POS_MID,
        (Possession::Opp, _) => POS_FWD,
    }
}

/// The pool of opposition indices the PC can be matched up against under this
/// lens: the natural position group, falling back to the whole squad when the
/// group is empty (or the sheet is stubbed thin).
fn matchup_pool(squad: &SquadSheet, side: Possession, zone: PitchZone) -> Vec<usize> {
    let group = squad.group(matchup_position(side, zone));
    if group.is_empty() {
        (0..squad.players.len()).collect()
    } else {
        group
    }
}

/// Draw the specific opponent matched up against the PC this beat, as an index
/// into `squad.players`; `None` only for an empty sheet.
fn pick_matchup(
    squad: &SquadSheet,
    side: Possession,
    zone: PitchZone,
    rng: &mut impl RngSource,
) -> Option<usize> {
    if squad.players.is_empty() {
        return None;
    }
    let pool = matchup_pool(squad, side, zone);
    Some(pool[rng.next_range_u64(0, pool.len() as u64 - 1) as usize])
}

/// Fill the commentary template slots with real names (M2).
fn fill_slots(text: &str, opponent: &str, scorer: &str, assist: &str) -> String {
    if !text.contains('{') {
        return text.to_string();
    }
    text.replace("{opponent}", opponent)
        .replace("{scorer}", scorer)
        .replace("{assist}", assist)
}

fn convert_outcome(raw: &RawOutcome) -> GeneratedOutcome {
    GeneratedOutcome {
        text: raw.text.clone(),
        output_delta: raw.output_delta,
        headspace: HeadspaceDelta {
            confidence: raw.confidence,
            frustration: raw.frustration,
            flow: raw.flow,
        },
        score_event: match raw.score_event.as_deref() {
            Some("goal_for") => Some(ScoreEvent::GoalFor),
            Some("assist_for") => Some(ScoreEvent::AssistFor),
            Some("goal_against") => Some(ScoreEvent::GoalAgainst),
            _ => None,
        },
        stamina_cost: raw.stamina_cost,
        momentum_delta: raw.momentum_delta,
        possession_to: raw.possession_to.as_deref().and_then(|s| match s {
            "own" => Some(Possession::Own),
            "opp" => Some(Possession::Opp),
            _ => None,
        }),
        zone_to: raw.zone_to.as_deref().and_then(parse_zone),
        chain: raw.chain.as_deref().and_then(parse_side),
    }
}

// ── Attribute string → AttrId ─────────────────────────────────────────────────

fn parse_attr(s: &str) -> Option<AttrId> {
    // Match against enum variant names (camelCase, no spaces).
    for (i, &name) in ATTR_NAMES.iter().enumerate() {
        // ATTR_NAMES uses spaces; also accept the no-space camelCase form.
        let no_space = name.replace(' ', "");
        if s == name || s == no_space {
            return AttrId::ALL.get(i).copied();
        }
    }
    // Direct enum name fallback (for JSON authored with variant names).
    match s {
        "Acceleration" => Some(AttrId::Acceleration),
        "SprintSpeed" => Some(AttrId::SprintSpeed),
        "Finishing" => Some(AttrId::Finishing),
        "LongShots" => Some(AttrId::LongShots),
        "ShotPower" => Some(AttrId::ShotPower),
        "Volleys" => Some(AttrId::Volleys),
        "Penalties" => Some(AttrId::Penalties),
        "ShortPassing" => Some(AttrId::ShortPassing),
        "LongPassing" => Some(AttrId::LongPassing),
        "Vision" => Some(AttrId::Vision),
        "Crossing" => Some(AttrId::Crossing),
        "FreeKickAcc" => Some(AttrId::FreeKickAcc),
        "CloseControl" => Some(AttrId::CloseControl),
        "Dribbling" => Some(AttrId::CloseControl), // legacy alias
        "BallControl" => Some(AttrId::BallControl),
        "Agility" => Some(AttrId::Agility),
        "Balance" => Some(AttrId::Balance),
        "Reactions" => Some(AttrId::Reactions),
        "StandingTackle" => Some(AttrId::StandingTackle),
        "Tackling" => Some(AttrId::StandingTackle), // legacy alias
        "Marking" => Some(AttrId::Marking),
        "Interceptions" => Some(AttrId::Interceptions),
        "Heading" => Some(AttrId::Heading),
        "Curve" => Some(AttrId::Curve),
        "AttPositioning" => Some(AttrId::AttPositioning),
        "Positioning" => Some(AttrId::AttPositioning), // legacy alias
        "Strength" => Some(AttrId::Strength),
        "Stamina" => Some(AttrId::Stamina),
        "Aggression" => Some(AttrId::Aggression),
        "Jumping" => Some(AttrId::Jumping),
        "Composure" => Some(AttrId::Composure),
        "Bravery" => Some(AttrId::Bravery),
        "SlidingTackle" => Some(AttrId::SlidingTackle),
        _ => None,
    }
}

// ── Stub helpers (kept for goat-tui compatibility) ────────────────────────────

pub const STUB_CLUB_STRENGTHS: [u8; 5] = [30, 40, 50, 60, 70];

pub fn stub_strength(club: &str) -> u8 {
    use goat_core::generation::STUB_CLUBS;
    STUB_CLUBS
        .iter()
        .position(|&c| c == club)
        .map(|i| STUB_CLUB_STRENGTHS[i])
        .unwrap_or(50)
}

/// A per-match sentinel only; it is never persisted as an NPC identity.
pub const PC_MATCH_ID: u32 = u32::MAX;
#[derive(Debug, Clone)]
struct DatedMatch {
    teams: [goat_core::npc_match::LiveTeam; 2],
    roster: [Vec<goat_core::competitions::RosterPlayer>; 2],
    fixture: goat_core::competitions::DatedFixture,
    cards: Vec<goat_core::discipline::NpcCardEvent>,
    rng: GoatRng,
}
fn dated_sheet(
    team: &goat_core::npc_match::LiveTeam,
    players: &[goat_core::competitions::RosterPlayer],
) -> SquadSheet {
    let active = team.active_ids();
    let keeper = team.keeper_id();
    let convert = |p: &goat_core::competitions::RosterPlayer| SquadPlayer {
        name: p.name.clone(),
        position: if keeper == Some(p.id) {
            crate::squad::POS_KEEPER
        } else {
            p.position
        },
        attrs: p.attrs,
        is_pc: p.id == PC_MATCH_ID,
        id: if p.id == PC_MATCH_ID {
            None
        } else {
            Some(p.id)
        },
        form: p.form,
    };
    SquadSheet {
        players: active
            .iter()
            .filter_map(|id| players.iter().find(|p| p.id == *id))
            .map(convert)
            .collect(),
        bench: players
            .iter()
            .filter(|p| !active.contains(&p.id) && !p.banned)
            .map(convert)
            .collect(),
    }
}
/// Core setup builder: names/availability come from the dated roster, not a renderer.
pub fn dated_match_setup(
    state: &goat_core::state::WorldState,
    roster: &goat_core::competitions::MatchRoster,
    traits: PlayerTraits,
) -> MatchSetup {
    let view = state.pc_display_view();
    let own = roster.pc_side.unwrap_or(0) as usize;
    let role = match roster.pc_position {
        0 => RoleId::CentreBack,
        1 => RoleId::CentralMid,
        _ => RoleId::CompleteForward,
    };
    let mut ref_rng = GoatRng::new(state.world_seed ^ roster.fixture.id ^ 0x5245_4645_5245_4500);
    MatchSetup {
        player_role: role,
        player_attrs: view.current,
        player_familiarity: view.familiarity,
        own_profile: roster.profiles[own],
        opp_profile: roster.profiles[1 - own],
        opp_name: "Opposition",
        form: state.pc_form,
        player_aggression: view.current[AttrId::Aggression as usize]
            .to_int()
            .clamp(1, 99) as u8,
        ref_personality: RefPersonality::from_rng(&mut ref_rng),
        dirty_rep: state.pc_discipline_rep,
        player_traits: traits,
        staff_mods: state.pc_staff_mods,
        own_squad: SquadSheet {
            players: Vec::new(),
            bench: Vec::new(),
        },
        opp_squad: SquadSheet {
            players: Vec::new(),
            bench: Vec::new(),
        },
        sub_context: None,
    }
}
/// Opt-in SIM14 beat adapter with the same keeper/substitution rules as NPC matches.
/// Legacy shared/unified entry points and their RNG draws remain unchanged.
pub fn start_match_dated(
    lib: &BeatLibrary,
    mut setup: MatchSetup,
    roster: goat_core::competitions::MatchRoster,
    seed: u64,
    rng: &mut impl RngSource,
) -> ActiveMatchState {
    use goat_core::{
        competitions::RosterPlayer,
        npc_match::{Candidate, LiveTeam},
    };
    let own = roster.pc_side.unwrap_or(0) as usize;
    let mut players = [roster.teams[own].clone(), roster.teams[1 - own].clone()];
    let rating = roster.pc_rating as i32;
    players[0].push(RosterPlayer {
        id: PC_MATCH_ID,
        name: "You".into(),
        attrs: setup.player_attrs,
        position: roster.pc_position,
        keeper: false,
        rating: rating.clamp(1, 99) as u8,
        form: setup.form.to_int(),
        keeping: 1,
        energy: roster.pc_energy,
        aggression: setup.player_aggression,
        returning: roster.pc_returning,
        banned: !roster.pc_eligible || roster.pc_side.is_none(),
    });
    let candidates = players.each_ref().map(|team| {
        team.iter()
            .map(|p| Candidate {
                player: p.id,
                position: p.position,
                keeper: p.keeper,
                rating: p.rating,
                keeping: p.keeping,
                energy: p.energy,
                stamina: p.attrs[AttrId::Stamina as usize].to_int().clamp(1, 99) as u8,
                aggression: p.aggression,
                returning: p.returning,
                banned: p.banned,
            })
            .collect::<Vec<_>>()
    });
    let teams = [
        LiveTeam::new(&candidates[0], setup.own_profile),
        LiveTeam::new(&candidates[1], setup.opp_profile),
    ];
    setup.own_squad = dated_sheet(&teams[0], &players[0]);
    setup.opp_squad = dated_sheet(&teams[1], &players[1]);
    setup.sub_context = Some(SubContext {
        pc_starts_on_bench: !teams[0].active_ids().contains(&PC_MATCH_ID),
        seed,
        manager_patience: 50,
        manager_trust: 50,
        pc_returning_from_injury: roster.pc_returning,
    });
    for (profile, team) in [&mut setup.own_profile, &mut setup.opp_profile]
        .into_iter()
        .zip(&teams)
    {
        let lines = team.unscaled_lines(0, 0);
        profile.attack = lines.attack;
        profile.midfield = lines.midfield;
        profile.defense = lines.defense;
    }
    let context = goat_core::match_model::MatchContext {
        venue: if own == 0 {
            goat_core::match_model::Venue::Home
        } else {
            goat_core::match_model::Venue::Away
        },
        own_players: teams[0].active_ids().len() as u8,
        opp_players: teams[1].active_ids().len() as u8,
    };
    let options = UnifiedOptions {
        context,
        ..Default::default()
    };
    let live = DatedMatch {
        teams,
        roster: players,
        fixture: roster.fixture,
        cards: Vec::new(),
        rng: GoatRng::new(seed ^ 0x4C49_5645_524F_5354),
    };
    initialize_match(
        lib,
        setup,
        rng,
        true,
        true,
        context,
        Some(options),
        Some(live),
    )
}
fn dated_roster_tick(ms: &mut ActiveMatchState, previous: u32) {
    let mut live = ms.realistic.take().unwrap();
    let minute = previous as u8;
    if ms.red_card {
        live.teams[0].dismiss(PC_MATCH_ID, minute);
    }
    for (side, team) in live.teams.iter_mut().enumerate() {
        let deficit = if side == 0 {
            ms.goals_against as i32 - ms.goals_for as i32
        } else {
            ms.goals_for as i32 - ms.goals_against as i32
        };
        team.substitute(minute, deficit);
        if minute > 0 {
            let rules = goat_core::npc_match::MatchRules {
                yellow_per_1000: 80 * ms.tick_minutes / 5,
                red_per_1000: ms.tick_minutes.div_ceil(5),
            };
            if let Some(card) = team.foul(minute, rules, Some(PC_MATCH_ID), &mut live.rng) {
                live.cards.push(goat_core::discipline::NpcCardEvent {
                    season: live.fixture.season,
                    competition_id: live.fixture.competition,
                    pop_idx: card.player,
                    fixture_id: live.fixture.workload_id,
                    epoch_day: live.fixture.day,
                    minute: card.minute,
                    kind: card.kind,
                });
            }
        }
    }
    let pc_active = live.teams[0].active_ids().contains(&PC_MATCH_ID) && !ms.red_card;
    let saved_minute = ms.minute;
    ms.minute = previous;
    if pc_active && !ms.pc_on_pitch {
        sub_pc_on(ms, "The manager sends you on.");
    }
    if !pc_active && ms.pc_on_pitch {
        sub_pc_off(ms, "Your shift is over; the team plays on.");
    }
    ms.minute = saved_minute;
    ms.setup.own_squad = dated_sheet(&live.teams[0], &live.roster[0]);
    ms.setup.opp_squad = dated_sheet(&live.teams[1], &live.roster[1]);
    ms.shared_context.own_players = live.teams[0].active_ids().len() as u8 + u8::from(ms.red_card);
    ms.shared_context.opp_players = live.teams[1].active_ids().len() as u8;
    for (side, profile) in [&mut ms.setup.own_profile, &mut ms.setup.opp_profile]
        .into_iter()
        .enumerate()
    {
        let score = if side == 0 {
            ms.goals_for as i32 - ms.goals_against as i32
        } else {
            ms.goals_against as i32 - ms.goals_for as i32
        };
        let lines = live.teams[side].unscaled_lines(score, minute);
        profile.attack = lines.attack;
        profile.midfield = lines.midfield;
        profile.defense = lines.defense;
    }
    for team in &mut live.teams {
        team.elapse(ms.tick_minutes as u16);
    }
    ms.realistic = Some(live);
}

/// Convert finalized named-match observations to canonical world bookkeeping.
/// No new draws or injury/development rolls occur here.
pub fn dated_match_receipt(
    result: &MatchResult,
    roster: &goat_core::competitions::MatchRoster,
) -> goat_core::competitions::DatedMatchReceipt {
    use goat_core::{
        competitions::{DatedMatchReceipt, FixtureResult},
        history::NpcMatchLoad,
        state::NpcMatchCredit,
    };
    let own = roster.pc_side.unwrap_or(0) as usize;
    let goals = if own == 0 {
        [result.goals_for, result.goals_against]
    } else {
        [result.goals_against, result.goals_for]
    };
    let pc_goals = result
        .goal_credits
        .iter()
        .filter(|g| g.scorer == GoalActor::Pc)
        .count() as u32;
    let pc_assists = result
        .goal_credits
        .iter()
        .filter(|g| g.assist == Some(GoalActor::Pc))
        .count() as u32;
    let mut credits = Vec::new();
    let mut loads = Vec::new();
    for (side, players) in roster.teams.iter().enumerate() {
        for player in players {
            let minutes = result
                .npc_minutes
                .iter()
                .find(|m| m.pop_idx == player.id)
                .map_or(0, |m| m.minutes);
            loads.push(NpcMatchLoad {
                competition_id: roster.fixture.competition,
                pop_idx: player.id,
                fixture_id: roster.fixture.workload_id,
                epoch_day: roster.fixture.day,
                minutes,
            });
            if minutes > 0 {
                credits.push(NpcMatchCredit {
                    pop_idx: player.id,
                    goals: result
                        .goal_credits
                        .iter()
                        .filter(|g| g.scorer == GoalActor::Npc(Some(player.id)))
                        .count() as u8,
                    assists: result
                        .goal_credits
                        .iter()
                        .filter(|g| g.assist == Some(GoalActor::Npc(Some(player.id))))
                        .count() as u8,
                    result: if goals[side] > goals[1 - side] {
                        1
                    } else if goals[side] < goals[1 - side] {
                        -1
                    } else {
                        0
                    },
                });
            }
        }
    }
    DatedMatchReceipt {
        result: FixtureResult {
            fixture: roster.fixture.clone(),
            goals,
            winner: None,
            detailed: true,
        },
        credits,
        loads,
        cards: result.npc_cards.clone(),
        pc_cards: result.pc_cards.clone(),
        pc_goals,
        pc_assists,
        pc_output: result.player_output,
        pc_minutes: result.minutes_played,
        familiarity_xp: result.familiarity_xp,
        decisive: result.moments.iter().filter(|m| is_decisive(m)).count() as u32,
        clutch: result.moments.iter().filter(|m| is_clutch(m)).count() as u32,
    }
}

#[cfg(test)]
mod dated_tests {
    use super::*;
    use goat_core::competitions::{DatedFixture, MatchRoster, RosterPlayer};
    fn roster() -> MatchRoster {
        MatchRoster {
            profiles: [
                TacticalProfile::derive(60, 0, 42),
                TacticalProfile::derive(60, 1, 42),
            ],
            pc_side: Some(0),
            pc_position: 2,
            pc_rating: 99,
            pc_energy: 100,
            pc_returning: false,
            pc_eligible: true,
            fixture: DatedFixture {
                id: 99,
                workload_id: 99,
                season: 1,
                competition: 2,
                region: 0,
                round: 0,
                slot: 0,
                stage: 1,
                leg: 1,
                original_day: 100,
                day: 100,
                home: 0,
                away: 1,
                priority: 3,
            },
            teams: [0, 1].map(|side| {
                (0..25)
                    .map(|i| RosterPlayer {
                        id: side * 25 + i,
                        name: format!("NPC {side}:{i}"),
                        attrs: [Fixed::from_int(60); NUM_ATTRS],
                        position: (i % 3) as u8,
                        keeper: i >= 23,
                        rating: 60,
                        form: 50,
                        keeping: 70,
                        energy: 100,
                        aggression: 30,
                        returning: false,
                        banned: false,
                    })
                    .collect()
            }),
            cards: vec![],
        }
    }
    fn setup(roster: &MatchRoster) -> MatchSetup {
        let mut state = goat_core::state::WorldState::new();
        let player = goat_core::player::PlayerView {
            current: [Fixed::from_int(99); NUM_ATTRS],
            ..Default::default()
        };
        state.pc_player_id = Some(state.players.push(player));
        dated_match_setup(&state, roster, PlayerTraits::default())
    }
    fn finish(
        mut active: ActiveMatchState,
        lib: &BeatLibrary,
        rng: &mut GoatRng,
    ) -> ActiveMatchState {
        for _ in 0..500 {
            if active.is_complete {
                return active;
            }
            active = advance_beat(active, 0, lib, rng);
        }
        panic!("dated match failed to reach full time");
    }
    #[test]
    fn pc_red_continues_named_npcs_to_full_time() {
        let lib = BeatLibrary::load(include_str!("../../../beats.json")).unwrap();
        let roster = roster();
        let mut rng = GoatRng::new(42);
        let mut active = start_match_dated(&lib, setup(&roster), roster.clone(), 42, &mut rng);
        assert!(active.pc_on_pitch);
        let sent_off = active.minute;
        apply_card(&mut active, DisciplineEvent::RedCard);
        assert!(!active.is_complete);
        active = finish(active, &lib, &mut rng);
        assert_eq!(active.current_minute(), 90);
        let result = active.final_result.as_ref().unwrap();
        assert!(result.red_card);
        assert_eq!(result.minutes_played, sent_off);
        assert!(result.npc_minutes.iter().any(|p| p.minutes == 90));
        assert!(result
            .npc_minutes
            .iter()
            .all(|p| p.pop_idx != PC_MATCH_ID && p.minutes <= 90));
        let receipt = dated_match_receipt(result, &roster);
        assert_eq!(receipt.loads.len(), 50);
        assert_eq!(
            receipt.credits.iter().map(|c| c.goals as u32).sum::<u32>() + receipt.pc_goals,
            result.goals_for + result.goals_against
        );
        assert_eq!(receipt.pc_cards.len(), 1);
    }
    #[test]
    fn missing_keeper_uses_legal_emergency_and_substitution_budget() {
        let lib = BeatLibrary::load(include_str!("../../../beats.json")).unwrap();
        let mut roster = roster();
        for p in &mut roster.teams[1] {
            if p.keeper {
                p.banned = true;
            }
        }
        let mut rng = GoatRng::new(7);
        let active = start_match_dated(&lib, setup(&roster), roster.clone(), 7, &mut rng);
        assert!(active.realistic.as_ref().unwrap().teams[1]
            .keeper_id()
            .is_some());
        let active = finish(active, &lib, &mut rng);
        let result = active.final_result.unwrap();
        for subs in result.npc_substitutions {
            assert!(subs.len() <= 5);
            let windows = subs
                .iter()
                .filter(|s| s.minute != 45)
                .map(|s| s.minute)
                .collect::<std::collections::BTreeSet<_>>();
            assert!(windows.len() <= 3);
        }
        for p in roster.teams[1].iter().filter(|p| p.keeper) {
            assert!(result
                .npc_minutes
                .iter()
                .all(|m| m.pop_idx != p.id || m.minutes == 0));
        }
    }
}
