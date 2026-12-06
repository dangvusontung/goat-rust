use super::*;
use std::sync::{Arc, Mutex};

fn demo(seed: u64) -> Trial {
    Trial::new(Input::demo(seed), 1).unwrap()
}
fn next(t: &mut Trial) {
    while !t.finished() && t.waiting().is_none() {
        assert!(t.advance(t.token()));
    }
}
fn auto(t: &mut Trial) {
    next(t);
    while let Some(d) = t.waiting() {
        assert!(t.choose(t.token(), d.preferred));
        next(t);
    }
}

#[test]
fn ac10_1_quiet_and_unreadable() {
    let mut input = Input::demo(13);
    input.on_pitch = false;
    let mut t = Trial::new(input, 1).unwrap();
    next(&mut t);
    assert!(t.finished());
    assert!(t.events().iter().all(|e| e.decision.is_none()));
    for (cue, actions) in [
        ("", vec![Action::Reset, Action::Cut]),
        ("cue", vec![Action::Reset]),
        ("cue", vec![Action::Reset, Action::Reset]),
        ("cue", vec![]),
    ] {
        let mut t = demo(0);
        t.offer(cue, actions, Action::Reset);
        assert!(t.waiting().is_none());
    }
}

#[test]
fn ac10_3_same_minute_same_button_stale_or_invalid_command() {
    let mut t = (0..50)
        .find_map(|s| {
            let mut t = demo(s);
            t.phase = Phase::Movement;
            next(&mut t);
            let token = t.token();
            assert!(t.choose(token, Action::Run));
            next(&mut t);
            (matches!(t.phase, Phase::Ball(_)) && t.minute() == 1).then_some((t, token))
        })
        .expect("a run and receipt in the same minute");
    let old = t.1;
    let t = &mut t.0;
    let token = t.token();
    let before = (t.events.clone(), t.now, t.rng_state(), t.phase);
    let button = t.waiting().unwrap().actions[0];
    assert!(!t.choose(old, button));
    assert!(!t.choose(
        Token {
            session: 2,
            ..token
        },
        button
    ));
    assert!(!t.choose(token, Action::Run));
    assert!(!t.advance(token));
    assert_eq!(token, t.token());
    assert_eq!(before, (t.events.clone(), t.now, t.rng_state(), t.phase));
    assert!(t.choose(token, button));
}

#[test]
fn ac10_3_racing_commands_apply_once() {
    let mut t = demo(17);
    t.phase = Phase::Movement;
    next(&mut t);
    let token = t.token();
    let state = Arc::new(Mutex::new(t));
    let jobs = [Action::Run, Action::Support].map(|a| {
        let s = state.clone();
        std::thread::spawn(move || s.lock().unwrap().choose(token, a))
    });
    assert_eq!(
        jobs.into_iter()
            .map(|j| usize::from(j.join().unwrap()))
            .sum::<usize>(),
        1
    );
    assert_eq!(state.lock().unwrap().now, 1);
}

#[test]
fn ac10_4_last_tick_preserves_goal_and_cuts_unfinished_attack() {
    let mut saw_goal = false;
    for seed in 0..64 {
        let mut t = demo(seed);
        t.now = 15 * TICKS - 1;
        t.zone = 4;
        t.phase = Phase::Ball(None);
        next(&mut t);
        let action = if seed == 0 {
            Action::Reset
        } else {
            Action::Shoot
        };
        assert!(t.choose(t.token(), action));
        assert!(t.finished());
        let end = t.events().last().unwrap();
        assert_eq!((end.minute, end.tick), (15, TICKS as u8));
        if seed == 0 {
            assert!(t.home && t.zone == 3 && t.score == [0; 2]);
        }
        saw_goal |= t.score[0] == 1;
        assert_eq!(
            t.score[0] as usize,
            t.events
                .iter()
                .filter(|e| e.message == "Đội nhà ghi bàn!")
                .count()
        );
        assert!(!t.advance(t.token()));
        assert!(!t.choose(t.token(), action));
        assert_eq!(
            t.events
                .iter()
                .filter(|e| e.message == "Hết đoạn thử.")
                .count(),
            1
        );
    }
    assert!(saw_goal);
}

#[test]
fn ac10_5_reenter_automatic_choices_at_both_speeds() {
    for seed in 0..64 {
        let mut a = demo(seed);
        auto(&mut a);
        for fast in [true, false] {
            let mut b = Trial::new(a.input.clone(), 2).unwrap();
            let mut actions = a.events().iter().filter_map(|e| e.action);
            while !b.finished() {
                if b.waiting().is_some() {
                    assert!(b.choose(b.token(), actions.next().unwrap()));
                } else if fast {
                    next(&mut b);
                } else {
                    assert!(b.advance(b.token()));
                }
            }
            assert_eq!(actions.next(), None);
            assert_eq!(a.events(), b.events());
            assert_eq!(a.rng_state(), b.rng_state());
        }
    }
}

