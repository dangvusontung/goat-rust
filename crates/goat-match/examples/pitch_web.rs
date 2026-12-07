//! One match per WebAssembly instance. JS writes request bytes into a Rust-owned
//! buffer and copies the response before the next call. No raw pointer dereferences.
use goat_match::pitch2d::Match;
use serde_json::{json, Value};
use std::cell::RefCell;
thread_local! {
 static GAME:RefCell<Option<Match>>=const{RefCell::new(None)};
 static BUFFER:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}
#[no_mangle]
pub extern "C" fn buffer(len: usize) -> *mut u8 {
    BUFFER.with_borrow_mut(|b| {
        if len > 0 {
            b.resize(len, 0)
        }
        b.as_mut_ptr()
    })
}
fn execute(g: &mut Option<Match>, v: Value) -> Result<Vec<u8>, &'static str> {
    if let Some(seed) = v["seed"].as_u64() {
        *g = Some(Match::new(
            seed as u32,
            v["interactive"] == true,
            v["drill"].as_bool(),
        ))
    }
    let game = g.as_mut().ok_or("No match")?;
    if let Some(p) = v.get("point") {
        return Ok(serde_json::to_vec(
            &game.point_options(p["x"].as_f64().ok_or("x")?, p["y"].as_f64().ok_or("y")?),
        )
        .unwrap());
    }
    Ok(serde_json::to_vec(&game.advance(v.get("pick"))?).unwrap())
}
#[no_mangle]
pub extern "C" fn request() -> usize {
    BUFFER.with_borrow_mut(|b| {
        let response = serde_json::from_slice(b)
            .map_err(|_| "Invalid JSON")
            .and_then(|v| GAME.with_borrow_mut(|g| execute(g, v)));
        *b = response.unwrap_or_else(|e| json!({"error":e}).to_string().into_bytes());
        b.len()
    })
}
