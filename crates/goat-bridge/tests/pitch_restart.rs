use goat_bridge::api::pitch_request;
use goat_match::pitch2d::Match;
use serde_json::{json, Value};

fn request(cmd: Value) -> Value {
    serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
}

fn pick(batch: &Value) -> Option<&Value> {
    let options = batch["decision"]["options"].as_array()?;
    Some(
        options
            .iter()
            .find(|v| **v == "auto")
            .unwrap_or(&options[0]),
    )
}

#[test]
fn mobile_restart_is_actionable_once_then_continues_and_replays() {
    let start = request(
        json!({"seed":42, "engineVersion":2, "scenario":"strongStrong",
                               "mobileRules":true, "shortClock":true}),
    );
    let id = &start[0];
    let mut batch = start[1].clone();
    let mut frames_seen = 0;
    let mut windows = 0;
    loop {
        let frames = batch["frames"].as_array().unwrap();
        assert!((1..=50).contains(&frames.len()));
        frames_seen += frames.len();
        let tick = frames_seen - 1;
        assert_eq!(batch["endTick"], tick);
        // The remaining countdown frames belong to the next batch.
        for (i, frame) in frames.iter().enumerate() {
            if frame["dead"] == 4 {
                assert_eq!(
                    i + 1,
                    frames.len(),
                    "missed restart in batch ending at {tick}"
                );
                assert!(!batch["restart"].is_null());
            }
        }
        if batch["finished"] == true {
            break;
        }
        if !batch["restart"].is_null() {
            assert_eq!(frames.last().unwrap()["dead"], 4);
            assert!(pick(&batch).is_none());
            windows += 1;
            if windows == 1 {
                let bench = request(json!({"id":id, "tick":tick, "bench":0}));
                let sub = json!({"id":id, "tick":tick, "substitute":2, "reserve":bench[1]["id"]});
                let changed = request(sub.clone());
                assert_eq!(request(json!({"id":id, "tick":tick, "undo":true})), tick);
                assert_eq!(request(sub), changed);
            }
        }
        batch = match pick(&batch) {
            Some(choice) => request(json!({"id":id,"tick":tick,"pick":choice})),
            None => request(json!({"id":id,"tick":tick,"continue":true})),
        };
    }
    assert!(windows > 0);
    let dir = std::env::temp_dir().join(format!("goat-restart-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    let report = request(json!({"id":id,"tick":frames_seen-1,"saveReport":true,"historyDir":dir}));
    let replay = request(json!({"historyDir":dir,"replayReport":report["id"]}));
    assert_eq!(replay["teams"], report["teams"]);
    assert_eq!(replay["actions"], report["actions"]);
    std::fs::remove_dir_all(dir).unwrap();

    // Replay must also stop at historical commands inside the pause.
    let mut game: Match = serde_json::from_value(report["initial"].clone()).unwrap();
    let mut state = game.headless_batch(None).unwrap();
    for cmd in report["commands"].as_array().unwrap() {
        while state.0 < cmd["tick"].as_u64().unwrap() as usize {
            assert!(game.can_continue());
            state = game.headless_batch(None).unwrap();
        }
        assert_eq!(cmd["tick"], state.0);
        if let Some(reserve) = cmd["reserve"].as_u64() {
            let later = state.0 + 2;
            assert_eq!(
                game.headless_batch_until(None, Some(later as u64)).unwrap(),
                (later, false)
            );
            game.substitute(2, reserve as usize).unwrap();
            return;
        }
        state = game.headless_batch(Some(&cmd["pick"])).unwrap();
    }
    panic!("missing substitution command");
}
