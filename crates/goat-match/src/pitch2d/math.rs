//! The match owns its arithmetic version. Scope it to each synchronous call
//! so player, flight and geometry helpers all use the same kernels.
use std::cell::Cell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Native,
    Portable,
    Legacy(bool),
}

thread_local! {
    static MODE: Cell<Mode> = const { Cell::new(Mode::Native) };
}

#[must_use]
pub(super) struct Guard(Mode);

impl Drop for Guard {
    fn drop(&mut self) {
        MODE.set(self.0);
    }
}

pub(super) fn enter(portable: bool) -> Guard {
    let previous = MODE.get();
    if portable {
        MODE.set(Mode::Portable);
    }
    Guard(previous)
}

/// Retry an unmarked V2 replay using its original Android or Linux norm.
/// Portable checkpoints always take precedence. The scope is synchronous,
/// thread-local, nestable, and restored on early return or unwinding.
pub fn with_legacy_hypot<T>(android: bool, run: impl FnOnce() -> T) -> T {
    let _scope = Guard(MODE.replace(Mode::Legacy(android)));
    run()
}

#[inline]
pub(super) fn hypot(x: f64, y: f64) -> f64 {
    match MODE.get() {
        Mode::Native => x.hypot(y),
        Mode::Portable => libm::hypot(x, y),
        Mode::Legacy(android) => super::legacy_hypot::hypot(x, y, android),
    }
}

#[inline]
pub(super) fn sin(x: f64) -> f64 {
    if MODE.get() == Mode::Portable {
        libm::sin(x)
    } else {
        x.sin()
    }
}

#[inline]
pub(super) fn cos(x: f64) -> f64 {
    if MODE.get() == Mode::Portable {
        libm::cos(x)
    } else {
        x.cos()
    }
}

#[inline]
pub(super) fn atan2(y: f64, x: f64) -> f64 {
    if MODE.get() == Mode::Portable {
        libm::atan2(y, x)
    } else {
        y.atan2(x)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_is_nested_thread_local_and_unwind_safe() {
        assert_eq!(MODE.get(), Mode::Native);
        with_legacy_hypot(true, || {
            let _ = std::panic::catch_unwind(|| {
                with_legacy_hypot(false, || {
                    assert_eq!(MODE.get(), Mode::Legacy(false));
                    panic!("abort replay");
                });
            });
            assert_eq!(MODE.get(), Mode::Legacy(true));
            std::thread::spawn(|| assert_eq!(MODE.get(), Mode::Native))
                .join()
                .unwrap();
            let _scope = enter(true);
            assert_eq!(MODE.get(), Mode::Portable);
        });
        assert_eq!(MODE.get(), Mode::Native);
    }
}
