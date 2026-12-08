use goat_bridge::api::pitch_request;
use serde_json::{json, Value};
#[test]
fn fixed_seed_legacy_modes_preserve_seed_tuple_and_first_batch() {
    for (mode, cmd) in [
        ("normal", json!({})),
        ("training", json!({"training":true})),
        ("demo", json!({"shortDemo":"hold"})),
        ("wideDefend", json!({"training":true,"wideMode":"defend"})),
        (
            "wideAttack",
            json!({"training":true,"wideMode":"attackPress"}),
        ),
        (
            "wideCover",
            json!({"training":true,"wideMode":"attackCover"}),
        ),
    ] {
        let mut cfg = cmd;
        cfg["seed"] = 42.into();
        cfg["scenario"] = "strongStrong".into();
        let start = |v: &Value| {
            serde_json::from_str::<Value>(&pitch_request(v.to_string()).unwrap()).unwrap()
        };
        let legacy = start(&cfg);
        cfg["engineVersion"] = 1.into();
        let explicit = start(&cfg);
        assert_eq!(legacy.as_array().unwrap().len(), 5);
        assert_eq!(legacy[1], explicit[1], "{mode}");
        let frames = legacy[1]["frames"].as_array().unwrap();
        assert_eq!(
            frames.len(),
            match mode {
                "normal" => 29,
                "demo" => 36,
                _ => 1,
            },
            "{mode}"
        );
        assert_eq!(legacy[1].get("endTick"), None);
        assert_eq!(frames[0]["xy"].as_array().unwrap().len(), 46);
        assert_eq!(frames[0]["head"].as_array().unwrap().len(), 22);
    }
}
