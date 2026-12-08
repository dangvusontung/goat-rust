use goat_bridge::api::pitch_request;
use serde_json::{json, Value};
fn send(cmd: Value) -> Value {
    serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
}
#[test]
fn central_training_restores_both_branches_from_the_same_decision() {
    let start = send(
        json!({"seed":42,"engineVersion":2,"training":true,"wideMode":"central","scenario":"strongStrong"}),
    );
    let id = &start[0];
    let batch = &start[1];
    assert_eq!(batch["decision"]["options"], json!(["hold", "runBeyond"]));
    let end = &batch["endTick"];
    let hold = send(json!({"id":id,"tick":end,"pick":"hold"}));
    assert_eq!(hold["terminal"], "trainingEnd");
    send(json!({"id":id,"tick":hold["endTick"],"undo":true}));
    let run = send(json!({"id":id,"tick":end,"pick":"runBeyond"}));
    assert_eq!(run["terminal"], "trainingEnd");
    assert_ne!(run["frames"], hold["frames"]);
}
