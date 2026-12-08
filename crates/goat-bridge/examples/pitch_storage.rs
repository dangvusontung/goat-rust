//! Explicit history benchmark. Writes only inside the caller-supplied benchmark directory.
use goat_bridge::api::pitch_request;
use serde_json::{json, Value};

fn send(cmd: Value) -> Value {
    serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
}
fn main() {
    let dir = std::env::args().nth(1).expect("empty benchmark directory");
    assert_eq!(
        send(json!({"historyDir":dir,"listReports":true})),
        json!([])
    );
    println!("seed,bytes");
    for seed in 9000..9038 {
        let start = send(json!({"seed":seed,"engineVersion":2,"scenario":"strongStrong"}));
        let id = &start[0];
        let mut batch = start[1].clone();
        while batch["finished"] != true {
            let tick = &batch["endTick"];
            batch = if let Some(opts) = batch["decision"]["options"].as_array() {
                let pick = opts.iter().find(|v| **v == "auto").unwrap_or(&opts[0]);
                send(json!({"id":id,"tick":tick,"pick":pick}))
            } else {
                send(json!({"id":id,"tick":tick,"continue":true}))
            };
        }
        let report =
            send(json!({"id":id,"tick":batch["endTick"],"historyDir":dir,"saveReport":true}));
        let file =
            std::path::Path::new(&dir).join(format!("{}.pitch", report["id"].as_str().unwrap()));
        println!("{seed},{}", std::fs::metadata(file).unwrap().len());
    }
}
