//! Versioned 11v11 arithmetic. Keep unmarked V2 checkpoints byte-compatible.
use goat_match::pitch2d::{with_legacy_hypot, Match};

fn kickoff() -> Match {
    let mut game = Match::new(42, false, None);
    game.enable_version_two();
    game.enable_mobile_rules();
    game.enable_short_clock();
    game
}

fn finish(mut game: Match) -> String {
    game.headless_ticks(usize::MAX).unwrap();
    assert_eq!(game.scoreboard(), [1, 0]);
    assert_eq!(game.records().len(), 338);
    game.state_digest().unwrap()
}

#[test]
fn unmarked_v2_reproduces_both_historical_distance_kernels() {
    let game = kickoff();
    let bytes = serde_json::to_vec(&game).unwrap();
    let restored: Match = serde_json::from_slice(&bytes).unwrap();
    assert!(serde_json::to_value(&restored)
        .unwrap()
        .get("portable_math")
        .is_none());
    assert_eq!(serde_json::to_vec(&restored).unwrap(), bytes);
    assert_eq!(
        with_legacy_hypot(false, || finish(game)),
        "eb235bd53796043d"
    );
    assert_eq!(
        with_legacy_hypot(true, || finish(restored)),
        "d1dcc450fa945a7d"
    );
}

#[test]
fn portable_digest_survives_frame_batches_json_and_nested_legacy_retry() {
    let mut game = kickoff();
    game.enable_portable_math();
    assert_eq!(serde_json::to_value(&game).unwrap()["portable_math"], true);
    let expected = "a622fff48ebade1a";
    assert_eq!(finish(game.clone()), expected);
    for android in [false, true] {
        with_legacy_hypot(android, || {
            let mut mixed = game.clone();
            mixed.advance_limit(None, 17).unwrap();
            let encoded = serde_json::to_vec(&mixed).unwrap();
            let restored: Match = serde_json::from_slice(&encoded).unwrap();
            assert_eq!(serde_json::to_vec(&restored).unwrap(), encoded);
            assert_eq!(finish(restored), expected);
        });
    }
}
