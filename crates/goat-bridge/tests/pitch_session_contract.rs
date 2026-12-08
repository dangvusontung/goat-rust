use goat_bridge::api::pitch_request;
use serde_json::{json, Value};

fn request(cmd: Value) -> Result<Value, String> {
    serde_json::from_str(&pitch_request(cmd.to_string())?).map_err(|e| e.to_string())
}

#[test]
fn inspection_rejection_and_undo_preserve_next_batch() {
    let start = || request(json!({"seed":42,"training":true,"scenario":"strongStrong"})).unwrap();
    let initial = start();
    assert_eq!(initial.as_array().unwrap().len(), 5);
    let tick = initial[1]["frames"].as_array().unwrap().len() - 1;
    let id = &initial[0];
    let opts = request(json!({"id":id,"tick":tick,"x":52,"y":34})).unwrap();
    assert!(!opts.as_array().unwrap().is_empty());
    let pick = &opts[0];
    assert!(request(json!({"id":id,"tick":tick+1,"pick":pick})).is_err());
    assert!(request(json!({"id":id,"tick":tick,"pick":"unknown"})).is_err());
    let play = |id: &Value| request(json!({"id":id,"tick":tick,"pick":pick})).unwrap();
    let batch = play(id);
    let end = tick + batch["frames"].as_array().unwrap().len();
    assert_eq!(
        request(json!({"id":id,"tick":end,"undo":true})).unwrap(),
        tick
    );
    assert_eq!(play(id), batch);
    let clean = start();
    assert_eq!(clean[1], initial[1]);
    assert_eq!(play(&clean[0]), batch);
}
