use goat_core::{
    generation::CreationChoices,
    positions::PrimaryPosition,
    state::{reduce, Intent, PeerState, WorldState},
};
use goat_meta::{career_legacy, settle_weekly_season};
use goat_rng::GoatRng;

fn completed_season() -> WorldState {
    let choices = CreationChoices {
        name: "Test Player".into(),
        primary_position: PrimaryPosition::ST,
        primary_role: None,
        nationality: "England".into(),
        club: "Burnley".into(),
    };
    let mut s = reduce(
        WorldState::new(),
        Intent::CreatePlayer { seed: 42, choices },
        &mut GoatRng::new(0),
    );
    s.season_number = 1;
    s.season_round = 38;
    s
}

#[test]
fn international_results_survive_settlement_and_season_reset_once() {
    let mut s = completed_season();
    for intent in [
        Intent::NationalTeamCallUp {
            called_up: false,
            started: false,
            goals: 0,
        },
        Intent::NationalTeamCallUp {
            called_up: true,
            started: true,
            goals: 2,
        },
        Intent::ApplyNationalTournamentWin { is_world_cup: true },
    ] {
        s = reduce(s, intent, &mut GoatRng::new(0));
    }
    let (s, summary) = settle_weekly_season(s, 38, 3);
    assert!(summary.is_some());
    let (s, summary) = settle_weekly_season(s, 38, 3);
    assert!(summary.is_none());
    let s = reduce(
        s,
        Intent::StartSeason { fixtures: vec![] },
        &mut GoatRng::new(0),
    );
    assert_eq!(s.pc_season_caps, 0);
    let ev = career_legacy(&s).evidence;
    assert_eq!(ev.career_caps, 1);
    assert_eq!(ev.career_international_goals, 2);
    assert_eq!(ev.career_world_cups_won, 1);
    assert_eq!(ev.career_continental_championships_won, 0);
}

#[test]
fn rivalry_compares_both_players_after_the_same_fifth_season() {
    let mut s = completed_season();
    s.season_number = 5;
    s.pc_seasons_played = 4;
    s.pc_career_matches = 80;
    s.pc_career_output_sum = 80 * 55;
    s.pc_season_matches = 38;
    s.pc_season_output = 38 * 100;
    s.pc_peers = vec![PeerState {
        name: "Peer".into(),
        nationality: "England".into(),
        seed: 12,
        career_matches: 100,
        career_goals: 0,
        avg_output: 70,
        titles: 0,
    }];
    let (s, _) = settle_weekly_season(s, 38, 1);
    let peer = i64::from(s.pc_peers[0].avg_output);
    let avg = s.pc_career_output_sum / i64::from(s.pc_career_matches);
    assert!((peer - avg).abs() <= 8 && peer - 55 > 8);
    assert_eq!(s.pc_rival_idx, Some(0));
    assert_eq!(s.pc_rival_declared_season, Some(5));
}
