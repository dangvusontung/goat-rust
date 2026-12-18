use goat_core::state::{reduce, Intent, WorldState};
use goat_rng::GoatRng;

#[test]
fn sponsorship_is_gated_one_off_and_bounded() {
    let mut state = WorldState::new();
    let mut rng = GoatRng::new(9);
    state.pc_sporting_rep = 1;
    state.pc_marketability = 100;
    state = reduce(state, Intent::SignSponsor { tier: 4 }, &mut rng);
    assert_eq!(state.pc_sponsor_tier, 0);
    state = reduce(state, Intent::SignSponsor { tier: 3 }, &mut rng);
    assert_eq!(state.pc_sporting_rep, 0);
    let score = state.pc_lifestyle_score;
    state = reduce(state, Intent::SignSponsor { tier: 3 }, &mut rng);
    assert_eq!(state.pc_lifestyle_score, score);
    state = reduce(
        state,
        Intent::ApplyLifeEvent {
            thread: 0,
            delta: i32::MAX,
        },
        &mut rng,
    );
    assert_eq!(state.pc_relationships[0], 100);
}

#[test]
fn economic_settlement_decrements_contract_and_preserves_capital_limits() {
    let mut state = WorldState::new();
    let mut rng = GoatRng::new(9);
    state.pc_contract_seasons_left = 2;
    state.pc_business_value = i64::MAX - 5;
    state.pc_savings = 20;
    state = reduce(state, Intent::InvestInBusiness { amount: 20 }, &mut rng);
    assert_eq!(state.pc_savings, 15);
    assert_eq!(state.pc_business_value, i64::MAX);
    state = reduce(
        state,
        Intent::SettleSeasonEconomy {
            season_bonus: i64::MAX,
        },
        &mut rng,
    );
    assert_eq!(state.pc_contract_seasons_left, 1);
    assert!(state.pc_savings > 0);
    assert!(state.pc_business_value > 0);
}
