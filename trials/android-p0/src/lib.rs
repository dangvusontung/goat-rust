//! Single-threaded WebAssembly adapter for the two RAM trials.
use goat_core::promise::{trial, Package, Status};
use goat_match::flow::{Input, Style, Trial};
use serde_json::{json, Value};
use std::cell::RefCell;
thread_local! {
    static GAME:RefCell<Option<Trial>> = const {RefCell::new(None)};
    static OUTPUT:RefCell<String> = const {RefCell::new(String::new())};
}
fn emit(v: Value) -> usize {
    OUTPUT.with(|o| {
        let mut s = o.borrow_mut();
        *s = v.to_string();
        s.as_ptr() as usize
    })
}
#[no_mangle]
pub extern "C" fn size() -> usize {
    OUTPUT.with(|o| o.borrow().len())
}
#[no_mangle]
pub extern "C" fn start(seed: u32, flags: u32, pressure: u32, session: u32) {
    let mut i = Input::demo(seed.into());
    i.style = if flags & 1 != 0 {
        Style::Short
    } else {
        Style::Direct
    };
    i.high_line = flags & 2 == 0;
    i.on_pitch = flags & 4 == 0;
    i.pressure = pressure.min(100) as u8;
    GAME.with(|g| *g.borrow_mut() = Trial::new(i, session.into()).ok());
}
// JS guards each command with the current view revision. No asynchronous Rust calls.
#[no_mangle]
pub extern "C" fn step(choice: i32) -> usize {
    GAME.with(|g| {
        let mut state = g.borrow_mut();
        let Some(t) = state.as_mut() else {
            return emit(Value::Null);
        };
        let cursor = t.events().len();
        let token = t.token();
        if let Some(d) = t.waiting() {
            let action = if choice == -2 {
                Some(d.preferred)
            } else {
                d.actions.get(choice as usize).copied()
            };
            if let Some(a) = action {
                t.choose(token, a);
            }
        } else if choice == -1 && !t.finished() {
            t.advance(token);
        }
        let events: Vec<_> = t.events()[cursor..]
            .iter()
            .filter(|e| e.decision.is_none())
            .map(|e| json!([e.minute, e.message, e.score, e.stamina]))
            .collect();
        let options: Vec<_> = t
            .waiting()
            .into_iter()
            .flat_map(|d| d.actions.iter().map(|a| a.label()))
            .collect();
        emit(
            json!({"minute":t.minute(),"score":t.score(),"energy":t.stamina(),"done":t.finished(),
            "cue":t.waiting().map(|d|d.cue),"events":events,"options":options}),
        )
    })
}
// Replay the short synthetic fixture list locally from the selected branch.
// There are no writes or external effects.
#[no_mangle]
pub extern "C" fn promise(branch: u32) -> usize {
    let offer = trial::offer();
    if branch == 0 {
        return emit(json!({"lines":[trial::preview(&offer)],"stage":"offer"}));
    }
    let mut c = offer
        .sign(if branch == 1 {
            Package::Flexible
        } else {
            Package::Promised
        })
        .unwrap();
    let mut lines = vec![trial::signed(&c)];
    if c.progress().is_none() {
        lines.push(trial::FLEXIBLE.into());
    } else {
        for f in trial::fixtures() {
            let credit = c.record(&f).unwrap();
            let p = c.progress().unwrap();
            lines.push(trial::receipt(f.id.number, credit, p));
            match p.status {
                Status::Fulfilled => {
                    lines.push(trial::FULFILLED.into());
                    break;
                }
                Status::Breached if branch == 3 => {
                    c.request_exit().unwrap();
                    lines.push(trial::EXIT.into());
                    break;
                }
                Status::Breached if branch == 4 && p.can_extend() => {
                    c.extend().unwrap();
                }
                Status::Breached => {
                    return emit(json!({"lines":lines,"stage":"breach","extend":p.can_extend()}))
                }
                _ => {}
            }
        }
    }
    emit(json!({"lines":lines,"stage":"done"}))
}
