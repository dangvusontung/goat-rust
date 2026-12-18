use goat_core::state::{reduce, Intent, WorldState};
use goat_rng::GoatRng;

fn record(s: WorldState, started: bool) -> WorldState {
    reduce(
        s,
        Intent::NationalTeamCallUp {
            called_up: true,
            started,
            goals: 2,
        },
        &mut GoatRng::new(0),
    )
}

#[test]
fn squad_selection_alone_is_no_appearance() {
    let mut s = WorldState::new();
    s.season_number = 1;
    let s = record(s, false);
    assert_eq!((s.pc_season_caps, s.pc_season_international_goals), (0, 0));
}

fn check_closed(s: WorldState) {
    let s = record(s, true);
    let s = reduce(
        s,
        Intent::ApplyNationalTournamentWin {
            is_world_cup: false,
        },
        &mut GoatRng::new(0),
    );
    assert_eq!(
        (
            s.pc_season_caps,
            s.pc_season_international_goals,
            s.pc_season_continental_championships_won
        ),
        (0, 0, 0)
    );
}

#[test]
fn no_international_results_after_retirement() {
    let mut s = WorldState::new();
    s.season_number = 1;
    check_closed(reduce(s, Intent::Retire, &mut GoatRng::new(0)));
}

#[test]
fn no_international_results_after_settlement() {
    let mut s = WorldState::new();
    s.season_number = 1;
    s.pc_seasons_played = 1;
    check_closed(s);
}
