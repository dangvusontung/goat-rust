//! The week loop — training, energy, growth, familiarity XP, random events.
//!
//! `advance_week` is pure: same state + same RNG sequence = same universe.
//! No floats, no I/O, no logging in this path.

use goat_fixed::Fixed;
use goat_rng::RngSource;

use crate::attrs::{AgeCurveArchetype, AttrId, ATTR_ARCHETYPES};
use crate::player::{PlayerId, PlayerStore};
use crate::roles::{FamiliarityTier, RoleId, ROLE_WEIGHT_TABLE};
use crate::tuning::{
    BASE_INJURY_PER_1000, BREAKTHROUGH_BONUS, BREAKTHROUGH_PER_1000, DECLINE_LIFESTYLE_BALANCED,
    DECLINE_LIFESTYLE_FLASHY, DECLINE_LIFESTYLE_PRO, DURABILITY_X10_NEUTRAL, ENERGY_AUTO_DOWNGRADE,
    ENERGY_COST_HIGH, ENERGY_COST_LOW, ENERGY_COST_MED, ENERGY_MAX, ENERGY_PASSIVE_RECOVERY,
    ENERGY_RECOVERY_INJURED, FAM_XP_AWKWARD, FAM_XP_COMPETENT, FAM_XP_IMP_PER_WEEK,
    FAM_XP_KEY_PER_WEEK, FAM_XP_UNCONVINCING, GROWTH_MULT_HIGH, GROWTH_MULT_LOW, GROWTH_MULT_MED,
    GROWTH_SINGLE_WEEK_CAP, GROWTH_VARIANCE_RAW, INJURY_LIFESTYLE_X10_BALANCED,
    INJURY_LIFESTYLE_X10_FLASHY, INJURY_LIFESTYLE_X10_PRO, INJURY_WEEKS_MAX, INJURY_WEEKS_MIN,
    INTENSITY_CEILING_HIGH, INTENSITY_CEILING_LOW, INTENSITY_CEILING_MED,
    LIFESTYLE_CEILING_BALANCED, LIFESTYLE_CEILING_FLASHY, LIFESTYLE_CEILING_PRO, W_IMP, W_KEY,
};

// ── Public types ──────────────────────────────────────────────────────────────

/// Weekly training intensity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intensity {
    Low,
    Medium,
    High,
}

impl Intensity {
    pub fn name(self) -> &'static str {
        match self {
            Intensity::Low => "Low",
            Intensity::Medium => "Medium",
            Intensity::High => "High",
        }
    }

    fn energy_cost(self) -> Fixed {
        match self {
            Intensity::Low => ENERGY_COST_LOW,
            Intensity::Medium => ENERGY_COST_MED,
            Intensity::High => ENERGY_COST_HIGH,
        }
    }

    fn growth_mult(self) -> Fixed {
        match self {
            Intensity::Low => GROWTH_MULT_LOW,
            Intensity::Medium => GROWTH_MULT_MED,
            Intensity::High => GROWTH_MULT_HIGH,
        }
    }
}

/// A player's weekly training plan.
#[derive(Debug, Clone)]
pub struct Routine {
    /// Attributes to focus on this week (up to 5 makes sense; no hard limit).
    pub focus_attrs: Vec<AttrId>,
    pub intensity: Intensity,
}

impl Routine {
    /// A focus is a set, with the first choice kept as the breakthrough target.
    pub fn unique_focus(mut self) -> Self {
        let mut seen = [false; crate::attrs::NUM_ATTRS];
        self.focus_attrs.retain(|a| !std::mem::replace(&mut seen[*a as usize], true));
        self
    }
}

impl Default for Routine {
    /// Default routine: medium intensity, no focus attrs (recovery-only week).
    fn default() -> Self {
        Self {
            focus_attrs: Vec::new(),
            intensity: Intensity::Medium,
        }
    }
}

/// Noteworthy events produced by a week tick.
///
/// Quiet weeks return an empty list; the TUI only interrupts when this is non-empty.
#[derive(Debug, Clone)]
pub enum DevelopmentEvent {
    Injury {
        weeks: u32,
    },
    Illness {
        weeks: u32,
    },
    Breakthrough {
        attr: AttrId,
        bonus: Fixed,
    },
    FamiliarityUpgrade {
        role: RoleId,
        new_tier: FamiliarityTier,
    },
}