#[test]
fn ac10_2_9_counterfactual_first_physical_difference() {
    // Compare the first local sequence before another player action. Ignore
    // initial score, cue wording and hidden gap metadata as evidence.
    for factor in ["run", "line", "pressure", "style", "score", "men"] {
        let mut found = false;
        for seed in 1..=200 {
            let simulate = |changed: bool| {
                let mut i = Input::demo(seed);
                i.style = Style::Short;
                if changed {
                    match factor {
                        "line" => i.high_line = false,
                        "pressure" => i.pressure = 95,
                        "style" => i.style = Style::Direct,
                        "score" => i.score = [0, 1],
                        "men" => i.men = [10, 11],
                        _ => (),
                    }
                }
                let mut t = Trial::new(i, 1).unwrap();
                if matches!(factor, "run" | "pressure" | "line") {
                    // Medium pressure makes a well-timed run matter even with average vision.
                    if factor == "line" {
                        t.input.pressure = 65;
                    }
                    t.phase = Phase::Movement;
                    next(&mut t);
                    let a = if changed && factor == "run" {
                        Action::Support
                    } else {
                        Action::Run
                    };
                    assert!(t.choose(t.token(), a));
                    while matches!(t.phase, Phase::AwaitPass(..)) {
                        t.step();
                        t.complete_tick();
                    }
                } else {
                    t.now = TICKS * 12;
                    t.step();
                }
                t
            };
            let (a, b) = (simulate(false), simulate(true));
            if (a.zone, a.home) == (b.zone, b.home) {
                continue;
            }
            let physical = |e: &Event| (e.zone, e.home_ball);
            let count = a.events.len().max(b.events.len());
            let at = |t: &Trial, n: usize| physical(&t.events[n.min(t.events.len() - 1)]);
            let n = (0..count).find(|&n| at(&a, n) != at(&b, n)).unwrap();
            println!(
                "{factor} seed={seed} first zone/possession difference #{}: {:?} vs {:?}",
                n + 1,
                at(&a, n),
                at(&b, n)
            );
            println!("A {:?}\nB {:?}", a.events, b.events);
            found = true;
            break;
        }
        assert!(found, "missing counterexample for {factor}");
    }
}

#[test]
fn ac10_4_7_red_only_removes_actual_offender() {
    for player_shoves in [true, false] {
        let mut found = false;
        for seed in 0..100 {
            let mut t = demo(seed);
            t.phase = Phase::Clash(Clash {
                near: player_shoves,
                hot: true,
                protects: true,
                ticks_left: 1,
                frustration: 95,
                composure: 20,
            });
            t.yellows = [1, 1];
            next(&mut t);
            t.waiting.as_mut().unwrap().actions.reverse();
            let r = if player_shoves {
                Reaction::Shove
            } else {
                Reaction::Approach
            };
            assert!(t.choose(t.token(), Action::React(r)));
            if t.men[0] == 11 {
                continue;
            }
            assert_eq!(t.men, [10, 11]);
            assert_eq!(t.active, [!player_shoves, player_shoves]);
            let id = if player_shoves {
                t.input.player.id
            } else {
                t.input.partner.id
            };
            assert_eq!(t.events.last().unwrap().actor, Some(id));
            let start = t.events.len();
            auto(&mut t);
            assert!(t.events[start..].iter().all(|e| e.actor != Some(id)));
            found = true;
            break;
        }
        assert!(found);
    }
}

#[test]
fn ac10_8_memory_specific_to_witness() {
    let mut t = demo(1);
    t.phase = Phase::Ball(None);
    next(&mut t);
    assert!(t.choose(t.token(), Action::Cut));
    t.home = true;
    t.phase = Phase::Ball(None);
    next(&mut t);
    let d = t.waiting().unwrap();
    assert!(d.actions.contains(&Action::Cut) && d.actions.contains(&Action::Flank));
    assert!(t.choose(t.token(), Action::Reset));
    t.input.marker.id = ActorId(205);
    t.phase = Phase::Ball(None);
    next(&mut t);
    assert!(!t.waiting().unwrap().actions.contains(&Action::Flank));
}

#[test]
fn ac14_2_pass_wait_does_not_consume_window() {
    let mut t = demo(4);
    let gap = Gap {
        opens: 0,
        closes: 1,
        noticed: Some(0),
    };
    t.phase = Phase::Ball(Some(gap));
    next(&mut t);
    assert!(!t.advance(t.token()));
    assert!(t.choose(t.token(), Action::Through));
    assert!(t
        .events
        .iter()
        .any(|e| e.message == "Đường chuyền rời chân."));
    t.phase = Phase::Ball(Some(gap));
    next(&mut t);
    assert!(!t.waiting().unwrap().actions.contains(&Action::Through));
}

#[test]
fn m01_rejects_duplicate_or_misassigned_actors() {
    for field in 0..4 {
        let mut i = Input::demo(0);
        match field {
            0 => i.marker.id = i.partner.id,
            1 => i.partner.team = i.marker.team,
            2 => i.player.assignment = i.marker.assignment,
            _ => i.version = VERSION + 1,
        }
        assert!(Trial::new(i, 1).is_err());
    }
}

#[test]
fn ac10_3_intercept_cancels_receipt_and_allows_defence() {
    for seed in 0..500 {
        let mut t = demo(seed);
        t.phase = Phase::Movement;
        next(&mut t);
        assert!(t.choose(t.token(), Action::Run));
        if !t.events.iter().any(|e| e.message == "Hậu vệ cắt bóng.") {
            continue;
        }
        assert_eq!(t.phase, Phase::Build);
        assert!(!t.home);
        assert_eq!(t.stamina(), 95);
        next(&mut t);
        if t.phase == Phase::Defend {
            assert!(!t.waiting().unwrap().actions.contains(&Action::Shoot));
            return;
        }
    }
    panic!("no defensive intervention after an intercepted pass");
}
