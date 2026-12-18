//! The legacy inputs and both digests come from an Android/Linux GP02 pair.
use goat_bridge::api::pitch_request;
use goat_match::pitch2d::with_legacy_hypot;
use serde_json::{json, Value};
use std::{fs, path::Path};

const ID: &str = "1797580998330299392-1797580998330299";

fn send(cmd: Value) -> Value {
    serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
}

fn finish(dir: &Path, portable: bool) -> Value {
    let mut config = json!({"seed":42,"role":"forward","scenario":"career","engineVersion":2,
        "mobileRules":true,"shortClock":true,"guarded":true,"resumeMatchId":ID,"defaultRoster":true});
    if portable {
        config["portableMath"] = json!(true);
    }
    let start = send(config);
    let id = &start[0];
    let mut batch = start[1].clone();
    let mut choices = [
        "lead8", "auto", "run", "lead8", "lead8", "auto", "shoot", "auto", "lead5", "lead8",
        "lead8",
    ]
    .into_iter();
    for turn in 0..100 {
        let mut cmd = json!({"id":id,"tick":batch["endTick"],"turn":turn});
        if batch["finished"] == true {
            assert_eq!(batch["endTick"], 916);
            assert!(choices.next().is_none());
            cmd["historyDir"] = json!(dir);
            cmd["saveReport"] = json!(true);
            return cmd;
        }
        if batch["decision"].is_object() {
            cmd["pick"] = json!(choices.next().unwrap());
        } else {
            cmd["continue"] = json!(true);
        }
        batch = send(cmd);
    }
    panic!("missing full time");
}

#[test]
fn authentic_legacy_reports_require_a_complete_matching_replay() {
    let dir = std::env::temp_dir().join(format!("pitch-pair-{}", std::process::id()));
    let android = dir.join("android");
    let linux = dir.join("linux");
    let a = with_legacy_hypot(true, || send(finish(&android, false)));
    let b = with_legacy_hypot(false, || send(finish(&linux, false)));
    assert_eq!(a["digest"], "5fac5b1d89f82d9d");
    assert_eq!(b["digest"], "d838737034155156");
    assert_ne!(a["actions"], b["actions"]);
    for (path, original, foreign) in [(&android, &a, false), (&linux, &b, true)] {
        let file = path.join(format!("{ID}.pitch"));
        let before = fs::read(&file).unwrap();
        let load = json!({"loadReport":ID,"historyDir":path});
        let replay = json!({"replayReport":ID,"historyDir":path});
        let save = with_legacy_hypot(foreign, || finish(path, false));
        assert!(send(load.clone()) == *original);
        assert!(send(replay.clone())["actions"] == original["actions"]);
        assert!(send(save.clone()) == *original);
        assert!(fs::read(&file).unwrap() == before);
        fs::remove_file(file).unwrap();
        let legacy = path.join(format!("{ID}.json"));
        for key in [
            "digest",
            "actions",
            "teams",
            "commands",
            "details",
            "initial",
            "id",
            "version",
            "extraCommand",
        ] {
            let mut forged = original.clone();
            match key {
                "digest" => {
                    forged[key] = if foreign {
                        a[key].clone()
                    } else {
                        b[key].clone()
                    }
                }
                "actions" => {
                    forged[key] = if foreign {
                        a[key].clone()
                    } else {
                        b[key].clone()
                    }
                }
                "teams" => forged[key][0]["goals"] = json!(99),
                "commands" => forged[key][0]["tick"] = json!(0),
                "initial" => forged[key]["seed"] = json!(0),
                "version" => forged[key] = json!(1),
                "extraCommand" => forged["commands"][0]["substituteFake"] = json!(3),
                _ => forged[key] = Value::Null,
            }
            let bytes = serde_json::to_vec(&forged).unwrap();
            fs::write(&legacy, &bytes).unwrap();
            for cmd in [&load, &replay, &save] {
                assert!(
                    pitch_request(cmd.to_string()).is_err(),
                    "accepted forged {key}: {cmd}"
                );
            }
            assert!(fs::read(&legacy).unwrap() == bytes);
        }
    }
    check_restart_retry(&dir);
    let portable = dir.join("portable");
    let p = send(finish(&portable, true));
    assert_eq!(p["initial"]["portable_math"], true);
    assert!(send(json!({"historyDir":portable,"loadReport":ID})) == p);
    fs::remove_dir_all(dir).unwrap();
}

// Seed 12 has an architecture-dependent restart spot and a substitution.
fn check_restart_retry(dir: &Path) {
    let finish = |path: &Path| {
        let start = send(
            json!({"seed":12,"role":"forward","scenario":"career","engineVersion":2,
            "mobileRules":true,"shortClock":true,"guarded":true,"resumeMatchId":ID,"defaultRoster":true}),
        );
        for turn in 0..100 {
            let cursor = send(json!({"id":start[0],"sync":true}));
            let tick = &cursor["endTick"];
            let mut cmd = json!({"id":start[0],"tick":tick,"turn":turn});
            if cursor["finished"] == true {
                cmd["historyDir"] = json!(path);
                cmd["saveReport"] = json!(true);
                return cmd;
            }
            if *tick == 117 && cursor["identities"][2] == 2 {
                cmd["substitute"] = json!(2);
                cmd["reserve"] = json!(23);
            } else if cursor["decision"].is_object() {
                cmd["pick"] = if *tick == 314 {
                    json!("run")
                } else {
                    json!("auto")
                };
            } else {
                cmd["continue"] = json!(true);
            }
            send(cmd);
        }
        panic!("restart test did not finish")
    };
    let path = dir.join("restart");
    let a = with_legacy_hypot(true, || send(finish(&path)));
    let b = with_legacy_hypot(false, || send(finish(&dir.join("other"))));
    assert_eq!(a["digest"], "40fd2b5880b53d78");
    assert_eq!(b["digest"], "8730d0a4533e10c0");
    assert_ne!(a["details"], b["details"]);
    let retry = with_legacy_hypot(false, || finish(&path));
    assert!(send(retry.clone()) == a);
    fs::remove_file(path.join(format!("{ID}.pitch"))).unwrap();
    let mut forged = a;
    forged["details"] = b["details"].clone();
    let file = path.join(format!("{ID}.json"));
    for _ in 0..2 {
        fs::write(&file, forged.to_string()).unwrap();
        assert!(pitch_request(retry.to_string()).is_err());
        assert!(pitch_request(json!({"historyDir":path,"loadReport":ID}).to_string()).is_err());
        forged.as_object_mut().unwrap().remove("details");
    }
}
