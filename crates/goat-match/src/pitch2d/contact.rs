//! First point of contact between successive samples of a kicked ball.
use super::*;

#[derive(Clone, Copy)]
pub(super) enum Contact {
    Player(usize),
    Side,
    End,
}

impl Match {
    // Identity-derived phase follows the player when a fixture exchanges shirts or slots.
    fn tie_priority(&self, slot: usize) -> u64 {
        let mut n = self.p[slot].phase.to_bits() ^ u64::from(self.seed) ^ self.k as u64;
        n = (n ^ (n >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        n ^ (n >> 27)
    }

    pub(super) fn pass_contact(
        &self,
        start: Point,
        end: Point,
        f: Flight,
    ) -> Option<(Contact, f64)> {
        let (vx, vy) = (end.x - start.x, end.y - start.y);
        let mut best = None;
        let mut time = 1.;
        let mut priority = 0;
        let xline = if vx > 0. { 105.11 } else { -0.11 };
        let yline = if vy > 0. { 68.11 } else { -0.11 };
        for (delta, v, kind) in [
            (xline - start.x, vx, Contact::End),
            (yline - start.y, vy, Contact::Side),
        ] {
            let t = delta / v;
            if t >= 0. && t <= time {
                time = t;
                best = Some(kind);
            }
        }
        for i in 0..22 {
            if !self.active(i) || i == f.from {
                continue;
            }
            let a = self.p[i];
            let opponent = i / 11 != f.from / 11;
            let skill = if opponent {
                AttrId::Interceptions
            } else {
                AttrId::BallControl
            };
            let reach = if opponent { 1.25 } else { 1.2 } + 0.3 * a.skills[skill as usize];
            let dx = start.x - a.p.x;
            let dy = start.y - a.p.y;
            // Broad phase avoids a quadratic solve for players far from this segment.
            if dx.abs() > reach + vx.abs() || dy.abs() > reach + vy.abs() {
                continue;
            }
            let t = if dx * dx + dy * dy <= reach * reach {
                Some(0.)
            } else {
                shot::swept_circle(dx, dy, vx, vy, reach)
            };
            let Some(t) = t.filter(|&t| t <= time) else {
                continue;
            };
            let at = pt(start.x + vx * t, start.y + vy * t);
            if opponent && dist(at, f.start) <= 2. {
                continue;
            }
            if f.height(at)
                > (if opponent { 2. } else { 1.6 }) + 0.4 * a.skills[AttrId::Jumping as usize]
            {
                continue;
            }
            let rank = self.tie_priority(i);
            if t < time || rank >= priority {
                best = Some(Contact::Player(i));
                time = t;
                priority = rank;
            }
        }
        best.map(|hit| (hit, time))
    }

    pub(super) fn pass_exit(&mut self, side: bool, f: Flight) {
        if side {
            self.team = 1 - f.from / 11;
            self.stop(Restart::Throw);
            return;
        }
        let attack = if (self.b.x > 52.5) == (self.dir(0) > 0.) {
            0
        } else {
            1
        };
        self.team = attack;
        if (self.b.y - 34.).abs() < 3.55 && f.height(self.b).max(0.11) < 2.33 {
            if let Some((kind, kicker)) = self.restarted_by {
                if kicker / 11 != attack {
                    self.stop(Restart::Corner);
                    return;
                }
                if matches!(kind, Restart::Throw | Restart::Indirect | Restart::DropBall) {
                    self.stop(Restart::GoalKick);
                    return;
                }
            }
            self.record(
                self.pending_kick.unwrap(),
                attack,
                Some(f.from),
                None,
                Incident::GoalAwarded,
            );
            self.resolve_kick(None);
            self.loose = None;
            self.flight = None;
            self.score[attack] += 1;
            self.note("VÀO!", "goal");
            self.pause = self.goal_pause_ticks();
        } else {
            self.stop(if attack == f.from / 11 {
                Restart::GoalKick
            } else {
                Restart::Corner
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn simultaneous_challenge_winner_follows_identity_under_slot_swap() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        for i in 0..22 {
            m.p[i].p = pt(40., 60.);
        }
        m.p[9].p = pt(30., 34.);
        m.take(9);
        m.pass(8);
        let f = m.flight.unwrap();
        m.p[13].p = pt(36., 34.);
        m.p[14].p = pt(36., 34.);
        let winner = |m: &Match| match m.pass_contact(pt(33., 34.), pt(40., 34.), f).unwrap().0 {
            Contact::Player(i) => m.p[i].phase.to_bits(),
            _ => panic!("expected player touch"),
        };
        let first = winner(&m);
        m.p.swap(13, 14);
        assert_eq!(winner(&m), first);
    }
}
