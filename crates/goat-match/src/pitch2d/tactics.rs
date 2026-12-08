use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Cover {
    pub(super) defender: usize,
    pub(super) receiver: usize,
    pub(super) point: Point,
    pub(super) tick: usize,
    pub(super) carrier: Option<usize>,
}

impl Match {
    pub(super) fn coordinate_cover(&mut self, press: usize) {
        let attack = self.team;
        let defence = 1 - attack;
        let previous = self.cover[defence];
        if previous.is_some_and(|a| {
            self.k.saturating_sub(a.tick) < 5
                && a.carrier == self.owner
                && self.active(a.defender)
                && a.defender != press
        }) {
            return;
        }
        let base = attack * 11;
        let goal = self.goal();
        let runner = (base + 1..base + 11)
            .filter(|&i| self.active(i) && Some(i) != self.owner)
            .min_by(|&a, &b| {
                let threat = |i: usize| {
                    let p = self.p[i].p;
                    dist(p, goal) + 0.35 * (p.y - 34.).abs() + 0.18 * dist(p, self.b)
                };
                threat(a).total_cmp(&threat(b))
            });
        let Some(receiver) = runner else {
            self.cover[defence] = None;
            return;
        };
        let runner = self.p[receiver];
        let to = pt(runner.p.x + runner.dx * 0.4, runner.p.y + runner.dy * 0.4);
        let lane = pt(0.4 * self.b.x + 0.6 * to.x, 0.4 * self.b.y + 0.6 * to.y);
        let cost = |i: usize| {
            let a = self.p[i];
            let abandoned = (self.x(defence, lane.x) - self.x(defence, a.p.x) - 6.).max(0.);
            dist(a.p, lane) / a.v.max(1.) + 0.04 * abandoned + 0.5 * a.fatigue
                - if previous.is_some_and(|p| p.defender == i) {
                    0.3
                } else {
                    0.
                }
        };
        let defender = (defence * 11 + 1..defence * 11 + 11)
            .filter(|&i| {
                self.active(i)
                    && i != press
                    && (self.sees(i, to)
                        || self.p[i].runner_memory.is_some_and(|(id, _, k)| {
                            id == receiver && self.k.saturating_sub(k) <= 15
                        }))
            })
            .min_by(|&a, &b| cost(a).total_cmp(&cost(b)));
        self.cover[defence] = defender.map(|i| Cover {
            defender: i,
            receiver,
            point: lane,
            tick: self.k,
            carrier: self.owner,
        });
    }
}
