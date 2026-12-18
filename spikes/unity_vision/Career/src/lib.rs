include!(concat!(env!("OUT_DIR"), "/modules.rs"));
use serde_json::{json, Value};
use std::ffi::{c_char, CStr, CString};
// Keep the core's attribute ordering on the Rust side of the Unity boundary.
fn duel_profile(attrs: &[api::AttrDto]) -> Option<Value> {
    use goat_core::attrs::AttrId;
    let rating = |id: AttrId| attrs.get(id as usize).map(|attr| attr.current);
    Some(json!({
        "acceleration": rating(AttrId::Acceleration)?,
        "sprintSpeed": rating(AttrId::SprintSpeed)?,
        "agility": rating(AttrId::Agility)?,
        "balance": rating(AttrId::Balance)?,
        "closeControl": rating(AttrId::CloseControl)?,
        "ballControl": rating(AttrId::BallControl)?,
        "finishing": rating(AttrId::Finishing)?,
        "curve": rating(AttrId::Curve)?,
        "longShots": rating(AttrId::LongShots)?,
        "shotPower": rating(AttrId::ShotPower)?,
    }))
}

fn execute(op: &str, a: &Value) -> Result<Value, String> {
    use api::*;
    macro_rules! arg {
        ($i:expr) => {
            serde_json::from_value(a[$i].clone()).map_err(|e| e.to_string())?
        };
    }
    Ok(match op {
        "init" => json!(load_beat_library(arg!(0))),
        "clubs" => json!(list_clubs(arg!(0))),
        "nations" => json!(list_nationalities()),
        "roles" => json!(list_roles_for_creation()),
        "new" => json!(new_game_with_nationality(
            arg!(0),
            arg!(1),
            arg!(2),
            arg!(3),
            0,
            arg!(4),
            arg!(5)
        )),
        "load" => json!(load_game(arg!(0))),
        "save" => json!(save_game(arg!(0))),
        "state" => json!(get_state()),
        "train" => json!(set_routine(arg!(0), arg!(1))),
        "week" => json!(advance_week()),
        "weeks" => json!(advance_weeks(arg!(0))),
        "auto" => json!(play_round_once(arg!(0))),
        "match" => json!(start_match_once(arg!(0))),
        "pick" => json!(choose_once(arg!(0), arg!(1))),
        "transfer" => json!(accept_transfer(arg!(0), arg!(1), arg!(2))),
        "request" => json!(agitate_for_transfer()),
        "end" => json!(apply_season_end()),
        "next" => json!(start_next_season()),
        "retire" => json!(retire()),
        "trial" => json!(trial_match(
            arg!(0),
            arg!(1),
            arg!(2),
            arg!(3),
            arg!(4),
            arg!(5)
        )),
        "contract" => json!(trial_contract(arg!(0))),
        "pitch" => {
            serde_json::from_str(&pitch_request(a[0].to_string())?).map_err(|e| e.to_string())?
        }
        "summary" => {
            let attrs = get_attributes();
            json!({"attrs":attrs,"duel":duel_profile(&attrs),"roles":get_roles(),"families":get_families(),
                "table":get_table(),"national":get_national_team(),"legacy":get_legacy(),"peers":get_peers(),
                "offers":get_transfer_offers(),"awards":get_season_awards(),"fixtures":get_full_season_fixtures()})
        }
        _ => return Err("Unknown command".into()),
    })
}
/// # Safety
/// Input must remain a valid terminated UTF-8 string for the duration of this call.
#[no_mangle]
pub unsafe extern "C" fn goat_command(input: *const c_char) -> *mut c_char {
    let result = std::panic::catch_unwind(|| {
        let v: Value =
            serde_json::from_slice(CStr::from_ptr(input).to_bytes()).map_err(|e| e.to_string())?;
        execute(v["op"].as_str().unwrap_or(""), &v["args"])
    })
    .unwrap_or_else(|_| Err("Career operation failed".into()));
    CString::new(
        result
            .unwrap_or_else(|e| json!({"bridgeError":e}))
            .to_string(),
    )
    .unwrap()
    .into_raw()
}
/// # Safety
/// Pass an unfreed result from goat_command exactly once.
#[no_mangle]
pub unsafe extern "C" fn goat_free(p: *mut c_char) {
    drop(CString::from_raw(p));
}

// Use one archive on Apple platforms so the Rust runtime is linked once.
#[cfg(target_os = "ios")]
#[path = "../../../vision_drill/drill.rs"]
mod drill;