// ── Academy breakthrough (Phase B) ────────────────────────────────────────────

/// Multi-factor breakthrough chance (percent) for an academy (U21) player to
/// be promoted to the first team this week — the PC path of design B.1,
/// modelled on Match Flow's `situation_weight` (factors sum, then roll).
///
/// Factors:
/// - performance: average U21 output vs the 52 baseline (±~48)
/// - age pressure: older prospects force the issue (0 at 16 → +32 at 20+)
/// - tactical fit: best role-familiarity tier (0/6/12/18)
/// - media hype: accumulated hype per match (unbounded, grows with good runs)
///
/// Pure — the caller rolls the dice.
pub fn academy_breakthrough_pct(
    avg_output: i32,
    age_years: u32,
    best_familiarity_tier: u8,
    hype: i32,
) -> i32 {
    let perf = (avg_output - 52) * 2;
    let age = ((age_years as i32 - 16).max(0) * 8).min(32);
    let fit = (best_familiarity_tier as i32 - 1).clamp(0, 3) * 6;
    let hy = (hype / 4).clamp(-10, 25);
    (8 + perf + age + fit + hy).clamp(2, 95)
}

/// Age at which the academy can no longer hold a player — automatic promotion.
pub const ACADEMY_MAX_AGE_YEARS: u32 = 21;

/// Record one academy (U21) match on the state and decide whether the PC
/// breaks through to the first team this week. Returns true on promotion.
pub fn apply_academy_match(
    state: &mut crate::state::WorldState,
    output: i32,
    age_years: u32,
    best_familiarity_tier: u8,
    rng: &mut impl RngSource,
) -> bool {
    state.pc_academy_matches += 1;
    state.pc_academy_hype += output - 50;
    let avg_output = 50 + state.pc_academy_hype / state.pc_academy_matches as i32;
    let pct = academy_breakthrough_pct(
        avg_output,
        age_years,
        best_familiarity_tier,
        state.pc_academy_hype,
    );
    let promoted = age_years >= ACADEMY_MAX_AGE_YEARS || rng.next_range_u64(1, 100) <= pct as u64;
    if promoted {
        state.pc_in_academy = false;
    }
    promoted
}

// ── Main entry point ──────────────────────────────────────────────────────────

