// Ground-plane ball dynamics for the Unity drill. Distances in metres, time in seconds.
use super::*;

const REACH: f32 = 1.32;
const CONTACT: f32 = 0.82;

impl V {
    fn scale(self, k: f32) -> Self {
        v(self.x * k, self.z * k)
    }
    fn dot(self, b: Self) -> f32 {
        self.x * b.x + self.z * b.z
    }
}

pub fn kick(s: &mut Drill, i: usize, aim: V, speed: f32) {
    s.velocity = aim.scale(speed);
    s.owner = -1.;
    s.last = i;
    s.passing = true;
    s.held = 0.;
    s.touch_delay = 0.15;
}

pub fn dribble(s: &mut Drill, i: usize, old: V, dt: f32) {
    if s.touch_delay > 0. || dt <= 0. {
        return;
    }
    let travel = s.p[i].add(old, -1.);
    let pace = travel.len() / dt;
    let offset = s.ball.add(s.p[i], -1.);
    if pace > 0.15 {
        // Re-aim only on foot contact. A sudden cut can leave the ball behind.
        let dir = travel.unit();
        let target = dir.scale(1.08);
        let push = target.add(offset, -1.).scale(3.4).add(dir, pace + 0.45);
        s.velocity = push.scale((7.4 / push.len().max(0.01)).min(1.));
        s.touch_delay = 0.23;
    } else if s.velocity.len() > 0.1 {
        // Cushion a rolling ball instead of freezing it the instant the stick lifts.
        s.velocity = s.velocity.scale(0.28);
        s.touch_delay = 0.17;
    }
}

// Match Unity StepBall's rolling losses. Solve dv/dt = -A - Bv²
// backwards in distance using d(v²)/dx = -2(A + Bv²).
const A: f32 = 1.9;
const B: f32 = 0.013;
pub fn pass_speed(distance: f32, charge: f32) -> f32 {
    let arrival = 4. + 12. * charge;
    let extra = (arrival * arrival + A / B) * (2. * B * distance).exp_m1();
    (arrival * arrival + extra).sqrt().min(22.)
}

fn roll(s: &mut Drill, dt: f32) {
    let speed = s.velocity.len();
    if speed > 0. {
        let duration = dt.min(speed / A);
        let mid = speed - 0.5 * (A + B * speed * speed) * duration;
        let next = (speed - (A + B * mid * mid) * duration).max(0.);
        s.ball = s
            .ball
            .add(s.velocity, duration * (speed + next) / (2. * speed));
        s.velocity = s.velocity.scale(next / speed);
    }
    // Inside faces of the training boards, minus the 12 cm ball radius.
    for (coord, vel, limit) in [
        (&mut s.ball.x, &mut s.velocity.x, 12.26),
        (&mut s.ball.z, &mut s.velocity.z, 16.26),
    ] {
        if coord.abs() > limit {
            *coord = coord.signum() * limit;
            *vel *= -0.63;
        }
    }
}

