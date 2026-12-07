use goat_bridge::api::pitch_request;
use serde_json::{json, Value};

fn send(command: &Value) -> Result<Value, String> {
    pitch_request(command.to_string()).map(|reply| serde_json::from_str(&reply).unwrap())
}

#[test]
fn delayed_pick_cannot_reapply_after_undo() {
    let start = send(&json!({"seed":42})).unwrap();
    let mut pick = json!({"id":start["id"],"tick":start["tick"],"revision":start["revision"],
                          "pick":start["batch"]["decision"]["options"][0]});
    let played = send(&pick).unwrap();
    let undo =
        json!({"id":played["id"],"tick":played["tick"],"revision":played["revision"],"undo":true});
    let restored = send(&undo).unwrap();
    assert_eq!(restored["tick"], start["tick"]);
    assert_eq!(restored["revision"], 2);
    assert_eq!(send(&pick).unwrap_err(), "Stale session");
    pick["revision"] = restored["revision"].clone();
    let replay = send(&pick).unwrap();
    assert_eq!(replay["batch"], played["batch"]);
    assert_eq!(send(&undo).unwrap_err(), "Stale session");
}
