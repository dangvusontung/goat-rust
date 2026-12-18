use goat_bridge::api::{new_game, pitch_request, save_game};
use serde_json::{json, Value};
use std::{fs, path::Path, process::Command};

fn send(cmd: &Value) -> Value {
    let raw = pitch_request(cmd.to_string()).unwrap_or_else(|e| panic!("{cmd}: {e}"));
    serde_json::from_str(&raw).unwrap()
}

fn start(dir: &Path, resume: Option<&Value>) -> Value {
    let mut cmd = json!({"seed":42,"engineVersion":2,"scenario":"career","role":"forward",
        "shortClock":true,"mobileRules":true,"guarded":true,"snapshotPath":dir.join("kickoff")});
    if let Some(id) = resume {
        cmd["resumeMatchId"] = id.clone();
    }
    send(&cmd)
}

#[derive(Default)]
struct Journal {
    steps: Vec<(Value, Value)>,
    turn: u64,
}

fn record(log: &mut Journal, mut cmd: Value) -> Value {
    cmd["turn"] = json!(log.turn);
    let result = send(&cmd);
    if cmd["sync"] == true {
        assert_eq!(result["turn"], log.turn);
    }
    if ["pick", "continue", "undo", "substitute"]
        .iter()
        .any(|k| cmd.get(k).is_some())
    {
        log.turn += 1;
    }
    log.steps.push((cmd, result.clone()));
    result
}

fn replay(dir: &Path, stop_early: bool) {
    let (original, mut log): (Value, Vec<(Value, Value)>) =
        serde_json::from_slice(&fs::read(dir.join("journal")).unwrap()).unwrap();
    let mut prefix = Vec::new();
    if !stop_early {
        // Resume from the actual interrupted process's saved input prefix.
        // Only the suffix of the reference run supplies new player actions.
        let commands: Vec<Value> =
            serde_json::from_slice(&fs::read(dir.join("prefix")).unwrap()).unwrap();
        assert!(!commands.is_empty() && commands.len() < log.len());
        for (step, cmd) in log.iter_mut().zip(commands) {
            step.0 = cmd;
        }
    }
    let match_id = &log.last().unwrap().1["id"];
    let start = start(dir, Some(match_id));
    let id = &start[0];
    assert_eq!(send(&json!({"id":id,"sync":true}))["matchId"], *match_id);
    assert_eq!(start[2], original[2], "kick-off lineup");
    assert_eq!(
        &start.as_array().unwrap()[1..],
        &original.as_array().unwrap()[1..]
    );
    let stale = json!({"id":original[0],"sync":true});
    assert_eq!(
        pitch_request(stale.to_string()).unwrap_err(),
        "Stale session"
    );
    let mut tick = start[1]["endTick"].clone();
    if !stop_early {
        let interrupted = fs::read_to_string(dir.join("interrupted")).unwrap();
        assert_ne!(id.to_string(), interrupted);
    }
    for (i, (mut cmd, expected)) in log.into_iter().enumerate() {
        assert_eq!(cmd["tick"], tick, "command {i}");
        assert_eq!(pitch_request(cmd.to_string()).unwrap_err(), "Stale session");
        cmd["id"] = id.clone();
        let got = send(&cmd);
        if cmd["undo"] == true {
            tick = got.clone();
        } else if cmd["saveReport"] == true {
            assert_eq!(got["id"], expected["id"]);
            assert_eq!(
                send(&json!({"historyDir":dir,"listReports":true})),
                json!([expected["id"]])
            );
            let verified = send(&json!({"historyDir":dir,"loadReport":got["id"]}));
            assert!(verified == got);
            // A different checkpoint or digest must never overwrite an existing file.
            let other = dir.join("conflict");
            fs::create_dir_all(&other).unwrap();
            let path = other.join(format!("{}.json", got["id"].as_str().unwrap()));
            let mut retry = cmd.clone();
            retry["historyDir"] = json!(other);
            for key in ["digest", "initial"] {
                let mut conflict = got.clone();
                conflict[key] = Value::Null;
                fs::write(&path, conflict.to_string()).unwrap();
                assert!(pitch_request(retry.to_string()).is_err());
                assert!(!path.with_extension("pitch").exists());
                assert_eq!(fs::read_to_string(&path).unwrap(), conflict.to_string());
            }
        } else if got.get("endTick").is_some() {
            tick = got["endTick"].clone();
        }
        assert!(got == expected, "reply differs at {i}: {cmd}");
        if stop_early {
            prefix.push(cmd.clone());
        }
        if stop_early && cmd["substitute"].is_number() {
            fs::write(dir.join("prefix"), serde_json::to_vec(&prefix).unwrap()).unwrap();
            fs::write(dir.join("interrupted"), id.to_string()).unwrap();
            return;
        }
    }
}

