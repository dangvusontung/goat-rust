use goat_bridge::api::{new_game, pitch_request};
use serde_json::Value;

#[test]
fn pitch_starts_with_generated_then_career_players() {
    let start = || -> Value {
        serde_json::from_str(&pitch_request(r#"{"seed":42}"#.into()).unwrap()).unwrap()
    };
    let demo = start();
    assert_eq!(demo[2].as_array().unwrap().len(), 22);
    assert_ne!(demo[3][0], demo[3][1]);
    new_game("Career striker".into(), 0, 0, 77, 0, None);
    let career = start();
    assert_eq!(career[2][9], "Career striker");
    assert_eq!(career[3][9].as_array().unwrap().len(), 4);
    assert!(!career[1]["frames"].as_array().unwrap().is_empty());
    let scenario = |mode| -> Value {
        let cmd = serde_json::json!({"seed":42,"scenario":mode});
        serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap()
    };
    let uneven = scenario("strongWeak");
    let even = scenario("strongStrong");
    for i in 0..11 {
        assert_eq!(uneven[3][i], even[3][i]);
        assert_eq!(even[3][i], even[3][i + 11]);
        for attr in 0..4 {
            assert_eq!(
                uneven[3][i][attr].as_i64().unwrap() - uneven[3][i + 11][attr].as_i64().unwrap(),
                50
            );
        }
    }
    assert_eq!(even[1], scenario("strongStrong")[1]);
    assert_eq!(start()[2][9], "Career striker");
    for (role, slot) in [("midfielder", 6), ("defender", 2)] {
        for scenario in ["career", "strongWeak", "strongStrong"] {
            let cmd = serde_json::json!({"seed":42,"role":role,"scenario":scenario});
            let result: Value =
                serde_json::from_str(&pitch_request(cmd.to_string()).unwrap()).unwrap();
            assert_eq!(result[4], slot);
            if scenario == "career" {
                assert_eq!(result[2][slot], "Career striker");
            }
        }
    }
}
