use goat_match::pitch2d::Match;
use serde_json::json;

// Pin numeric observations from the original engine, independent of the new report oracles.
#[test]
fn seed_42_openings_and_full_time() {
    for (mode, interactive, drill, wide) in [
        ("normal", false, None, None),
        ("training", true, None, None),
        ("demo", false, Some(false), None),
        ("wide_defend", true, None, Some(true)),
        ("wide_attack", true, None, Some(false)),
    ] {
        let mut game = Match::new(42, interactive, drill);
        if mode == "training" {
            game.enable_training();
        }
        if let Some(defend) = wide {
            game.enable_wide_training(defend, false);
        }
        let batch = game.advance(None).unwrap();
        let last = serde_json::to_value(batch.frames.last().unwrap()).unwrap();
        let observation = json!([
            batch.frames.len(),
            last["score"],
            last["shots"],
            batch.decision.as_ref().map(|d| &d["kind"])
        ]);
        assert_eq!(last["xy"].as_array().unwrap().len(), 46);
        assert_eq!(last["head"].as_array().unwrap().len(), 22);
        let expected = match mode {
            "normal" => json!([27001, [5, 6], [19, 20], null]),
            "demo" => json!([36, [0, 0], [0, 0], null]),
            "wide_defend" => json!([1, [0, 0], [0, 0], "move"]),
            _ => json!([1, [0, 0], [0, 0], "ball"]),
        };
        assert_eq!(observation, expected, "{mode}");
    }
}
