//! Season awards: league Best XI and Player of the Year.
//!
//! Awards are seeded and deterministic. AI competitors are generated from
//! (world_seed, season, candidate_idx) — never from real player stats.
//! The PC can win or lose; losing to a rival must be possible.

use goat_rng::{GoatRng, RngSource};

/// Result of one award computation.
#[derive(Debug, Clone)]
pub struct AwardResult {
    pub award_name: &'static str,
    pub winner_name: String,
    pub runner_up_name: Option<String>,
    pub pc_won: bool,
    /// PC's score used for comparison (output avg 0–100 or goal count).
    pub pc_score: i32,
    /// Winner's score (same unit as pc_score).
    pub winner_score: i32,
}

/// AI candidate names pool (deterministically indexed).
const AI_NAMES: &[&str] = &[
    "A. Ferreira",
    "L. Petersen",
    "M. Ibarra",
    "K. Tanaka",
    "R. Boateng",
    "S. Novak",
    "T. Reyes",
    "V. Kline",
    "D. Moreau",
    "C. Osei",
    "J. Haas",
    "P. Svensson",
    "N. Kalinda",
    "B. Varga",
    "O. Diouf",
    "F. Mota",
];

/// Generate an AI competitor score for this season.
fn ai_competitor_score(
    world_seed: u64,
    season: u32,
    candidate_idx: u8,
    base_min: i32,
    base_max: i32,
) -> i32 {
    // Hash-mix seed for a stochastic AI competitor score. This is a scramble, not an
    // arithmetic quantity — wrapping is the correct semantics (matches release-mode
    // behavior), not a bug being papered over.
    let mut rng = GoatRng::new(
        world_seed
            ^ (season as u64).wrapping_mul(0x9e3779b97f4a7c15)
            ^ (candidate_idx as u64).wrapping_mul(0xdeadbeef),
    );
    let range = (base_max - base_min).max(1) as u64;
    base_min + rng.next_range_u64(0, range - 1) as i32
}

/// Stable order preserves the existing tie rule (player first, then AI pool order).
fn rank_award(
    award_name: &'static str,
    pc_name: &str,
    pc_score: i32,
    ai: impl Iterator<Item = (i32, &'static str)>,
) -> AwardResult {
    let mut candidates = vec![(pc_score, pc_name, true)];
    candidates.extend(ai.map(|(score, name)| (score, name, false)));
    candidates.sort_by_key(|&(score, _, _)| std::cmp::Reverse(score));
    let (winner_score, winner_name, pc_won) = candidates[0];
    AwardResult {
        award_name,
        winner_name: winner_name.to_string(),
        runner_up_name: candidates.get(1).map(|(_, name, _)| name.to_string()),
        pc_won,
        pc_score,
        winner_score,
    }
}

/// Compute Player of the Year using average season output.
pub fn compute_player_of_year(
    pc_name: &str,
    pc_output: i32,
    _pc_goals: u32,
    season: u32,
    world_seed: u64,
) -> AwardResult {
    rank_award(
        "Player of the Year",
        pc_name,
        pc_output,
        (0..8).map(|i| {
            (
                ai_competitor_score(world_seed, season, i, 55, 90),
                AI_NAMES[i as usize],
            )
        }),
    )
}

/// Compute the League Golden Boot (top scorer) for the PC's division.
pub fn compute_golden_boot(
    pc_name: &str,
    pc_goals: u32,
    season: u32,
    world_seed: u64,
) -> AwardResult {
    rank_award(
        "Golden Boot",
        pc_name,
        pc_goals as i32,
        (8..16).map(|i| {
            (
                ai_competitor_score(world_seed, season, i, 5, 28),
                AI_NAMES[i as usize],
            )
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn award_ties_keep_player_priority_and_ai_order() {
        let rivals = [(90, "First"), (90, "Second")];
        let win = rank_award("Award", "Player", 90, rivals.into_iter());
        assert!(win.pc_won);
        assert_eq!(win.runner_up_name.as_deref(), Some("First"));
        let loss = rank_award("Award", "Player", 89, rivals.into_iter());
        assert!(!loss.pc_won);
        assert_eq!(loss.winner_name, "First");
        assert_eq!(loss.runner_up_name.as_deref(), Some("Second"));
    }

    #[test]
    fn second_place_includes_the_player_in_either_award() {
        for (start, low, high) in [(0, 55, 90), (8, 5, 28)] {
            let mut scores: Vec<_> = (start..start + 8)
                .map(|i| ai_competitor_score(42, 1, i, low, high))
                .collect();
            scores.sort_unstable();
            let score = scores[7] - 1;
            assert!(score > scores[6], "{scores:?}");
            let result = if start == 0 {
                compute_player_of_year("Player", score, 0, 1, 42)
            } else {
                compute_golden_boot("Player", score as u32, 1, 42)
            };
            assert!(!result.pc_won);
            assert_eq!(result.runner_up_name.as_deref(), Some("Player"));
        }
    }
}
