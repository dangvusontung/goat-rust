//! Legacy evidence and axis computation.
//!
//! Evidence is accumulated during play (stored in WorldState counters).
//! Axes are computed on demand — never stored as truth, always re-derived.

use goat_core::state::WorldState;
use goat_fixed::Fixed;

/// Raw accumulated career evidence. All fields are simple counters from WorldState.
#[derive(Debug, Clone, Copy, Default)]
pub struct LegacyEvidence {
    pub career_goals: u32,
    // BL5.1: `pc_career_assists` exists on WorldState but is deliberately NOT fed in
    // here — Legacy stays goals-only until the assist-weighting design question is
    // asked. Future hook: add `career_assists` and let a later axis pass weight it.
    pub career_matches: u32,
    /// Sum of per-match output scores (0–100 each).
    pub career_output_sum: i64,
    /// Best single-season average output (0–100).
    pub best_season_avg_output: i32,
    pub seasons_played: u32,
    /// Goals or assists in finals or decisive moments.
    pub decisive_moments: u32,
    /// Player-of-year award wins.
    pub player_of_year_wins: u32,
    /// League titles won.
    pub league_titles: u32,
    /// Distinct clubs served.
    pub clubs_served: u32,
    /// Longest consecutive tenure at one club (in seasons).
    pub longest_club_tenure: u32,
    /// Cumulative count of standout/big-match performances, career-wide (Design round 1).
    pub career_standout_matches: u32,
    /// Career-peak OVR (talent ceiling, not match-performance average).
    pub career_best_ovr: i32,
    /// Cumulative count of AgitateForTransfer escalations, career-wide.
    pub career_transfer_requests: u32,
    /// National-team caps won, career-wide (Design round 2, Doc B §B.4) — a minimal
    /// legacy-evidence counter for the new call-up/tactical-fit layer so international
    /// honors aren't entirely disconnected from the Pantheon. No school-weighting logic
    /// reads this yet (out of scope this round); it's raw evidence for a future axis pass.
    pub career_caps: u32,
    /// Goals scored while capped for the national team, career-wide.
    pub career_international_goals: u32,
    /// World Cups won with the PC's nation, career-wide (Design round 4, Slice 4 §4.5) --
    /// a minimal legacy-evidence counter mirroring `career_caps` exactly. No
    /// school-weighting logic reads this yet (raw evidence for a future axis pass).
    pub career_world_cups_won: u32,
    /// Continental championships won with the PC's nation, career-wide.
    pub career_continental_championships_won: u32,
}

/// The 7+1 legacy axes (all 0–100 Fixed).
///
/// HeadToHead is neutral. Use career_legacy for a player with an off-pitch profile.
#[derive(Debug, Clone, Copy)]
pub struct LegacyAxes {
    /// Trophy haul + decisive contributions to winning.
    pub winning: Fixed,
    /// Awards and nominations received.
    pub accolades: Fixed,
    /// Career-long performance level.
    pub output: Fixed,
    /// Career duration and availability.
    pub longevity: Fixed,
    /// Performance in decisive moments and finals.
    pub decisive: Fixed,
    /// One-club loyalty and club tenure.
    pub loyalty: Fixed,
    /// Public profile and marketability (neutral without career data).
    pub icon: Fixed,
    /// Head-to-head vs contemporaries (stub at 50).
    pub head_to_head: Fixed,
}

impl LegacyAxes {
    pub const STUB_50: Fixed = Fixed::raw(50_000);

    /// Index order used by school weight arrays.
    pub fn as_array(&self) -> [Fixed; 8] {
        [
            self.winning,
            self.accolades,
            self.output,
            self.longevity,
            self.decisive,
            self.loyalty,
            self.icon,
            self.head_to_head,
        ]
    }
}

/// Complete career projection shared by live views and retirement verdicts.
pub struct CareerLegacy {
    pub evidence: LegacyEvidence,
    pub axes: LegacyAxes,
    pub rankings: [(Fixed, usize, usize); crate::pantheon::NUM_SCHOOLS],
}

