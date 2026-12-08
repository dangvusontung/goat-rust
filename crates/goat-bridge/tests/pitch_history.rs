use goat_bridge::api::pitch_request;
use goat_match::pitch2d::report::{Record, Totals};
use serde_json::{json, Value};

fn request(cmd: Value) -> Value {
    serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
}

#[test]
fn completed_match_survives_session_replacement_and_retry() {
    let dir = std::env::temp_dir().join(format!("goat-pitch-history-{}", std::process::id()));
    let initial = request(json!({"seed":42,"engineVersion":2,"scenario":"strongStrong"}));
    let id = initial[0].clone();
    let mut batch = initial[1].clone();
    let mut tick = batch["endTick"].as_u64().unwrap();
    let mut first_pick = true;
    let mut last_pick = Value::Null;
    loop {
        assert!(batch["frames"].as_array().unwrap().len() <= 50);
        if batch["finished"] == true {
            break;
        }
        let mut cmd = json!({"id":id,"tick":tick});
        if batch["decision"].is_object() {
            let options = batch["decision"]["options"].as_array().unwrap();
            cmd["pick"] = options
                .iter()
                .find(|v| **v == "auto")
                .unwrap_or(&options[0])
                .clone();
            last_pick = cmd["pick"].clone();
        } else {
            cmd["continue"] = true.into();
        }
        batch = request(cmd.clone());
        if first_pick && cmd.get("pick").is_some() {
            assert_eq!(
                request(json!({"id":id,"tick":batch["endTick"],"undo":true})),
                tick
            );
            assert_eq!(request(cmd), batch);
            first_pick = false;
        }
        tick = batch["endTick"].as_u64().unwrap();
    }
    let save = json!({"id":id,"tick":tick,"saveReport":true,"historyDir":dir});
    let report = request(save.clone());
    assert_eq!(request(save), report);
    let actions: Vec<Record> = serde_json::from_value(report["actions"].clone()).unwrap();
    let mut rebuilt = [Totals::default(), Totals::default()];
    for r in actions {
        rebuilt[r.team].count(r.incident);
    }
    assert_eq!(serde_json::to_value(&rebuilt).unwrap(), report["teams"]);
    assert_eq!(
        json!([rebuilt[0].goals, rebuilt[1].goals]),
        batch["frames"].as_array().unwrap().last().unwrap()["score"]
    );
    assert!(!report["details"]["restarts"].as_array().unwrap().is_empty());
    let previous_tick = request(json!({"id":id,"tick":tick,"undo":true}));
    assert_eq!(
        request(json!({"historyDir":dir,"listReports":true})),
        json!([])
    );
    let restored = request(json!({"id":id,"sync":true}));
    assert_eq!(previous_tick, restored["endTick"]);
    let alternatives = restored["decision"]["options"].as_array().unwrap();
    let alternate = alternatives
        .iter()
        .find(|p| **p != last_pick)
        .expect("seed 42 should offer an alternative");
    batch = request(json!({"id":id,"tick":previous_tick,"pick":alternate}));
    while batch["finished"] != true {
        let options = batch["decision"]["options"].as_array();
        let cmd = match options {
            Some(choices) => {
                json!({"id":id,"tick":batch["endTick"],"pick":choices.last().unwrap()})
            }
            None => json!({"id":id,"tick":batch["endTick"],"continue":true}),
        };
        batch = request(cmd);
    }
    let alternative =
        request(json!({"id":id,"tick":batch["endTick"],"saveReport":true,"historyDir":dir}));
    assert_eq!(alternative["id"], report["id"]);
    assert_ne!(alternative["revision"], report["revision"]);
    assert_ne!(alternative["commands"], report["commands"]);
    let report = alternative;
    let training = request(json!({"seed":43,"training":true,"engineVersion":2}));
    assert!(pitch_request(
        json!({"id":training[0],"tick":training[1]["endTick"],"saveReport":true,"historyDir":dir})
            .to_string()
    )
    .is_err());
    assert_eq!(
        request(json!({"historyDir":dir,"listReports":true})),
        json!([report["id"]])
    );
    assert_eq!(
        request(json!({"historyDir":dir,"loadReport":report["id"]})),
        report
    );
    let replay = request(json!({"historyDir":dir,"replayReport":report["id"]}));
    assert_eq!(replay["actions"], report["actions"]);
    assert_eq!(replay["teams"], report["teams"]);
    std::fs::remove_dir_all(dir).unwrap();
}
