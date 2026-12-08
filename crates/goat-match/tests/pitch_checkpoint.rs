use goat_match::pitch2d::Match;

#[test]
fn batch_sizes_checkpoint_and_headless_preserve_state() {
    let mut headless = Match::new(42, false, None);
    headless.enable_version_two();
    let mut seed = headless.clone();
    let expected_events = headless.headless_ticks(usize::MAX).unwrap();
    let expected_state = serde_json::to_vec(&headless).unwrap();
    for size in [1, 17, 50] {
        let mut game = seed.clone();
        let mut events = Vec::new();
        let mut restored = false;
        loop {
            let batch = game.advance_limit(None, size).unwrap();
            assert!(!batch.frames.is_empty());
            events.extend(batch.events);
            if !restored {
                let checkpoint = serde_json::to_vec(&game).unwrap();
                game = serde_json::from_slice(&checkpoint).unwrap();
                restored = true;
            }
            if batch.finished {
                break;
            }
        }
        assert_eq!(events, expected_events);
        assert_eq!(serde_json::to_vec(&game).unwrap(), expected_state);
    }
    assert_eq!(seed.advance(None).unwrap().frames.len(), 50);
}