/// Always derive Icon from the same career snapshot as the sporting evidence.
pub fn career_legacy(state: &WorldState) -> CareerLegacy {
    let evidence = LegacyEvidence {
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
    };
    let mut axes = compute_axes(&evidence);
    axes.icon = icon_axis(
        state.pc_marketability,
        state.pc_character_rep,
        state.pc_sponsor_tier,
        state.pc_bankrupt,
    );
    let rankings = crate::pantheon::all_rankings(&evidence, &axes);
    CareerLegacy {
        evidence,
        axes,
        rankings,
    }
}

/// Derive axes from sporting evidence alone. Icon defaults to neutral here.
///
/// All formulas use integer arithmetic to stay deterministic.
pub fn compute_axes(ev: &LegacyEvidence) -> LegacyAxes {
    // ── Winning ───────────────────────────────────────────────────────────────
    // League titles carry heavy weight; decisive moments round it out.
    let winning_raw = (ev.league_titles * 20 + ev.decisive_moments * 5).min(100);
    let winning = Fixed::from_int(winning_raw as i32);

    // ── Accolades ─────────────────────────────────────────────────────────────
    let accolades_raw =
        (ev.player_of_year_wins * 35 + ev.league_titles * 5 + ev.decisive_moments * 2).min(100);
    let accolades = Fixed::from_int(accolades_raw as i32);

    // ── Output ────────────────────────────────────────────────────────────────
    // Average career output + best season avg, equally weighted.
    let avg_output = if ev.career_matches > 0 {
        (ev.career_output_sum / ev.career_matches as i64).clamp(0, 100) as i32
    } else {
        0
    };
    let output_raw = ((avg_output + ev.best_season_avg_output) / 2).clamp(0, 100);
    let output = Fixed::from_int(output_raw);

    // ── Longevity ─────────────────────────────────────────────────────────────
    // 300+ matches = 100; scales linearly.
    let longevity_raw = ((ev.career_matches as i32 * 100) / 300).clamp(0, 100);
    let longevity = Fixed::from_int(longevity_raw);

    // ── Decisive ──────────────────────────────────────────────────────────────
    let decisive_raw = (ev.decisive_moments as i32 * 10).clamp(0, 100);
    let decisive = Fixed::from_int(decisive_raw);

    // ── Loyalty ───────────────────────────────────────────────────────────────
    // One club = 100; each additional club costs 20; tenure bonus scales it up.
    let clubs_pen = (ev.clubs_served.saturating_sub(1) * 20).min(80) as i32;
    let tenure_bonus = (ev.longest_club_tenure as i32 * 5).min(20);
    let loyalty_raw = (100 - clubs_pen + tenure_bonus).clamp(0, 100);
    let loyalty = Fixed::from_int(loyalty_raw);

    LegacyAxes {
        winning,
        accolades,
        output,
        longevity,
        decisive,
        loyalty,
        icon: LegacyAxes::STUB_50,
        head_to_head: LegacyAxes::STUB_50,
    }
}

/// The Icon legacy axis (0–100) from a career's off-pitch life (Phase 10): marketability
/// and Character reputation set the base, a high sponsor profile lifts fame, and a
/// bankrupt ex-star is a cautionary Icon tale. A "neutral" career (marketability 50,
/// character 50, no sponsor, solvent) returns exactly 50 — matching the old `STUB_50`, so
/// callers that don't supply off-pitch data are unaffected. `compute_axes` is unchanged,
/// so the frozen `golden_legacy` axis values do not move; the verdict screen substitutes
/// this richer Icon axis when rendering the ending.
pub fn icon_axis(
    marketability: i32,
    character_rep: i32,
    sponsor_tier: u8,
    bankrupt: bool,
) -> Fixed {
    let base = (marketability.clamp(0, 100) + character_rep.clamp(0, 100)) / 2;
    let fame = (sponsor_tier.min(3) as i32) * 8; // a global sponsor profile = +24 fame
    let bankruptcy = if bankrupt { 20 } else { 0 };
    Fixed::from_int((base + fame - bankruptcy).clamp(0, 100))
}

/// Axis names for TUI display, indexed by LegacyAxes::as_array() order.
pub const AXIS_NAMES: [&str; 8] = [
    "Winning",
    "Accolades",
    "Output",
    "Longevity",
    "Decisive",
    "Loyalty",
    "Icon",
    "Head-to-Head",
];
