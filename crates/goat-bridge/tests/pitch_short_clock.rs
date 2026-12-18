use goat_bridge::api::pitch_request;
use serde_json::{json, Value};
fn send(command: Value) -> Value {
    serde_json::from_str(&pitch_request(command.to_string()).unwrap()).unwrap()
}
#[test]
fn short_clock_preserves_movement_and_reaches_full_time_in_two_short_halves() {
    for version in [1, 2] {
        let config =
            json!({"seed":42,"scenario":"strongStrong","engineVersion":version,"mobileRules":true});
        let standard = send(config.clone());
        let mut short = config;
        short["shortClock"] = true.into();
        let start = send(short);
        let mut batch = start[1].clone();
        let first = standard[1]["frames"].as_array().unwrap();
        for (old, new) in first
            .iter()
            .zip(batch["frames"].as_array().unwrap())
            .take(20)
        {
            assert_eq!(old["xy"], new["xy"]);
        }
        let id = &start[0];
        let mut ticks = 0;
        let mut second = false;
        loop {
            for frame in batch["frames"].as_array().unwrap() {
                let clock = &frame["clock"];
                if ticks == 5 {
                    assert_eq!(clock, &json!([1, 150]));
                }
                if clock == &json!([2, 0]) {
                    second = true;
                }
                ticks += 1;
            }
            if batch["finished"] == true {
                break;
            }
            let mut cmd = json!({"id":id,"tick":ticks-1});
            if let Some(choices) = batch["decision"]["options"].as_array() {
                cmd["pick"] = choices
                    .iter()
                    .find(|p| **p == "auto")
                    .unwrap_or(&choices[0])
                    .clone();
            } else {
                cmd["continue"] = true.into();
            }
            batch = send(cmd);
        }
        assert!(second && ticks >= 901, "{ticks}");
        if version == 2 {
            let dir = std::env::temp_dir().join(format!("goat-short-clock-{}", std::process::id()));
            let report = send(json!({"id":id,"tick":ticks-1,"historyDir":dir,"saveReport":true}));
            assert_eq!(report["clockScale"], 30);
            let dead: usize = report["deadSpans"]
                .as_array()
                .unwrap()
                .iter()
                .map(|span| (span[1].as_u64().unwrap() - span[0].as_u64().unwrap() + 1) as usize)
                .sum();
            assert_eq!(ticks, 901 + dead);
            let replay = send(json!({"historyDir":dir,"replayReport":report["id"]}));
            assert_eq!(replay["teams"], report["teams"]);
            check_history_integrity(&dir, report);
            std::fs::remove_dir_all(dir).unwrap();
        }
    }
}

// Exercise the public bridge paths with the same completed match and digest.
fn check_history_integrity(dir: &std::path::Path, report: Value) {
    let id = report["id"].as_str().unwrap();
    let load = json!({"historyDir":dir,"loadReport":id});
    let replay = json!({"historyDir":dir,"replayReport":id});
    assert_eq!(send(load.clone()), report);

    let legacy = dir.join(format!("{id}.json"));
    std::fs::remove_file(dir.join(format!("{id}.pitch"))).unwrap();
    let write = |value: &Value| std::fs::write(&legacy, value.to_string()).unwrap();
    write(&report);
    assert_eq!(send(load.clone()), report);
    assert_eq!(send(replay.clone())["actions"], report["actions"]);

    let reject = |value: Value, error: &str| {
        write(&value);
        for command in [&load, &replay] {
            assert_eq!(pitch_request(command.to_string()).unwrap_err(), error);
        }
    };
    let mut edited = report.clone();
    edited["teams"][0]["goals"] = json!(999);
    reject(edited, "Replay team totals mismatch");
    let mut edited = report.clone();
    edited["actions"][0]["tick"] = json!(999);
    reject(edited, "Replay action mismatch");
    let mut edited = report.clone();
    edited["actions"] = json!([]);
    reject(edited, "Replay action mismatch");

    let archive = json!({"version":1,"teams":report["teams"],"actions":report["actions"]});
    write(&archive);
    let mut display = send(load.clone());
    assert!(display["names"].as_array().unwrap().len() >= 22);
    assert!(display["firstHalfTicks"].as_u64().unwrap() > 0);
    display.as_object_mut().unwrap().remove("names");
    display.as_object_mut().unwrap().remove("firstHalfTicks");
    assert_eq!(display, archive);
    assert_eq!(std::fs::read_to_string(&legacy).unwrap(), archive.to_string());
    for (key, invalid) in [("names", json!([1])), ("firstHalfTicks", json!("bad")), ("deadSpans", json!([1]))] {
        let mut bad = archive.clone();
        bad[key] = invalid.clone();
        write(&bad);
        assert!(pitch_request(load.to_string()).is_err());
        let mut bad = report.clone();
        bad[key] = invalid;
        write(&bad);
        assert!(pitch_request(load.to_string()).is_err());
    }
    write(&archive);
    assert_eq!(
        pitch_request(replay.to_string()).unwrap_err(),
        "Unsupported replay version"
    );
}
