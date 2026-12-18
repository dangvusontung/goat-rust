use goat_bridge::api::pitch_request;
use serde_json::{json, Value};

fn send(request: &Value) -> Value {
    let response = pitch_request(request.to_string()).unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::from_str(&response).unwrap()
}

fn rejected(request: &Value, expected: &str) {
    assert_eq!(pitch_request(request.to_string()).unwrap_err(), expected);
}

fn config(seed: u64, match_id: Option<&Value>) -> Value {
    let mut config = json!({
        "seed": seed, "momentFixture": true, "training": false, "engineVersion": 2,
        "scenario": "career", "role": "forward", "shortClock": true, "mobileRules": true,
        "guarded": true, "defaultRoster": true, "portableMath": true
    });
    if let Some(id) = match_id {
        config["resumeMatchId"] = id.clone();
    }
    config
}

fn start(seed: u64, tick: u64, match_id: Option<&Value>) -> (Value, Vec<Value>) {
    let initial = send(&config(seed, match_id));
    let mut batch = initial[1].clone();
    let mut cursor = json!({"id":initial[0],"turn":0,"tick":batch["endTick"]});
    let mut commands = Vec::new();
    while cursor["tick"] != tick {
        assert_eq!(batch["finished"], false);
        commands.push(advance(&mut cursor, &mut batch));
    }
    (cursor, commands)
}

fn request(cursor: &Value, key: &str, value: Value) -> Value {
    let mut request = cursor.clone();
    request[key] = value;
    request
}

fn advance(cursor: &mut Value, batch: &mut Value) -> Value {
    let command = match batch["decision"]["options"].as_array() {
        Some(options) => request(
            cursor,
            "pick",
            options
                .iter()
                .find(|v| **v == "auto")
                .unwrap_or(&options[0])
                .clone(),
        ),
        None => request(cursor, "continue", json!(true)),
    };
    *batch = send(&command);
    cursor["tick"] = batch["endTick"].clone();
    cursor["turn"] = json!(cursor["turn"].as_u64().unwrap() + 1);
    command
}

fn resolve(cursor: &Value, start: &Value) -> Value {
    let slots = [&start["attacker"], &start["defender"], &start["keeper"]];
    let players: Vec<_> = start["players"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|p| slots.contains(&&p["slot"]))
        .cloned()
        .collect();
    let mut ball = start["ball"].clone();
    let goal = start["direction"] == -1;
    if goal {
        ball["x"] = json!(-0.12);
        ball["y"] = json!(34.0);
        ball["z"] = json!(0.11);
        ball["vx"] = json!(-30.0);
        ball["vy"] = json!(0.0);
    }
    let mut result = request(
        cursor,
        "resolveMoment",
        json!({
            "steps":if goal {241} else {49}, "outcome":if goal {"goal"} else {"carry"},
            "players":players, "ball":ball, "shot":goal
        }),
    );
    result["ticket"] = start["ticket"].clone();
    result
}

