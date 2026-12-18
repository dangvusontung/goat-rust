#[derive(Clone, Copy, Default)]
#[repr(C)]
struct V {
    x: f32,
    z: f32,
}
fn v(x: f32, z: f32) -> V {
    V { x, z }
}
impl V {
    fn add(self, b: V, k: f32) -> Self {
        v(self.x + b.x * k, self.z + b.z * k)
    }
    fn len(self) -> f32 {
        self.x.hypot(self.z)
    }
    fn unit(self) -> Self {
        self.add(self, 1. / self.len().max(0.001) - 1.)
    }
    fn clamp(self) -> Self {
        v(self.x.clamp(-11., 11.), self.z.clamp(-15., 15.))
    }
    fn dist(self, b: V) -> f32 {
        self.add(b, -1.).len()
    }
}
#[repr(C)]
pub struct Drill {
    p: [V; 6],
    ball: V,
    owner: f32,
    blue: f32,
    red: f32,
    time: f32,
    velocity: V,
    last: usize,
    held: f32,
    touch_delay: f32,
    passing: bool,
}
#[no_mangle]
pub extern "C" fn start() -> *mut Drill {
    Box::into_raw(Box::new(Drill {
        p: [
            v(0., -7.),
            v(-6., 1.),
            v(7., 2.),
            v(-2., 0.),
            v(4., 6.),
            v(-6., 10.),
        ],
        ball: v(0., -6.),
        owner: 0.,
        blue: 0.,
        red: 0.,
        time: 0.,
        velocity: V::default(),
        last: 0,
        held: 0.,
        touch_delay: 0.,
        passing: false,
    }))
}
/// # Safety
/// Pass a live handle from start exactly once.
#[no_mangle]
pub unsafe extern "C" fn finish(s: *mut Drill) {
    drop(Box::from_raw(s))
}
#[no_mangle]
pub extern "C" fn tick(s: &mut Drill, dt: f32, x: f32, z: f32, yaw: f32, pass: i32) {
    advance(s, dt, x, z, yaw, pass, false)
}

mod ball;

#[no_mangle]
pub extern "C" fn tick_physics(s: &mut Drill, dt: f32, x: f32, z: f32, yaw: f32, power: i32) {
    advance(s, dt, x, z, yaw, power, true)
}

