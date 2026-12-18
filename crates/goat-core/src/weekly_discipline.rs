//! Commit a weekly fixture and the player's cards as one operation, in that order.
//! Existing bans are served by this round. Cards issued today affect future rounds.
use crate::state::{reduce, Intent, WorldState};
use goat_calendar::{CompetitionId, FixtureImportance};
use goat_rng::GoatRng;

pub struct WeeklyRound {
    pub competition_id: CompetitionId,
    pub pc_goals: u32,
    pub pc_assists: u32,
    pub pc_decisive_count: u32,
    pub pc_clutch_count: u32,
    pub fixture_importance: FixtureImportance,
    pub pc_output: i32,
    pub pc_result: i8,
    pub round_results: Vec<(u8, u8, u32, u32)>,
    pub rest_weeks: u32,
    pub week_ends: bool,
    pub yellow_cards: u32,
    pub red_card: bool,
}

impl WeeklyRound {
    pub fn apply(self, state: WorldState) -> WorldState {
        let state = reduce(
            state,
            Intent::ApplyRoundResult {
                competition_id: self.competition_id,
                pc_goals: self.pc_goals,
                pc_assists: self.pc_assists,
                pc_decisive_count: self.pc_decisive_count,
                pc_clutch_count: self.pc_clutch_count,
                fixture_importance: self.fixture_importance,
                pc_output: self.pc_output,
                pc_result: self.pc_result,
                round_results: self.round_results,
                rest_weeks: self.rest_weeks,
                week_ends: self.week_ends,
            },
            &mut GoatRng::new(0),
        );
        if self.yellow_cards == 0 && !self.red_card {
            return state;
        }
        reduce(
            state,
            Intent::ApplyCardResult {
                competition_id: self.competition_id,
                yellow_cards: self.yellow_cards,
                red_card: self.red_card,
            },
            &mut GoatRng::new(0),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn league(yellow_cards: u32, red_card: bool) -> WeeklyRound {
        WeeklyRound {
            competition_id: 1,
            pc_goals: 0,
            pc_assists: 0,
            pc_decisive_count: 0,
            pc_clutch_count: 0,
            fixture_importance: FixtureImportance::League,
            pc_output: 0,
            pc_result: 0,
            round_results: vec![],
            rest_weeks: 0,
            week_ends: true,
            yellow_cards,
            red_card,
        }
    }

    #[test]
    fn fifth_yellow_and_red_apply_to_future_matches_in_the_same_competition() {
        for (previous, yellow, red, banned) in [(4, 1, false, 1), (0, 0, true, 2), (4, 1, true, 3)]
        {
            let mut state = WorldState::new();
            state.pc_yellow_cards_season = previous;
            state = league(yellow, red).apply(state);
            assert_eq!(state.pc_suspension_matches_remaining(1), banned);
            state = reduce(
                state,
                Intent::ApplyOrbitMatchResult { competition_id: 2 },
                &mut GoatRng::new(0),
            );
            assert_eq!(state.pc_suspension_matches_remaining(1), banned);
            for remaining in (0..banned).rev() {
                state = league(0, false).apply(state);
                assert_eq!(state.pc_suspension_matches_remaining(1), remaining);
            }
        }
    }
}