#[test]
fn fixtures_resume_retry_and_verify_report() {
    const RECOVERY_PATH: &str = "GOAT_MOMENT_RECOVERY_TEST";
    if let Some(path) = std::env::var_os(RECOVERY_PATH) {
        let journal: Value = serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        let initial = send(&journal["config"]);
        for command in journal["commands"].as_array().unwrap() {
            let mut cmd = command.clone();
            cmd["id"] = initial[0].clone();
            send(&cmd);
        }
        let mut pending = journal["pending"].clone();
        assert_ne!(initial[0], pending["id"]);
        pending["id"] = initial[0].clone();
        let mut begin = pending.clone();
        begin.as_object_mut().unwrap().remove("resolveMoment");
        begin["beginMoment"] = json!(true);
        let snapshot = send(&begin);
        assert_eq!(snapshot["ticket"], pending["ticket"]);
        let ack = send(&pending);
        assert_eq!(ack, journal["ack"]);
        assert_eq!(send(&pending), ack);
        return;
    }
    for (seed, tick, half, direction) in [(2, 377, 1, 1), (1, 755, 2, -1)] {
        let (cursor, commands) = start(seed, tick, None);
        let sync = send(&json!({"id":cursor["id"],"sync":true}));
        let begin = request(&cursor, "beginMoment", json!(true));
        let initial = send(&begin);
        assert_eq!(initial["half"], half);
        assert_eq!(initial["direction"], direction);
        assert_eq!(initial["players"].as_array().unwrap().len(), 22);
        assert_eq!(initial["background"].as_array().unwrap().len(), 19);
        assert_eq!(send(&begin), initial);
        for blocked in ["undo", "continue", "pick", "substitute"] {
            rejected(&request(&cursor, blocked, json!(true)), "Moment is pending");
        }
        let pending = resolve(&cursor, &initial);
        let ack = send(&pending);
        let (steps, sequence_ticks) = if direction < 0 { (241, 6) } else { (49, 2) };
        assert_eq!(ack["endTick"], tick + sequence_ticks);
        assert_eq!(ack["turn"], cursor["turn"].as_u64().unwrap() + 1);
        assert_eq!(
            ack["clock240"],
            initial["clock240"].as_u64().unwrap() + steps
        );
        assert_eq!(
            ack["score"][0],
            initial["score"][0].as_u64().unwrap() + u64::from(direction < 0)
        );
        assert_eq!(send(&pending), ack);
        let mut conflict = pending.clone();
        conflict["resolveMoment"]["steps"] = json!(48);
        rejected(
            &conflict,
            "Moment ticket already resolved with different result",
        );

        let dir = std::env::temp_dir().join(format!(
            "goat-moment-report-{}",
            sync["matchId"].as_str().unwrap()
        ));
        std::fs::create_dir(&dir).unwrap();
        let path = dir.join("recovery.json");
        std::fs::write(
            &path,
            json!({
                "config":config(seed, Some(&sync["matchId"])), "commands":commands,
                "pending":pending, "ack":ack
            })
            .to_string(),
        )
        .unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .arg("--exact")
            .arg("fixtures_resume_retry_and_verify_report")
            .env(RECOVERY_PATH, &path)
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stdout)
        );
        std::fs::remove_file(path).unwrap();

        // Regenerate the same pending ticket in this process to test undo and archive replay.
        let (mut resumed, _) = start(seed, tick, Some(&sync["matchId"]));
        assert_ne!(resumed["id"], cursor["id"]);
        let restored = send(&request(&resumed, "beginMoment", json!(true)));
        assert_eq!(restored, initial);
        let pending = resolve(&resumed, &restored);
        assert_eq!(send(&pending), ack);
        resumed["turn"] = ack["turn"].clone();
        resumed["tick"] = ack["endTick"].clone();

        let undo = request(&resumed, "undo", json!(true));
        assert_eq!(send(&undo), tick);
        rejected(&pending, "Stale session");
        resumed["turn"] = json!(resumed["turn"].as_u64().unwrap() + 1);
        resumed["tick"] = json!(tick);
        let replacement = send(&request(&resumed, "beginMoment", json!(true)));
        assert_ne!(replacement["ticket"], restored["ticket"]);
        let mut batch = send(&resolve(&resumed, &replacement));
        resumed["turn"] = batch["turn"].clone();
        resumed["tick"] = batch["endTick"].clone();

        for _ in 0..1000 {
            if batch["finished"] == true {
                break;
            }
            advance(&mut resumed, &mut batch);
        }
        assert_eq!(batch["finished"], true);
        let mut report_request = request(&resumed, "saveReport", json!(true));
        report_request["historyDir"] = json!(dir);
        let report = send(&report_request);
        assert_eq!(report["version"], 3);
        assert_eq!(
            report["momentSpans"],
            json!([[tick + 1, tick + sequence_ticks, steps]])
        );
        assert_eq!(send(&report_request), report);
        assert_eq!(
            send(&json!({"historyDir":dir,"loadReport":report["id"]})),
            report
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
