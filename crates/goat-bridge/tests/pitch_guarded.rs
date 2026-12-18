use goat_bridge::api::{new_game, pitch_request, save_game};
use serde_json::{json, Value};
use std::fs;

fn send(cmd: Value) -> Value {
    serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
}

#[test]
fn guarded_rejects_reused_cursor_and_prefers_snapshot() {
    let config = json!({"seed":42,"engineVersion":2,"guarded":true,"defaultRoster":true});
    let generated = send(config.clone());
    let path = std::env::temp_dir().join(format!("goat-guarded-{}", std::process::id()));
    new_game("Snapshot".into(), 0, 0, 77, 0, None);
    assert!(save_game(path.to_str().unwrap().into()));
    new_game("Different".into(), 0, 0, 99, 0, None);
    let resumed = send(config);
    assert!(generated[2] == resumed[2], "default lineup changed");
    assert!(generated[1] == resumed[1]);
    let seed = json!({"seed":42,"engineVersion":2,"guarded":true,"mobileRules":true,
        "shortClock":true,"snapshotPath":path});
    let start = send(seed.clone());
    fs::remove_file(path).unwrap();
    assert_eq!(start[2][9], "Snapshot");
    let id = &start[0];
    let tick = &start[1]["endTick"];
    let options = start[1]["decision"]["options"].as_array().unwrap();
    let pick = json!({"id":id,"tick":tick,"pick":options[0],"turn":0});
    let next = send(pick.clone());
    let undo = json!({"id":id,"tick":next["endTick"],"turn":1,"undo":true});
    assert_eq!(send(undo.clone()), *tick);
    assert!(
        pitch_request(pick.to_string()).is_err(),
        "stale pick accepted after undo"
    );
    assert!(pitch_request(seed.to_string()).is_err());
    for bad in [
        json!("../1-2"),
        json!("1-2-3"),
        json!("0-1"),
        json!(42),
        json!(""),
    ] {
        let invalid = json!({"seed":42,"engineVersion":2,"guarded":true,"resumeMatchId":bad});
        assert!(pitch_request(invalid.to_string()).is_err());
    }
    assert!(pitch_request(json!({"seed":42,"resumeMatchId":"1-2"}).to_string()).is_err());
    let sync = || send(json!({"id":id,"sync":true}));
    assert_eq!(sync()["turn"], 2);
    assert_eq!(sync()["endTick"], *tick);
    for cmd in [
        json!({"id":id,"tick":tick,"pick":options[0]}),
        json!({"id":id,"tick":tick.as_u64().unwrap()+1,"turn":2,"pick":options[0]}),
        json!({"id":id,"tick":tick,"pick":"invalid","turn":2}),
        json!({"id":id,"tick":tick,"continue":true,"turn":2}),
        json!({"id":id,"tick":tick,"turn":2,"undo":true}),
    ] {
        assert!(pitch_request(cmd.to_string()).is_err());
    }
    assert_eq!(sync()["turn"], 2);
    let mut revised = pick;
    revised["turn"] = json!(2);
    let gate = std::sync::Barrier::new(2);
    let submit = || {
        gate.wait();
        pitch_request(revised.to_string())
    };
    let (left, right) = std::thread::scope(|scope| {
        let other = scope.spawn(submit);
        (submit(), other.join().unwrap())
    });
    assert_ne!(left.is_ok(), right.is_ok());
    assert!(serde_json::from_str::<Value>(&left.or(right).unwrap()).unwrap() == next);
    assert!(pitch_request(undo.to_string()).is_err());
    assert_eq!(sync()["turn"], 3);
}

#[test]
fn reject_unknown_or_incomplete_history() {
    let dir = std::env::temp_dir().join(format!("goat-invalid-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let cmd = json!({"historyDir":dir,"loadReport":"1"}).to_string();
    for report in [
        json!({"version":99}),
        json!({}),
        json!({"version":1}),
        json!({"version":1,"teams":[{},{}],"actions":[]}),
        json!({"version":2}),
    ] {
        fs::write(dir.join("1.json"), report.to_string()).unwrap();
        assert!(pitch_request(cmd.clone()).is_err(), "accepted {report}");
    }
    fs::remove_dir_all(dir).unwrap();
}
