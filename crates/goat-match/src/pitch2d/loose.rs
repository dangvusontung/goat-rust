use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Loose {
    velocity: Point,
    last_touch: usize,
    released: usize,
}

impl Match {
    pub(super) fn overrun_pass(&mut self, f: Flight, from: Point) {
        let distance = dist(from, self.b);
        let delta = if distance > 1e-6 {
            pt(
                (self.b.x - from.x) / distance,
                (self.b.y - from.y) / distance,
            )
        } else {
            let len = dist(f.start, f.dest).max(0.001);
            pt((f.dest.x - f.start.x) / len, (f.dest.y - f.start.y) / len)
        };
        self.loose = Some(Loose {
            velocity: pt(delta.x * f.speed, delta.y * f.speed),
            last_touch: f.from,
            released: self.k,
        });
        self.change_credit(None);
    }

    pub(super) fn heavy_touch(&mut self, f: Flight, i: usize) {
        let len = dist(f.start, f.dest).max(0.001);
        self.loose = Some(Loose {
            velocity: pt(
                (f.dest.x - f.start.x) * 5. / len,
                (f.dest.y - f.start.y) * 5. / len,
            ),
            last_touch: i,
            released: self.k,
        });
        self.touch(i, TouchKind::Deflection);
        self.change_credit(None);
        self.record(
            self.pending_kick.unwrap(),
            i / 11,
            Some(i),
            None,
            Incident::HeavyTouch,
        );
    }

    pub(super) fn spill_control(&mut self, slot: usize, velocity: Point) {
        self.close_carry();
        self.change_credit(None);
        self.next_action += 1;
        self.owner = None;
        self.loose = Some(Loose {
            velocity,
            last_touch: slot,
            released: self.k,
        });
        self.touch(slot, TouchKind::Deflection);
        self.record(
            self.next_action,
            slot / 11,
            Some(slot),
            None,
            Incident::HeavyTouch,
        );
    }

    pub(super) fn loose_step(&mut self) {
        let mut loose = self.loose.unwrap();
        let mut remaining = 0.2;
        while remaining > 0.0001 {
            let dt = 0.04f64.min(remaining);
            remaining -= dt;
            let start = self.b;
            let end = pt(
                start.x + loose.velocity.x * dt,
                start.y + loose.velocity.y * dt,
            );
            let vx = end.x - start.x;
            let vy = end.y - start.y;
            let mut time = 1.;
            let mut edge = None;
            for (coordinate, step, limit, side) in [
                (start.x, vx, if vx >= 0. { 105.11 } else { -0.11 }, false),
                (start.y, vy, if vy >= 0. { 68.11 } else { -0.11 }, true),
            ] {
                let t = (limit - coordinate) / step;
                if t >= 0. && t <= time {
                    time = t;
                    edge = Some(side);
                }
            }
            let mut contact = None;
            for i in 0..22 {
                if !self.active(i)
                    || (i == loose.last_touch && self.k.saturating_sub(loose.released) < 2)
                {
                    continue;
                }
                let a = self.p[i];
                let reach = 0.95 + 0.25 * a.skills[AttrId::BallControl as usize];
                let t = if dist(start, a.p) < reach {
                    Some(0.)
                } else {
                    shot::swept_circle(start.x - a.p.x, start.y - a.p.y, vx, vy, reach)
                };
                if let Some(t) = t {
                    if t < time {
                        time = t;
                        contact = Some(i);
                        edge = None;
                    }
                }
            }
            self.b = pt(start.x + vx * time, start.y + vy * time);
            if let Some(i) = contact {
                if self.offside_candidates & (1 << i) != 0 {
                    self.record(
                        self.pending_kick.unwrap_or(self.next_action),
                        i / 11,
                        Some(i),
                        None,
                        Incident::OffsideOffence,
                    );
                    self.team = 1 - i / 11;
                    self.stop(Restart::Indirect);
                } else {
                    if i / 11 != loose.last_touch / 11 {
                        self.record(
                            self.pending_kick.unwrap_or(self.next_action),
                            i / 11,
                            Some(i),
                            Some(i),
                            Incident::Interception,
                        );
                    }
                    self.take(i);
                }
                return;
            }
            if let Some(side) = edge {
                if side {
                    self.team = 1 - loose.last_touch / 11;
                    self.stop(Restart::Throw);
                } else {
                    let attacking = if (self.b.x > 52.5) == (self.dir(0) > 0.) {
                        0
                    } else {
                        1
                    };
                    self.team = attacking;
                    if (self.b.y - 34.).abs() < 3.55 {
                        if let Some((kind, kicker)) = self.restarted_by {
                            if kicker / 11 != attacking {
                                self.stop(Restart::Corner);
                                return;
                            }
                            if matches!(
                                kind,
                                Restart::Throw | Restart::Indirect | Restart::DropBall
                            ) {
                                self.stop(Restart::GoalKick);
                                return;
                            }
                        }
                        self.record(
                            self.pending_kick.unwrap_or(self.next_action),
                            attacking,
                            Some(loose.last_touch),
                            None,
                            Incident::GoalAwarded,
                        );
                        self.resolve_kick(None);
                        self.flight = None;
                        self.loose = None;
                        self.score[attacking] += 1;
                        self.note("VÀO!", "goal");
                        self.pause = self.goal_pause_ticks();
                    } else {
                        self.stop(if loose.last_touch / 11 == attacking {
                            Restart::GoalKick
                        } else {
                            Restart::Corner
                        });
                    }
                }
                return;
            }
            let speed = math::hypot(loose.velocity.x, loose.velocity.y);
            let deceleration = if self.mobile_rules {
                TURF_DECELERATION
            } else {
                3.8
            };
            let scale = (1. - deceleration * dt / speed.max(0.001)).max(0.);
            loose.velocity.x *= scale;
            loose.velocity.y *= scale;
        }
        self.loose = Some(loose);
    }
}