fn live(dir: &Path) {
    new_game("Kickoff".into(), 0, 0, 77, 0, None);
    assert!(save_game(dir.join("slot").to_str().unwrap().into()));
    fs::copy(dir.join("slot"), dir.join("kickoff")).unwrap();
    let initial = start(dir, None);
    let id = &initial[0];
    let sync = send(&json!({"id":id,"sync":true}));
    assert!(sync["matchId"].is_string(), "missing stable match id");
    let mut batch = initial[1].clone();
    let mut log = Journal::default();
    let mut picks = 0;
    let mut subbed = false;
    while batch["finished"] != true {
        assert!(log.steps.len() < 2000);
        let tick = &batch["endTick"];
        let mut cmd = json!({"id":id,"tick":tick});
        if !subbed && !batch["restart"].is_null() {
            let bench = record(&mut log, json!({"id":id,"tick":tick,"bench":0}));
            let sub = json!({"id":id,"tick":tick,"substitute":2,"reserve":bench[1]["id"]});
            let mut before = record(&mut log, json!({"id":id,"tick":tick,"sync":true}));
            let result = record(&mut log, sub.clone());
            assert_eq!(
                record(&mut log, json!({"id":id,"tick":tick,"undo":true})),
                *tick
            );
            before["turn"] = json!(log.turn);
            assert_eq!(
                record(&mut log, json!({"id":id,"tick":tick,"sync":true})),
                before
            );
            assert_eq!(record(&mut log, sub), result);
            let after = record(&mut log, json!({"id":id,"tick":tick,"sync":true}));
            assert_eq!(after["identities"][2], bench[1]["id"]);
            subbed = true;
        }
        if let Some(options) = batch["decision"]["options"].as_array() {
            cmd["pick"] = options
                .iter()
                .find(|v| **v == "auto")
                .unwrap_or(&options[0])
                .clone();
            picks += 1;
            if picks == 1 {
                let result = record(&mut log, cmd.clone());
                assert_eq!(
                    record(
                        &mut log,
                        json!({"id":id,"tick":result["endTick"],"undo":true})
                    ),
                    *tick
                );
                assert!(record(&mut log, cmd) == result);
                batch = result;
                continue;
            }
        } else {
            cmd["continue"] = true.into();
        }
        batch = record(&mut log, cmd);
    }
    assert!(subbed && picks > 1);
    let tick = &batch["endTick"];
    let report = record(
        &mut log,
        json!({"id":id,"tick":tick,"historyDir":dir,"saveReport":true}),
    );
    assert_eq!(report["revision"], 2);
    assert_eq!(report["id"], sync["matchId"]);
    eprintln!(
        "{} commands, {picks} decisions, tick {tick}, digest {}",
        log.steps.len(),
        report["digest"]
    );
    fs::write(
        dir.join("journal"),
        serde_json::to_vec(&(initial, log.steps)).unwrap(),
    )
    .unwrap();
    assert!(save_game(dir.join("after").to_str().unwrap().into()));
    assert!(fs::read(dir.join("kickoff")).unwrap() == fs::read(dir.join("after")).unwrap());
}

#[test]
fn replay_from_kickoff() {
    if let Some(dir) = std::env::var_os("GOAT_TEST_PITCH_REPLAY_DIR") {
        let dir = Path::new(&dir);
        match std::env::var("GOAT_TEST_PHASE").unwrap().as_str() {
            "live" => live(dir),
            "interrupt" => replay(dir, true),
            "resume" => {
                new_game("Other".into(), 0, 0, 99, 0, None);
                let slot = dir.join("slot").to_str().unwrap().to_owned();
                assert!(save_game(slot.clone()));
                let other = fs::read(&slot).unwrap();
                replay(dir, false);
                assert!(save_game(slot.clone()));
                assert!(other == fs::read(slot).unwrap());
            }
            _ => unreachable!(),
        }
        return;
    }
    let dir = std::env::temp_dir().join(format!("goat-journal-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for phase in ["live", "interrupt", "resume"] {
        let status = Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "replay_from_kickoff", "--nocapture"])
            .env("GOAT_TEST_PITCH_REPLAY_DIR", &dir)
            .env("GOAT_TEST_PHASE", phase)
            .status()
            .unwrap();
        assert!(status.success(), "{phase}");
    }
    fs::remove_dir_all(dir).unwrap();
}
