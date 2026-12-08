//! Two-on-one rules for the in-memory trial. Timing and contest modifiers
//! are experimental. Ticks are absolute within the segment.

use crate::{contest::resolve_contest, headspace::Headspace};
use goat_fixed::Fixed;
use goat_rng::RngSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gap {
    pub opens: u16,
    pub closes: u16,
    /// Private to the simulator until this tick. None means never noticed.
    pub noticed: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    Intercepted,
    Wide,
    Miscontrolled,
    Received,
}

impl Gap {
    /// Running behind a high line or dropping against a deep line buys
    /// an extra tick. Pressure shortens the window and delays recognition.
    pub fn open(
        now: u16,
        high_line: bool,
        runs_deep: bool,
        pressure: u8,
        vision: u8,
        rng: &mut impl RngSource,
    ) -> Self {
        let duration =
            (2 + i32::from(high_line == runs_deep) - i32::from(pressure.min(100)) / 50) as u16;
        let closes = now.saturating_add(duration);
        let noticed = if now == closes {
            None
        } else {
            let difficulty = i32::from(pressure) / 2 + i32::from(rng.next_range_u8(0, 99));
            let delay = (difficulty - i32::from(vision)).max(0) as u16 / 30;
            let at = now.saturating_add(delay);
            (at < closes).then_some(at)
        };
        Self {
            opens: now,
            closes,
            noticed,
        }
    }

    pub fn can_pass(self, now: u16) -> bool {
        (self.opens..self.closes).contains(&now) && self.noticed.is_some_and(|at| at <= now)
    }

    pub fn teammate_passes(self, now: u16, pressure: u8, short: u8) -> bool {
        self.can_pass(now) && pressure <= short.saturating_add(40)
    }

    /// Roll only the stages reached. Finishing requires a separate action.
    pub fn release(
        self,
        now: u16,
        short: u8,
        defence: u8,
        control: u8,
        rng: &mut impl RngSource,
    ) -> Option<Delivery> {
        if !self.can_pass(now) {
            return None;
        }
        Some(if !check(short, defence, 25, rng) {
            Delivery::Wide
        } else if !check(short, defence, 35, rng) {
            Delivery::Intercepted
        } else if !check(control, defence, 30, rng) {
            Delivery::Miscontrolled
        } else {
            Delivery::Received
        })
    }
}

pub fn shoot(finishing: u8, defence: u8, rng: &mut impl RngSource) -> bool {
    check(finishing, defence, 0, rng)
}

fn check(skill: u8, defence: u8, bonus: i32, rng: &mut impl RngSource) -> bool {
    resolve_contest(
        Fixed::from_int(skill.into()),
        defence,
        &Headspace::new(),
        Fixed::from_int(100),
        bonus,
        rng,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use goat_rng::GoatRng;

    // One fixed d100 per stage. Unused stages are discarded, never shifted.
    struct Rolls(std::array::IntoIter<u64, 5>);
    impl RngSource for Rolls {
        fn next_u64(&mut self) -> u64 {
            self.0.next().unwrap()
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Controlled {
        Passer,
        Runner,
    }

    #[derive(Debug, PartialEq, Eq)]
    struct Trace {
        gap: Gap,
        release: Option<u16>,
        delivery: Option<Delivery>,
        goal: Option<bool>,
    }

    fn probe(
        seed: u64,
        user: Controlled,
        player_vision: u8,
        teammate_vision: u8,
        short: u8,
    ) -> Trace {
        let mut rng = GoatRng::new(seed);
        let mut rolls = Rolls(std::array::from_fn(|_| rng.next_range_u64(0, 99)).into_iter());
        let passer_vision = match user {
            Controlled::Passer => player_vision,
            Controlled::Runner => teammate_vision,
        };
        let gap = Gap::open(3, true, true, 70, passer_vision, &mut rolls);
        let release = (gap.opens..gap.closes).find(|&t| match user {
            Controlled::Passer => gap.can_pass(t),
            Controlled::Runner => gap.teammate_passes(t, 70, short),
        });
        let delivery = release.and_then(|at| gap.release(at, short, 60, 65, &mut rolls));
        let goal = (delivery == Some(Delivery::Received)).then(|| shoot(60, 60, &mut rolls));
        Trace {
            gap,
            release,
            delivery,
            goal,
        }
    }

    #[derive(Default)]
    struct Totals {
        delay: u32,
        missed: u32,
        releases: u32,
        reached: u32,
        cuts: u32,
        off_target: u32,
    }
    impl Totals {
        fn record(&mut self, t: &Trace) {
            self.delay += u32::from(t.gap.noticed.unwrap_or(t.gap.closes) - t.gap.opens);
            self.missed += u32::from(t.gap.noticed.is_none());
            self.releases += u32::from(t.release.is_some());
            self.reached += u32::from(matches!(
                t.delivery,
                Some(Delivery::Miscontrolled | Delivery::Received)
            ));
            self.off_target += u32::from(t.goal == Some(false));
            if t.delivery == Some(Delivery::Intercepted) {
                self.cuts += 1;
                assert_eq!(t.goal, None);
            }
        }
    }

    #[test]
    fn ac14_1_3_two_on_one_probe() {
        for user in [Controlled::Passer, Controlled::Runner] {
            let mut totals: [Totals; 3] = Default::default();
            for seed in 0..1000 {
                let run = |passer, runner, short| match user {
                    Controlled::Passer => probe(seed, user, passer, runner, short),
                    Controlled::Runner => probe(seed, user, runner, passer, short),
                };
                let baseline = run(30, 30, 30);
                let aware = run(90, 30, 30);
                let precise = run(90, 30, 90);
                assert_eq!(baseline, run(30, 90, 30));
                assert_eq!(aware.gap, precise.gap);
                assert_eq!(aware.release, precise.release);
                for (stats, trace) in totals.iter_mut().zip([baseline, aware, precise]) {
                    stats.record(&trace);
                }
            }
            let [baseline, aware, precise] = &totals;
            assert!(baseline.delay > aware.delay && baseline.missed > aware.missed);
            assert!(precise.reached > aware.reached);
            assert!(aware.off_target > 0 && aware.cuts > 0);
            for (stats, name) in totals.iter().zip(["V30 SP30", "V90 SP30", "V90 SP90"]) {
                println!("{user:?} {name} mean delay {}/1000 ticks, missed {}/1000, reached {}/{} releases, intercepted {}, shot missed {}", stats.delay,stats.missed,stats.reached,stats.releases,stats.cuts,stats.off_target);
            }
        }
    }

    #[test]
    fn ac14_2_only_simulated_ticks_close_the_gap() {
        let mut rng = GoatRng::new(42);
        let closed = Gap::open(4, false, true, 100, 90, &mut rng);
        assert_eq!(closed.opens, closed.closes);
        let gap = Gap {
            opens: 3,
            closes: 5,
            noticed: Some(4),
        };
        let before = rng.clone();
        for _ in 0..3 {
            assert!(gap.can_pass(4));
            assert!(!gap.teammate_passes(4, 95, 30));
        }
        for (window, tick) in [(gap, 3), (gap, 5), (closed, 4)] {
            assert_eq!(window.release(tick, 90, 60, 80, &mut rng), None);
        }
        assert_eq!(before, rng);
    }
}