/// Advance the simulation by one week, returning the updated store and any
/// noteworthy events. Called from `reduce(Intent::AdvanceWeek)`.
pub fn advance_week(
    players: &mut PlayerStore,
    pc_id: PlayerId,
    routine: &Routine,
    facilities_mult: Fixed,
    lifestyle: u8,
    injury_duration_pct: i32,
    rng: &mut impl RngSource,
) -> Vec<DevelopmentEvent> {
    let age = players.get_age_weeks(pc_id) / 52;
    advance_week_at_age(
        players,
        pc_id,
        routine,
        facilities_mult,
        lifestyle,
        injury_duration_pct,
        rng,
        age,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn advance_week_at_age(
    players: &mut PlayerStore,
    pc_id: PlayerId,
    routine: &Routine,
    facilities_mult: Fixed,
    lifestyle: u8,
    injury_duration_pct: i32,
    rng: &mut impl RngSource,
    age_years: u32,
) -> Vec<DevelopmentEvent> {
    let mut events: Vec<DevelopmentEvent> = Vec::new();

    // ── Age advancement (always) ──────────────────────────────────────────────
    let age_weeks = players.get_age_weeks(pc_id);
    players.set_age_weeks(pc_id, age_weeks + 1);

    // ── Injured? Rest and return early ────────────────────────────────────────
    let injury = players.get_injury_weeks(pc_id);
    if injury > 0 {
        players.set_injury_weeks(pc_id, injury - 1);
        let e =
            (players.get_energy(pc_id) + ENERGY_RECOVERY_INJURED).clamp(Fixed::ZERO, ENERGY_MAX);
        players.set_energy(pc_id, e);
        return events;
    }

    // ── Effective intensity (auto-downgrade if exhausted) ─────────────────────
    let energy = players.get_energy(pc_id);
    let intensity = if energy < ENERGY_AUTO_DOWNGRADE {
        Intensity::Low
    } else {
        routine.intensity
    };

    // ── Energy: cost + passive recovery ──────────────────────────────────────
    let new_energy =
        (energy - intensity.energy_cost() + ENERGY_PASSIVE_RECOVERY).clamp(Fixed::ZERO, ENERGY_MAX);
    players.set_energy(pc_id, new_energy);

    // ── Injury check ─────────────────────────────────────────────────────────
    let durability_x10 = players.get_durability_x10(pc_id);
    let inj_prob = injury_prob(new_energy, intensity, age_years, lifestyle, durability_x10);
    if rng.next_range_u64(0, 999) < inj_prob as u64 {
        // Club/personal physio scales the recovery timeline (1000 = neutral).
        let raw_dur = rng.next_range_u8(INJURY_WEEKS_MIN, INJURY_WEEKS_MAX) as i32;
        let dur = (raw_dur * injury_duration_pct / 1000).max(1) as u32;
        players.set_injury_weeks(pc_id, dur);
        events.push(DevelopmentEvent::Injury { weeks: dur });
        // Return early — injured this week, no training
        return events;
    }

    // Facilities multiplier is passed in directly (set from goat-world at club init).

    // ── Energy factor: full energy = 1.0, zero energy = 0.6 ─────────────────
    let energy_factor = energy_growth_factor(new_energy);

    // Snapshot current values before changes (for familiarity XP logic)
    let intensity_mult = intensity.growth_mult();

    // ── Per-attribute growth ──────────────────────────────────────────────────
    for &attr in &routine.focus_attrs {
        let a = attr as usize;
        let growth_rate = attr_growth_rate(ATTR_ARCHETYPES[a], age_years);
        if growth_rate == Fixed::ZERO {
            continue; // too old to improve this archetype
        }

        let base = crate::development::weekly_growth(
            ATTR_ARCHETYPES[a],
            age_years,
            intensity_mult,
            energy_factor,
            facilities_mult,
        );

        // Random variance ±GROWTH_VARIANCE_RAW thousandths
        let variance_raw =
            rng.next_range_u64(0, (GROWTH_VARIANCE_RAW * 2) as u64) as i32 - GROWTH_VARIANCE_RAW;
        let growth = (base + Fixed::raw(variance_raw)).clamp(Fixed::ZERO, GROWTH_SINGLE_WEEK_CAP);

        let cur = players.get_current(pc_id, a);
        // Effective ceiling: a flashy lifestyle burns a little of the potential, so
        // the player never quite reaches the top (still ≤ potential — pillar §2.4).
        // Uses `routine.intensity` (the player's set choice), NOT the effective
        // per-week `intensity` (which can be silently auto-downgraded on an
        // exhausted week) — the ceiling reflects sustained commitment, not one
        // tired week, so a routine High player doesn't see already-earned stats
        // clawed back the moment energy dips.
        let pot = players.get_potential(pc_id, a)
            * lifestyle_ceiling(lifestyle)
            * intensity_ceiling(routine.intensity);
        players.set_current(pc_id, a, (cur + growth).clamp(Fixed::MIN_ATTR, pot));
    }

    // ── Passive decay for unfocused physical/technical attrs in older players ─
    apply_passive_decay(players, pc_id, age_years, &routine.focus_attrs, lifestyle);

    // ── Familiarity XP and tier upgrades ─────────────────────────────────────
    let new_events = update_familiarity(players, pc_id, &routine.focus_attrs);
    events.extend(new_events);

    // ── Breakthrough check ────────────────────────────────────────────────────
    if !routine.focus_attrs.is_empty() && rng.next_range_u64(0, 999) < BREAKTHROUGH_PER_1000 as u64
    {
        let attr = routine.focus_attrs[0]; // reward the primary focus attr
        let a = attr as usize;
        let cur = players.get_current(pc_id, a);
        // Same effective ceiling as training growth — a breakthrough can't exceed it.
        let pot = players.get_potential(pc_id, a)
            * lifestyle_ceiling(lifestyle)
            * intensity_ceiling(routine.intensity);
        let new_val = (cur + BREAKTHROUGH_BONUS).clamp(Fixed::MIN_ATTR, pot);
        players.set_current(pc_id, a, new_val);
        events.push(DevelopmentEvent::Breakthrough {
            attr,
            bonus: BREAKTHROUGH_BONUS,
        });
    }

    events
}

/// Advance one REST week — time passes without a training session (untrained
/// match weeks, break weeks, off-season). Runs the time-driven parts of the
/// weekly tick only: age, injury countdown, energy recovery and passive decay.
/// No training growth, no familiarity XP, no breakthroughs, and no
/// training-injury risk (hence no RNG — a rest week is fully deterministic).
pub fn advance_rest_week(
    players: &mut PlayerStore,
    pc_id: PlayerId,
    lifestyle: u8,
) -> Vec<DevelopmentEvent> {
    let age = players.get_age_weeks(pc_id) / 52;
    advance_rest_week_at_age(players, pc_id, lifestyle, age)
}

pub fn advance_rest_week_at_age(
    players: &mut PlayerStore,
    pc_id: PlayerId,
    lifestyle: u8,
    age_years: u32,
) -> Vec<DevelopmentEvent> {
    let events: Vec<DevelopmentEvent> = Vec::new();

    // ── Age advancement (always) ──────────────────────────────────────────────
    let age_weeks = players.get_age_weeks(pc_id);
    players.set_age_weeks(pc_id, age_weeks + 1);

    // ── Injured? Rest and return early (same as the training tick) ───────────
    let injury = players.get_injury_weeks(pc_id);
    if injury > 0 {
        players.set_injury_weeks(pc_id, injury - 1);
        let e =
            (players.get_energy(pc_id) + ENERGY_RECOVERY_INJURED).clamp(Fixed::ZERO, ENERGY_MAX);
        players.set_energy(pc_id, e);
        return events;
    }

    // ── Energy: passive recovery only — no session, no cost ──────────────────
    let e = (players.get_energy(pc_id) + ENERGY_PASSIVE_RECOVERY).clamp(Fixed::ZERO, ENERGY_MAX);
    players.set_energy(pc_id, e);

    // ── Age-related decline does not take weeks off ───────────────────────────
    apply_passive_decay(players, pc_id, age_years, &[], lifestyle);

    events
}

// ── Private helpers ───────────────────────────────────────────────────────────

/// Growth rate for an archetype at a given age (scales BASE_GROWTH_PER_WEEK).
///
/// Returns Fixed::ZERO when the player is too old to improve that archetype.
pub fn attr_growth_rate(archetype: AgeCurveArchetype, age_years: u32) -> Fixed {
    match archetype {
        AgeCurveArchetype::Physical => match age_years {
            ..=17 => Fixed::raw(1_000),
            18..=22 => Fixed::raw(700),
            23..=27 => Fixed::raw(350),
            _ => Fixed::ZERO, // too old to improve physically via training
        },
        AgeCurveArchetype::Technical => match age_years {
            ..=17 => Fixed::raw(700),
            18..=27 => Fixed::raw(1_000),
            28..=31 => Fixed::raw(600),
            32..=35 => Fixed::raw(300),
            _ => Fixed::raw(100),
        },
        AgeCurveArchetype::Mental => match age_years {
            ..=17 => Fixed::raw(500),
            18..=25 => Fixed::raw(700),
            26..=33 => Fixed::raw(900),
            34..=37 => Fixed::raw(500),
            _ => Fixed::raw(200),
        },
    }
}

/// Decay rate for an archetype at a given age when not actively trained.
///
/// Returns Fixed::ZERO when no decay applies.
pub(crate) fn attr_decay_rate(archetype: AgeCurveArchetype, age_years: u32) -> Fixed {
    match archetype {
        AgeCurveArchetype::Physical => match age_years {
            ..=27 => Fixed::ZERO,
            28..=31 => Fixed::raw(200),
            32..=35 => Fixed::raw(500),
            _ => Fixed::raw(800),
        },
        AgeCurveArchetype::Technical => match age_years {
            ..=31 => Fixed::ZERO,
            32..=35 => Fixed::raw(100),
            _ => Fixed::raw(250),
        },
        AgeCurveArchetype::Mental => match age_years {
            ..=35 => Fixed::ZERO,
            36..=39 => Fixed::raw(100),
            _ => Fixed::raw(200),
        },
    }
}

fn apply_passive_decay(
    players: &mut PlayerStore,
    pc_id: PlayerId,
    age_years: u32,
    _focus_attrs: &[AttrId],
    lifestyle: u8,
) {
    let decline_mult = lifestyle_decline(lifestyle);
    for (i, &archetype) in ATTR_ARCHETYPES.iter().enumerate() {
        let decay = attr_decay_rate(archetype, age_years);
        if decay == Fixed::ZERO {
            continue;
        }
        // Decay applies to all attrs regardless of training focus. Training adds
        // growth (in the loop above) but cannot stop age-related decline. For
        // Physical attrs, growth_rate is already ZERO after 27, so the two paths
        // are independent — focusing a Physical attr in the 30s does nothing but
        // does not slow its natural decline either.
        // Lifestyle bends the decline: pro burns out later/gentler, flashy earlier/steeper.
        let loss = crate::development::weekly_decay(archetype, age_years, decline_mult);
        let cur = players.get_current(pc_id, i);
        // Decay can never reduce below MIN_ATTR.
        players.current[i][pc_id] = (cur - loss).clamp(Fixed::MIN_ATTR, cur);
    }
}

/// Injury probability per 1 000 rolls.
pub fn injury_prob(
    energy: Fixed,
    intensity: Intensity,
    age_years: u32,
    lifestyle: u8,
    durability_x10: u8,
) -> u32 {
    // Fatigue multiplier: 1.0 at full, 3.0 at 0 energy.
    let energy_pct = energy.to_int().clamp(0, 100) as u32;
    let fatigue_x10 = 10 + 20 * (100 - energy_pct) / 100;

    let intensity_x10 = match intensity {
        Intensity::Low => 5,
        Intensity::Medium => 10,
        Intensity::High => 15,
    };

    let age_x10 = match age_years {
        ..=20 => 8,
        21..=27 => 10,
        28..=32 => 13,
        _ => 16,
    };

    // Lifestyle multiplier (×10): a flashy lifestyle gets hurt more, a pro less.
    // Balanced is 10 (×1.0), so the divisor restores the pre-lifestyle baseline.
    let lifestyle_x10 = lifestyle_injury_x10(lifestyle);

    // Durability multiplier (×10, BL7): the innate trait is stored "higher = tougher",
    // so it's mirrored around neutral before use — a high roll must LOWER the injury
    // coefficient, not raise it. At the neutral roll (10) this is a no-op (mirrors to
    // itself), reproducing the pre-this-doc four-factor output exactly.
    let durability_injury_x10 = durability_to_injury_x10(durability_x10);

    BASE_INJURY_PER_1000
        * fatigue_x10
        * intensity_x10
        * age_x10
        * lifestyle_x10
        * durability_injury_x10
        / 100_000
}

/// Mirror a "higher = tougher" durability roll into an injury-risk multiplier (×10)
/// where higher = riskier — the opposite direction, since a durable player must have a
/// LOWER injury multiplier. Reflects around the neutral value so `DURABILITY_X10_NEUTRAL`
/// maps to itself (no-op at the midpoint).
fn durability_to_injury_x10(durability_x10: u8) -> u32 {
    2 * DURABILITY_X10_NEUTRAL - durability_x10 as u32
}

/// Injury-risk multiplier (×10) for a lifestyle (0=Pro, 2=Flashy, else Balanced).
fn lifestyle_injury_x10(lifestyle: u8) -> u32 {
    match lifestyle {
        0 => INJURY_LIFESTYLE_X10_PRO,
        2 => INJURY_LIFESTYLE_X10_FLASHY,
        _ => INJURY_LIFESTYLE_X10_BALANCED,
    }
}

/// Effective ceiling factor (fraction of potential reachable) for a lifestyle.
fn lifestyle_ceiling(lifestyle: u8) -> Fixed {
    match lifestyle {
        0 => LIFESTYLE_CEILING_PRO,
        2 => LIFESTYLE_CEILING_FLASHY,
        _ => LIFESTYLE_CEILING_BALANCED,
    }
}

/// Effective ceiling factor (fraction of potential reachable) for a training
/// intensity — multiplies with `lifestyle_ceiling`. Speed alone can't create a
/// lasting gap between intensities over a full career; this does.
fn intensity_ceiling(intensity: Intensity) -> Fixed {
    match intensity {
        Intensity::Low => INTENSITY_CEILING_LOW,
        Intensity::Medium => INTENSITY_CEILING_MED,
        Intensity::High => INTENSITY_CEILING_HIGH,
    }
}

/// Age-decline multiplier for a lifestyle: a pro declines gentler, a flashy steeper.
fn lifestyle_decline(lifestyle: u8) -> Fixed {
    match lifestyle {
        0 => DECLINE_LIFESTYLE_PRO,
        2 => DECLINE_LIFESTYLE_FLASHY,
        _ => DECLINE_LIFESTYLE_BALANCED,
    }
}

/// Energy factor on growth: 1.0 at full, 0.6 at empty.
pub fn energy_growth_factor(energy: Fixed) -> Fixed {
    let pct = energy / Fixed::from_int(100); // 0.0–1.0
    Fixed::raw(600) + Fixed::raw(400) * pct
}

/// Return the XP threshold to advance from the given tier.
fn fam_upgrade_threshold(tier: FamiliarityTier) -> Option<Fixed> {
    match tier {
        FamiliarityTier::Awkward => Some(FAM_XP_AWKWARD),
        FamiliarityTier::Unconvincing => Some(FAM_XP_UNCONVINCING),
        FamiliarityTier::Competent => Some(FAM_XP_COMPETENT),
        FamiliarityTier::Natural => None,
    }
}

/// Award familiarity XP for each role that overlaps with the focus attrs,
/// and process any tier upgrades.
fn update_familiarity(
    players: &mut PlayerStore,
    pc_id: PlayerId,
    focus_attrs: &[AttrId],
) -> Vec<DevelopmentEvent> {
    let mut events = Vec::new();
    for (r, weights) in ROLE_WEIGHT_TABLE.iter().enumerate() {
        let has_key = focus_attrs.iter().any(|&a| weights[a as usize] == W_KEY);
        let has_imp = focus_attrs.iter().any(|&a| weights[a as usize] == W_IMP);

        let xp_gain = if has_key {
            FAM_XP_KEY_PER_WEEK
        } else if has_imp {
            FAM_XP_IMP_PER_WEEK
        } else {
            Fixed::ZERO
        };

        if xp_gain == Fixed::ZERO {
            continue;
        }

        let current_xp = players.get_familiarity_xp(pc_id, r) + xp_gain;
        players.set_familiarity_xp(pc_id, r, current_xp);

        let tier = players.get_familiarity(pc_id, r);
        if let Some(threshold) = fam_upgrade_threshold(tier) {
            if current_xp >= threshold {
                if let Some(new_tier) = tier.upgrade() {
                    players.set_familiarity(pc_id, r, new_tier);
                    players.set_familiarity_xp(pc_id, r, Fixed::ZERO);
                    events.push(DevelopmentEvent::FamiliarityUpgrade {
                        role: RoleId::ALL[r],
                        new_tier,
                    });
                }
            }
        }
    }
    events
}

// ── Tests ─────────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;
    use crate::attrs::NUM_ATTRS;
    use crate::generation::{generate_player, CreationChoices};
    use crate::player::PlayerStore;
    use crate::positions::PrimaryPosition;
    use goat_rng::GoatRng;

    fn make_store_with_player(
        seed: u64,
        primary_position: PrimaryPosition,
    ) -> (PlayerStore, PlayerId) {
        let choices = CreationChoices {
            name: "Test".into(),
            primary_position,
            primary_role: None,
            nationality: "English".to_string(),
            club: "Riverside Town".to_string(),
        };
        let view = generate_player(seed, &choices);
        let mut store = PlayerStore::new();
        let id = store.push(view);
        (store, id)
    }

    fn fwd_routine() -> Routine {
        Routine {
            focus_attrs: vec![AttrId::Finishing, AttrId::CloseControl, AttrId::BallControl],
            intensity: Intensity::Medium,
        }
    }

    #[test]
    fn energy_stays_in_bounds() {
        let (mut store, id) = make_store_with_player(1, PrimaryPosition::ST);
        let routine = fwd_routine();
        let mut rng = GoatRng::new(42);
        for _ in 0..200 {
            advance_week(&mut store, id, &routine, Fixed::ONE, 1, 1000, &mut rng);
            let e = store.get_energy(id);
            assert!(e >= Fixed::ZERO, "energy below 0");
            assert!(e <= Fixed::from_int(100), "energy above 100");
        }
    }

    #[test]
    fn current_never_exceeds_potential() {
        let (mut store, id) = make_store_with_player(7, PrimaryPosition::ST);
        let routine = fwd_routine();
        let mut rng = GoatRng::new(99);
        for _ in 0..500 {
            advance_week(&mut store, id, &routine, Fixed::ONE, 1, 1000, &mut rng);
        }
        for a in 0..NUM_ATTRS {
            assert!(
                store.get_current(id, a) <= store.get_potential(id, a),
                "current > potential for attr {a}"
            );
        }
    }

    #[test]
    fn attrs_stay_in_valid_range() {
        let (mut store, id) = make_store_with_player(42, PrimaryPosition::CB);
        let routine = Routine {
            focus_attrs: vec![AttrId::StandingTackle, AttrId::Marking],
            intensity: Intensity::High,
        };
        let mut rng = GoatRng::new(1);
        for _ in 0..1_000 {
            advance_week(&mut store, id, &routine, Fixed::ONE, 1, 1000, &mut rng);
            for a in 0..NUM_ATTRS {
                let c = store.get_current(id, a);
                assert!(c >= Fixed::MIN_ATTR, "attr {a} below 1");
                assert!(c <= Fixed::MAX_ATTR, "attr {a} above 99");
            }
        }
    }

    #[test]
    fn resting_recovers_energy() {
        let (mut store, id) = make_store_with_player(3, PrimaryPosition::CM);
        // Drain energy first
        let routine_high = Routine {
            focus_attrs: vec![AttrId::Vision],
            intensity: Intensity::High,
        };
        let mut rng = GoatRng::new(5);
        for _ in 0..20 {
            advance_week(&mut store, id, &routine_high, Fixed::ONE, 1, 1000, &mut rng);
        }
        let drained_energy = store.get_energy(id);

        // Now rest (no focus attrs, Low intensity)
        let routine_rest = Routine {
            focus_attrs: vec![],
            intensity: Intensity::Low,
        };
        for _ in 0..10 {
            advance_week(&mut store, id, &routine_rest, Fixed::ONE, 1, 1000, &mut rng);
        }
        let recovered_energy = store.get_energy(id);
        assert!(
            recovered_energy >= drained_energy,
            "resting should never lower energy: {drained_energy:?} → {recovered_energy:?}"
        );
    }

    #[test]
    fn old_player_physical_declines() {
        let (mut store, id) = make_store_with_player(10, PrimaryPosition::ST);
        let routine = Routine {
            focus_attrs: vec![AttrId::Finishing], // not training physical attrs
            intensity: Intensity::Medium,
        };
        let mut rng = GoatRng::new(20);

        // Max out age to 30 (30*52 - starting 16*52 = 14*52 = 728 weeks)
        // Use a rest routine to age quickly without complicating growth
        let age_routine = Routine {
            focus_attrs: vec![],
            intensity: Intensity::Low,
        };
        for _ in 0..(14 * 52) {
            advance_week(&mut store, id, &age_routine, Fixed::ONE, 1, 1000, &mut rng);
        }
        let acc_at_30 = store.get_current(id, AttrId::Acceleration as usize);

        // Age another 8 years with physical unfocused
        for _ in 0..(8 * 52) {
            advance_week(&mut store, id, &routine, Fixed::ONE, 1, 1000, &mut rng);
        }
        let acc_at_38 = store.get_current(id, AttrId::Acceleration as usize);

        assert!(
            acc_at_38 <= acc_at_30,
            "physical attr should decline (or at worst stay) after 30: {acc_at_30:?} → {acc_at_38:?}"
        );
    }

    #[test]
    fn breakthrough_pct_is_monotonic_in_performance() {
        let weak = academy_breakthrough_pct(45, 17, 1, -5);
        let mid = academy_breakthrough_pct(60, 17, 1, 5);
        let star = academy_breakthrough_pct(75, 17, 1, 20);
        assert!(weak < mid && mid < star);
        for pct in [weak, mid, star] {
            assert!((2..=95).contains(&pct));
        }
    }

    #[test]
    fn breakthrough_pct_rewards_age_and_fit() {
        let young = academy_breakthrough_pct(55, 16, 1, 0);
        let older = academy_breakthrough_pct(55, 20, 1, 0);
        let older_fits = academy_breakthrough_pct(55, 20, 3, 0);
        assert!(young < older && older < older_fits);
    }

    #[test]
    fn academy_promotion_eventually_happens_by_age_cap() {
        let mut state = crate::state::WorldState::new();
        state.pc_in_academy = true;
        let mut rng = GoatRng::new(7);
        // Terrible outputs, but turning 21 forces graduation.
        let promoted = apply_academy_match(&mut state, 20, ACADEMY_MAX_AGE_YEARS, 1, &mut rng);
        assert!(promoted);
        assert!(!state.pc_in_academy);
        assert_eq!(state.pc_academy_matches, 1);
    }

    #[test]
    fn academy_star_breaks_through_within_two_seasons() {
        // A consistently excellent 18yo prospect should promote within ~60
        // academy matches for virtually every seed.
        let mut failures = 0;
        for seed in 0..20u64 {
            let mut state = crate::state::WorldState::new();
            state.pc_in_academy = true;
            let mut rng = GoatRng::new(seed);
            let mut promoted_in = None;
            for m in 1..=60 {
                if apply_academy_match(&mut state, 75, 18, 3, &mut rng) {
                    promoted_in = Some(m);
                    break;
                }
            }
            if promoted_in.is_none() {
                failures += 1;
            }
        }
        assert!(failures <= 1, "{failures}/20 seeds never promoted a star");
    }

    #[test]
    fn higher_durability_reduces_injury_probability() {
        use crate::tuning::{DURABILITY_X10_MAX, DURABILITY_X10_MIN};
        let energy = Fixed::from_int(70);
        let age_years = 30;
        let lifestyle = 2u8; // Flashy — highest baseline risk, gives headroom either way

        let low_durability = injury_prob(
            energy,
            Intensity::High,
            age_years,
            lifestyle,
            DURABILITY_X10_MIN,
        );
        let high_durability = injury_prob(
            energy,
            Intensity::High,
            age_years,
            lifestyle,
            DURABILITY_X10_MAX,
        );

        assert!(
            high_durability < low_durability,
            "higher durability_x10 must yield strictly lower injury probability: \
             low-durability={low_durability} high-durability={high_durability}"
        );
    }

    #[test]
    fn durability_neutral_value_reproduces_pre_existing_injury_numbers() {
        // Replicates the pre-this-doc four-factor formula inline (fatigue × intensity ×
        // age × lifestyle / 10_000) and asserts the five-factor formula at the neutral
        // durability roll produces the byte-identical result.
        let energy = Fixed::from_int(80);
        let age_years = 25;
        let lifestyle = 1u8; // Balanced

        let energy_pct = energy.to_int().clamp(0, 100) as u32;
        let fatigue_x10 = 10 + 20 * (100 - energy_pct) / 100;
        let intensity_x10 = 10; // Medium
        let age_x10 = 10; // 21..=27
        let lifestyle_x10 = INJURY_LIFESTYLE_X10_BALANCED;
        let pre_existing =
            BASE_INJURY_PER_1000 * fatigue_x10 * intensity_x10 * age_x10 * lifestyle_x10 / 10_000;

        let with_neutral_durability = injury_prob(
            energy,
            Intensity::Medium,
            age_years,
            lifestyle,
            DURABILITY_X10_NEUTRAL as u8,
        );

        assert_eq!(
            with_neutral_durability, pre_existing,
            "neutral durability_x10 must reproduce pre-existing injury_prob output exactly"
        );
    }
}