pub fn integrate(s: &mut Drill, dt: f32) {
    s.touch_delay = (s.touch_delay - dt).max(0.);
    roll(s, dt);
    let owner = s.owner as i32;
    if owner >= 0 && s.p[owner as usize].dist(s.ball) > REACH {
        s.last = owner as usize;
        s.owner = -1.;
        s.held = 0.;
        s.passing = false;
    }
    // Players can only challenge the ball. Moving near its owner alone isn't a tackle.
    let mut nearest = None;
    let mut range = CONTACT;
    for i in 0..6 {
        if s.owner >= 0. {
            if i / 3 == owner as usize / 3 || s.held < 0.28 {
                continue;
            }
        } else if i == s.last && s.held < 0.16 {
            continue;
        }
        let d = s.p[i].dist(s.ball);
        if d < range {
            nearest = Some(i);
            range = d;
        }
    }
    if let Some(i) = nearest {
        let from = if s.owner >= 0. {
            owner as usize
        } else {
            s.last
        };
        if s.passing && i != from && i / 3 == from / 3 {
            if i < 3 {
                s.blue += 1.
            } else {
                s.red += 1.
            }
        }
        s.passing = false;
        s.owner = i as f32;
        s.held = 0.;
        s.touch_delay = (0.045 + 0.004 * s.velocity.len()).min(0.12);
        // A hard pass carries farther off the receiving foot.
        let normal = s.ball.add(s.p[i], -1.).unit();
        let incoming = s.velocity.dot(normal).min(0.);
        s.velocity = s.velocity.add(normal, -1.35 * incoming).scale(0.36);
        if from / 3 != i / 3 && owner >= 0 {
            s.velocity = s.velocity.add(normal, 2.);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn new_game() -> Box<Drill> {
        unsafe { Box::from_raw(start()) }
    }
    #[test]
    fn pass_arrival_across_distances_and_steps() {
        for hz in [60., 90., 240.] {
            for distance in [3., 10., 20.] {
                for charge in [0.01, 0.5, 1.] {
                    let mut s = new_game();
                    s.ball = v(0., -10.);
                    let exit = pass_speed(distance, charge);
                    s.velocity = v(0., exit);
                    for _ in 0..1200 {
                        if s.ball.z >= distance - 10. {
                            break;
                        }
                        roll(&mut s, 1. / hz);
                    }
                    assert!(s.ball.z >= distance - 10.);
                    // At 20 m full charge reaches the launch cap.
                    let expected = if distance == 20. && charge == 1. {
                        assert_eq!(exit, 22.);
                        15.13
                    } else {
                        4. + 12. * charge
                    };
                    assert!(
                        (s.velocity.z - expected).abs() < 0.1,
                        "{hz} Hz, {distance} m, charge {charge}"
                    );
                    if hz == 90. {
                        println!(
                            "{distance}m charge {charge}: {exit:.2} -> {:.2} m/s",
                            s.velocity.z
                        );
                    }
                }
            }
        }
        assert_eq!(pass_speed(35., 1.), 22.);
    }
    #[test]
    fn drag_stops_and_boards_dissipate() {
        let mut s = new_game();
        s.ball = v(12.24, 0.);
        s.velocity = v(5., 0.);
        roll(&mut s, 0.01);
        assert!(s.velocity.x < -3. && s.velocity.x > -3.2);
        for _ in 0..250 {
            roll(&mut s, 0.01);
        }
        assert_eq!(s.velocity.len(), 0.);
    }
    #[test]
    fn carry_and_cut() {
        let mut s = new_game();
        let start = s.ball;
        tick_physics(&mut s, 0.01, 0., 0., 3., 0);
        assert_eq!(start.dist(s.ball), 0.);
        for _ in 0..8 {
            tick_physics(&mut s, 0.01, 0., 1., 0., 0);
        }
        let z = s.ball.z;
        for _ in 0..6 {
            tick_physics(&mut s, 0.01, 0., -1., 0., 0);
        }
        assert!(s.ball.z > z);
        assert_eq!(s.owner, -1.);
    }
    #[test]
    fn power_and_reception() {
        let mut speeds = Vec::new();
        for power in [1, 100] {
            let mut s = new_game();
            s.p[1] = v(0., -1.);
            s.p[3] = v(9., 9.);
            tick_physics(&mut s, 0.01, 0., 0., 0., power);
            let exit = s.velocity.len();
            for _ in 0..120 {
                tick_physics(&mut s, 0.01, 0., 0., 0., 0);
                if s.owner >= 0. {
                    break;
                }
            }
            assert_eq!(s.owner, 1.);
            assert_eq!(s.blue, 1.);
            assert!(s.velocity.len() < exit);
            speeds.push((exit, s.velocity.len()));
        }
        assert!(speeds[1].0 > speeds[0].0 && speeds[1].1 > speeds[0].1);
    }
    #[test]
    fn play_continues() {
        for turn in [0., 1., 2.] {
            let mut s = new_game();
            let mut stationary = 0;
            for n in 0..10800 {
                let a = s.time * turn;
                let previous = s.ball;
                tick_physics(
                    &mut s,
                    1. / 90.,
                    a.sin(),
                    a.cos(),
                    a,
                    if n % 60 == 0 { 65 } else { 0 },
                );
                assert!(s.ball.dist(previous) < 0.26);
                stationary = if s.ball.dist(previous) < 0.00001 {
                    stationary + 1
                } else {
                    0
                };
                assert!(stationary < 450, "ball stuck at frame {n}");
                assert!(s.ball.x.abs() <= 12.26 && s.ball.z.abs() <= 16.26);
            }
            println!("turn {turn} score {} {}", s.blue, s.red);
            assert!(s.red + s.blue > 10.);
        }
    }
}
