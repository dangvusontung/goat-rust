use goat_bridge::api::pitch_request;
use serde_json::{json, Value};
use std::fs;

fn send(request: &Value) -> Value {
    let reply = pitch_request(request.to_string()).unwrap_or_else(|e| panic!("{request}: {e}"));
    serde_json::from_str(&reply).unwrap()
}

fn reject(request: &Value) {
    assert!(pitch_request(request.to_string()).is_err(), "{request}");
}

fn sync(id: &Value) -> Value {
    send(&json!({"id":id,"sync":true}))
}

fn start(config: &Value) -> (Value, Value) {
    let result = send(config);
    let batch = &result[1];
    assert_eq!(batch["endTick"], 0);
    assert_eq!(batch["frames"].as_array().unwrap().len(), 1);
    assert!(batch["frames"][0]["tapState"].is_object());
    assert_eq!(result[4], 9);
    (result[0].clone(), batch.clone())
}

#[test]
fn live_taps_guard_recover_and_verify_sparse_reports() {
    const RECOVERY: &str = "GOAT_LIVE_TAP_RECOVERY_TEST";
    if let Some(path) = std::env::var_os(RECOVERY) {
        // A fresh process has no session, pending decisions or history in RAM.
        let saved: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        let (id, _) = start(&saved["config"]);
        let mut batch = send(&json!({"id":id,"turn":0,"tick":0,"restoreLive":{
            "tick":saved["checkpoint"]["endTick"],"commands":saved["commands"]
        }}));
        assert_eq!(sync(&id), saved["checkpoint"]);
        while batch["finished"] == false {
            batch = send(
                &json!({"id":id,"tick":batch["endTick"],"turn":batch["turn"],
                "continue":true}),
            );
        }
        assert_eq!(sync(&id), saved["end"]);
        return;
    }
    let mut config = json!({
        "seed":2,"liveTap":true,"guarded":true,"portableMath":true,
        "engineVersion":2,"shortClock":true,"mobileRules":true,"kickoffBackPass":true,
        "role":"forward","training":false,"defaultRoster":true,"scenario":"career"
    });
    for (key, value) in [
        ("guarded", json!(false)),
        ("momentFixture", json!(true)),
        ("defaultRoster", json!(false)),
        ("training", json!(true)),
        ("snapshotPath", json!("save")),
        ("liveTap", json!(1)),
    ] {
        let mut invalid = config.clone();
        invalid[key] = value;
        reject(&invalid);
    }
    let mut legacy = config.clone();
    legacy["liveTap"] = json!(false);
    let old = send(&legacy);
    assert!(old[1]["frames"][0].get("tapState").is_none());
    reject(
        &json!({"id":old[0],"turn":0,"tick":old[1]["endTick"],"continue":true,
        "tap":{"type":"runTo","x":30,"y":15}}),
    );

    let (id, mut batch) = start(&config);
    let initial = sync(&id);
    config["resumeMatchId"] = initial["matchId"].clone();
    let first = json!({"id":id,"tick":0,"turn":0,"continue":true});
    for (key, value) in [
        ("tap", json!({"type":"press","target":14})),
        ("tap", json!({"type":"runTo","x":22})),
        ("pick", json!("auto")),
        ("beginMoment", json!(true)),
        ("substitute", json!(3)),
        ("undo", json!(true)),
        ("turn", json!(1)),
        ("tick", json!(1)),
    ] {
        let mut cmd = first.clone();
        cmd[key] = value;
        reject(&cmd);
        assert_eq!(sync(&id), initial);
    }

    let mut log = vec![];
    let mut pressed = false;
    let mut runs = 0;
    let mut turn = 0;
    let mut checkpoint = None;
    let mut skipped = None;
    while batch["finished"] == false {
        let tick = batch["endTick"].as_u64().unwrap();
        let frame = batch["frames"].as_array().unwrap().last().unwrap();
        let owner = frame["tapState"]["ownerId"].as_u64();
        let mut cmd = json!({"id":id,"tick":tick,"turn":turn,"continue":true});
        if turn == 0 {
            // Syntactically valid but never the opposing ball carrier.
            cmd["tap"] = json!({"type":"press","id":9});
        } else if runs < 2 && owner != Some(9) {
            cmd["tap"] = json!({"type":"runTo","x":76.5,"y":19.25 + runs as f64});
        } else if !pressed && owner.is_some_and(|n| n >= 11) {
            cmd["tap"] = json!({"type":"press","id":owner});
        }
        batch = send(&cmd);
        turn += 1;
        assert_eq!(batch["turn"], turn);
        let next = batch["endTick"].as_u64().unwrap();
        assert!(next > tick);
        assert_eq!(
            next - tick,
            batch["frames"].as_array().unwrap().len() as u64
        );
        if next > tick + 1 && skipped.is_none() {
            skipped = Some(tick + 1);
        }
        if turn == 1 {
            assert_eq!(batch["tapAccepted"], false);
            reject(&cmd);
        }
        if batch["tapAccepted"] == true {
            let accepted = json!({"tick":tick,"seq":log.len()+1,"effectiveTick":tick+1,
                "source":"manual","tap":cmd["tap"]});
            assert_eq!(batch["acceptedTap"], accepted);
            log.push(accepted);
            if cmd["tap"]["type"] == "press" {
                pressed = true;
            } else {
                runs += 1;
            }
            checkpoint = Some(sync(&id));
        } else {
            assert!(batch.get("acceptedTap").is_none());
            assert_eq!(batch.get("tapAccepted").is_some(), cmd.get("tap").is_some());
        }
        assert!(turn < 2_000);
    }
    assert!(pressed && runs == 2);
    let checkpoint = checkpoint.unwrap();
    let end = sync(&id);
    let dir = std::env::temp_dir().join(format!("goat-live-{}", end["matchId"].as_str().unwrap()));
    let mut save =
        json!({"id":id,"tick":end["endTick"],"turn":turn,"historyDir":dir,"saveReport":true});
    let report = send(&save);
    assert_eq!(report["version"], 4);
    assert_eq!(report["commands"], json!(log));
    assert_eq!(
        send(&json!({"historyDir":dir,"loadReport":report["id"]})),
        report
    );
    let replay = send(&json!({"historyDir":dir,"replayReport":report["id"]}));
    assert_eq!(replay["teams"], report["teams"]);
    assert_eq!(replay["actions"], report["actions"]);

    let journal = dir.join("live.json");
    fs::write(
        &journal,
        json!({"config":config,"commands":log,
        "checkpoint":checkpoint,"end":end})
        .to_string(),
    )
    .unwrap();
    let child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "live_taps_guard_recover_and_verify_sparse_reports",
        ])
        .env(RECOVERY, journal)
        .status()
        .unwrap();
    assert!(child.success());

    let (new_id, _) = start(&config);
    assert_ne!(new_id, id);
    reject(&save);
    let mut restore = json!({"id":new_id,"turn":0,"tick":0,
        "restoreLive":{"tick":checkpoint["endTick"],"commands":log}});
    for (key, value) in [
        ("seq", json!(7)),
        ("source", json!("auto")),
        ("effectiveTick", json!(1000)),
        ("tap", json!({"type":"press","id":9})),
    ] {
        let mut invalid = restore.clone();
        invalid["restoreLive"]["commands"][0][key] = value;
        reject(&invalid);
    }
    let mut invalid = restore.clone();
    let skipped = skipped.unwrap();
    let prefix: Vec<_> = log
        .iter()
        .filter(|c| c["tick"].as_u64().unwrap() < skipped)
        .collect();
    invalid["restoreLive"] = json!({"tick":skipped,"commands":prefix});
    reject(&invalid);
    assert_eq!(sync(&new_id), initial);
    let restored = send(&restore);
    assert_eq!(restored["turn"], checkpoint["turn"]);
    assert_eq!(sync(&new_id), checkpoint);
    reject(&restore);

    let (new_id, _) = start(&config);
    restore["id"] = new_id.clone();
    restore["restoreLive"]["tick"] = end["endTick"].clone();
    assert_eq!(send(&restore)["finished"], true);
    assert_eq!(sync(&new_id), end);
    save["id"] = new_id;
    assert_eq!(send(&save), report);
    let mut corrupt = report;
    corrupt["id"] = json!("99-1");
    corrupt["commands"][0]["source"] = json!("auto");
    fs::write(dir.join("99-1.json"), corrupt.to_string()).unwrap();
    reject(&json!({"historyDir":dir,"loadReport":"99-1"}));
    fs::remove_dir_all(dir).unwrap();
}