fn advance(s: &mut Drill, dt: f32, x: f32, z: f32, yaw: f32, pass: i32, physics: bool) {
    let forward = v(yaw.sin(), yaw.cos());
    s.time += dt;
    s.held += dt;
    let owner = s.owner as i32;
    let team = owner / 3;
    let old = s.p;
    for i in 0..6 {
        let a = old[i];
        let dir = if i == 0 {
            v(x, z)
        } else {
            let side = i as i32 / 3;
            let chase = (owner < 0 || side != team)
                && !(side * 3..side * 3 + 3).any(|j| old[j as usize].dist(s.ball) < a.dist(s.ball));
            let target = if chase {
                s.ball
            } else if owner == i as i32 {
                v(0., 0.)
            } else {
                let lane = [0., -7., 7.][i % 3];
                v(
                    lane + 2. * (s.time + i as f32).sin(),
                    s.ball.z * 0.45
                        + if side == 0 { 5. } else { -5. }
                        + 4. * (s.time * 0.7 + i as f32).cos(),
                )
            };
            let d = target.add(a, -1.);
            d.unit().add(d.unit(), d.len().min(1.) - 1.)
        };
        let mut next = a.add(dir, dt * if i == 0 { 5.8 } else { 3.6 });
        for (j, b) in old.iter().enumerate() {
            if j != i && next.dist(*b) < 0.85 {
                next = b.add(next.add(*b, -1.).unit(), 0.85)
            }
        }
        s.p[i] = if physics {
            v(next.x.clamp(-11.72, 11.72), next.z.clamp(-15.72, 15.72))
        } else {
            next.clamp()
        };
    }
    if owner >= 0 {
        let i = owner as usize;
        if !physics {
            s.ball = s.p[i].add(
                if i == 0 {
                    forward
                } else {
                    s.p[i].add(old[i], -1.).unit()
                },
                0.65,
            );
        }
        let mut best = -2.;
        let mut aim = forward;
        let mut distance = 0.;
        for j in team as usize * 3..team as usize * 3 + 3 {
            if i == j {
                continue;
            }
            let d = s.p[j].add(s.ball, -1.).unit();
            let score = if i == 0 {
                d.x * forward.x + d.z * forward.z
            } else {
                let mut clearance = 10_f32;
                for k in 0..6 {
                    if k / 3 != j / 3 {
                        clearance = clearance.min(s.p[k].dist(s.p[j]))
                    }
                }
                clearance + 2. * (s.time + j as f32).sin()
            };
            if score > best {
                best = score;
                aim = d;
                distance = s.p[j].dist(s.ball);
            }
        }
        if (i == 0 && pass != 0)
            || (i != 0
                && ((physics
                    && s.held > 0.21
                    && (0..6).any(|j| j / 3 != i / 3 && s.p[j].dist(s.ball) < 1.45))
                    || s.held > 1.45
                    || (s.held > 0.46
                        && (0..6).any(|j| j / 3 != i / 3 && s.p[j].dist(s.p[i]) < 2.1))))
        {
            if physics {
                let charge = if i == 0 {
                    (pass as f32 / 100.).clamp(0., 1.)
                } else {
                    0.60
                };
                if best > 0.45 {
                    ball::kick(s, i, aim, ball::pass_speed(distance, charge));
                } else {
                    ball::kick(s, i, forward, 12. + 10. * charge);
                }
            } else {
                s.last = i;
                s.owner = -1.;
                s.velocity = V::default().add(if best > 0.45 { aim } else { forward }, 17.);
                s.held = 0.;
            }
        } else if physics {
            ball::dribble(s, i, old[i], dt);
        } else if s.held > 0.65 {
            for j in 0..6 {
                if i / 3 != j / 3 && s.p[j].dist(s.p[i]) < 1.45 {
                    s.owner = j as f32;
                    s.held = 0.;
                    break;
                }
            }
        }
    } else if !physics {
        let next = s.ball.add(s.velocity, dt);
        s.ball = next.clamp();
        if next.x != s.ball.x {
            s.velocity.x *= -1.
        }
        if next.z != s.ball.z {
            s.velocity.z *= -1.
        }
        for i in 0..6 {
            if (i != s.last || s.held > 0.3) && s.p[i].dist(s.ball) < 1.15 {
                if i != s.last && i / 3 == s.last / 3 {
                    if i < 3 {
                        s.blue += 1.
                    } else {
                        s.red += 1.
                    }
                }
                s.owner = i as f32;
                s.held = 0.;
                break;
            }
        }
    }
    if physics {
        ball::integrate(s, dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pass_and_interception() {
        for intercept in [false, true] {
            let mut s = unsafe { Box::from_raw(start()) };
            s.p[1] = v(0., -1.);
            s.p[3] = if intercept { v(0., -4.) } else { v(9., 8.) };
            tick(&mut s, 0.01, 0., 0., 0., 1);
            assert_eq!(s.owner, -1.);
            for _ in 0..50 {
                tick(&mut s, 0.01, 0., 0., 0., 0);
                if s.owner >= 0. {
                    break;
                }
            }
            assert_eq!(s.owner, if intercept { 3. } else { 1. });
            assert_eq!(s.blue, if intercept { 0. } else { 1. });
        }
    }
    #[test]
    fn continuous_drill() {
        for strategy in [0., 1., 2.] {
            let mut s = unsafe { Box::from_raw(start()) };
            for frame in 0..10800 {
                let a = s.time * strategy;
                tick(
                    &mut s,
                    1. / 90.,
                    a.sin(),
                    a.cos(),
                    a,
                    (frame % 60 == 0) as i32,
                );
                assert!(s.p.iter().all(|p| p.x.abs() <= 11. && p.z.abs() <= 15.));
                assert!(s.ball.len() < 21.);
            }
            println!("strategy {strategy}: {} vs {}", s.blue, s.red);
            assert!(s.blue + s.red > 10.);
        }
    }
}
