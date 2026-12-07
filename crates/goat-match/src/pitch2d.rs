//! Continuous 11-a-side simulation. Coordinates in metres, five ticks per second.
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
#[derive(Default, Copy, Clone, Serialize, Deserialize)]
struct Point {
    x: f64,
    y: f64,
}
fn pt(x: f64, y: f64) -> Point {
    Point { x, y }
}
fn dist(a: Point, b: Point) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}
fn round(x: f64) -> f64 {
    (x * 10000. + 0.5).floor() / 10000.
}
#[derive(Default, Copy, Clone)]
struct Player {
    p: Point,
    dx: f64,
    dy: f64,
    v: f64,
    phase: f64,
}
#[derive(Copy, Clone)]
struct Flight {
    target: Option<usize>,
    dest: Point,
    start: Point,
    speed: f64,
    from: usize,
    through: bool,
    wall: Option<Point>,
    returning: bool,
    layoff: bool,
}
#[derive(Copy, Clone)]
struct Run {
    dest: Point,
    until: usize,
    marker: Option<usize>,
}
const FORM: [(f64, f64); 11] = [
    (4., 34.),
    (27., 7.),
    (24., 25.),
    (24., 43.),
    (27., 61.),
    (39., 34.),
    (50., 20.),
    (50., 48.),
    (65., 9.),
    (68., 34.),
    (65., 59.),
];
#[derive(Serialize)]
pub struct Frame {
    xy: Vec<f32>,
    score: [usize; 2],
    shots: [usize; 2],
    pct: usize,
    caption: String,
    owner: Option<usize>,
    reset: bool,
    dead: usize,
    head: [i16; 22],
}
#[derive(Serialize)]
pub struct Batch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bodies: Option<[(u8, u8); 22]>,
    pub frames: Vec<Frame>,
    pub events: Vec<Value>,
    pub decision: Option<Value>,
}
#[derive(Default, Clone)]
pub struct Match {
    seed: u32,
    k: usize,
    p: [Player; 22],
    b: Point,
    team: usize,
    owner: Option<usize>,
    flight: Option<Flight>,
    movement: Option<Run>,
    carry: Option<Run>,
    delay: i32,
    pause: usize,
    restart: Option<Restart>,
    penalty: bool,
    delegated: bool,
    next: usize,
    score: [usize; 2],
    shots: [usize; 2],
    pos: [usize; 2],
    caption: String,
    events: Vec<Value>,
    pending: Option<Value>,
    drill: Option<bool>,
    interactive: bool,
}
#[derive(Clone, Copy, PartialEq)]
enum Restart {
    GoalKick,
    Corner,
    Throw,
    Free,
    Penalty,
}
impl Match {
    // Separate draw so checking for a stoppage doesn't consume a movement/shot roll.
    fn stoppage_roll(&self) -> f64 {
        let mut n = self.seed.wrapping_add(self.k as u32);
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        (n ^ (n >> 16)) as f64 / 4294967296.
    }
    fn stop(&mut self, kind: Restart) {
        use Restart::*;
        let t = if kind == GoalKick {
            1 - self.team
        } else {
            self.team
        };
        let edge = if self.b.y < 34. { 0. } else { 68. };
        let (spot, label, event) = match kind {
            GoalKick => (pt(self.x(t, 5.5), 34.), "Sút chệch · Phát bóng", "goalKick"),
            Corner => (
                pt(self.x(t, 105.), edge),
                "Thủ môn đẩy ra biên ngang · Phạt góc",
                "corner",
            ),
            Throw => (
                pt(self.b.x, edge),
                "Đối thủ phá ra biên · Ném biên",
                "throw",
            ),
            Free => (self.b, "Bị phạm lỗi · Đá phạt", "free"),
            Penalty => (
                pt(self.x(t, 94.), 34.),
                "Bị phạm lỗi trong vòng cấm · Phạt đền",
                "penalty",
            ),
        };
        let base = t * 11;
        let taker = match kind {
            GoalKick => base,
            Penalty => base + 9,
            Free => self.owner.unwrap(),
            _ => self.nearest(base + 1..base + 11, spot),
        };
        for j in 0..22 {
            let mut a = self.p[j].p;
            let enemy = j / 11 != t;
            let x = self.x(t, a.x);
            if j == taker {
                a = spot
            } else if kind == Penalty {
                if enemy && j % 11 == 0 {
                    a = pt(self.x(t, 105.), 34.)
                } else if x > 84. {
                    a.x = self.x(t, 84.)
                }
            } else if enemy && kind == GoalKick && x < 17. && (a.y - 34.).abs() < 20.2 {
                a.x = self.x(t, 17.)
            } else if enemy && matches!(kind, Throw | Corner | Free) {
                let radius = if kind == Throw { 2. } else { 9.15 };
                if dist(a, spot) < radius {
                    let dx = if spot.x < 52.5 { radius } else { -radius };
                    a.x = spot.x + dx;
                }
            }
            self.p[j].p = a;
            self.p[j].dx = 0.;
            self.p[j].dy = 0.;
        }
        self.take(taker);
        self.movement = None;
        self.restart = Some(kind);
        self.pause = 40;
        self.note(label, event)
    }
    fn restart_play(&mut self, kind: Restart) {
        let taker = self.owner.unwrap();
        if kind == Restart::Penalty {
            self.shoot();
            self.penalty = true;
            let f = self.flight.as_mut().unwrap();
            f.dest.y = 34. + (f.dest.y - 34.) * 0.74;
            return;
        }
        let base = self.team * 11;
        let line = self.line();
        let mut best = f64::NEG_INFINITY;
        let mut target = base;
        for i in base..base + 11 {
            if i == taker {
                continue;
            }
            let a = self.p[i].p;
            if kind == Restart::Free && self.x(self.team, a.x) > line {
                continue;
            }
            let length = dist(a, self.b);
            let ideal = match kind {
                Restart::Corner => 33.,
                Restart::GoalKick => 28.,
                _ => 12.,
            };
            let value = self.clearance(self.b, a, 0.12).min(6.)
                - (length - ideal).abs() * 0.45
                - if kind == Restart::Corner {
                    dist(a, self.goal()) * 0.55
                } else {
                    0.
                }
                - if i == base { 12. } else { 0. };
            if value > best {
                best = value;
                target = i
            }
        }
        self.pass(target);
        if kind == Restart::Throw {
            self.note(
                &format!("#{} ném biên cho #{}", taker % 11 + 1, target % 11 + 1),
                "",
            );
            self.flight.as_mut().unwrap().speed = 11.;
        }
    }

    pub fn new(seed: u32, interactive: bool, drill: Option<bool>) -> Self {
        let mut s = Self {
            seed,
            interactive,
            drill,
            next: 300,
            ..Default::default()
        };
        for i in 0..22 {
            s.p[i].v = 5.6 + s.rand();
            s.p[i].phase = s.rand() * 6.;
        }
        s
    }
    fn rand(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed as f64 / 4294967296.
    }
    fn dir(&self, t: usize) -> f64 {
        if (self.k < 13500) == (t == 0) {
            1.
        } else {
            -1.
        }
    }
    fn x(&self, t: usize, x: f64) -> f64 {
        if self.dir(t) > 0. {
            x
        } else {
            105. - x
        }
    }
    fn goal(&self) -> Point {
        pt(self.x(self.team, 105.), 34.)
    }
    fn note(&mut self, s: &str, kind: &str) {
        self.caption = format!("{} · {}", ["Lam", "San hô"][self.team], s);
        if !kind.is_empty() {
            self.events
                .push(json!({"k":self.k,"kind":kind,"caption":self.caption}))
        }
    }
    fn take(&mut self, i: usize) {
        self.delegated = false;
        self.carry = None;
        self.owner = Some(i);
        self.team = i / 11;
        self.flight = None;
        self.delay = 5 + (self.rand() * 13.) as i32;
        self.b = self.p[i].p
    }
    fn kickoff(&mut self, t: usize) {
        self.movement = None;
        self.pause = 0;
        self.restart = None;
        self.penalty = false;
        for i in 0..22 {
            let (x, y) = FORM[i % 11];
            self.p[i].p = pt(
                self.x(i / 11, (x * 0.65 - 2.).max(3.)),
                if self.dir(i / 11) > 0. { y } else { 68. - y },
            );
            self.p[i].dx = 0.;
            self.p[i].dy = 0.;
        }
        let i = t * 11 + 9;
        self.p[i].p.x = 52.5;
        self.take(i);
        self.delay = 1;
        self.note("Giao bóng", "")
    }
    fn kick(&mut self, target: Option<usize>, dest: Point, speed: f64, through: bool) {
        self.flight = Some(Flight {
            target,
            dest,
            speed,
            through,
            start: self.b,
            from: self.owner.take().unwrap(),
            wall: None,
            returning: false,
            layoff: false,
        })
    }
    fn nearest(&self, ids: std::ops::Range<usize>, point: Point) -> usize {
        ids.rev()
            .min_by(|&a, &b| dist(self.p[a].p, point).total_cmp(&dist(self.p[b].p, point)))
            .unwrap()
    }
    fn line(&self) -> f64 {
        let t = self.team;
        let mut xs: [f64; 11] = std::array::from_fn(|i| self.x(t, self.p[(1 - t) * 11 + i].p.x));
        xs.sort_by(f64::total_cmp);
        xs[9].max(52.5).max(self.x(t, self.b.x))
    }
    fn clearance(&self, a: Point, b: Point, min: f64) -> f64 {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let g = (1 - self.team) * 11;
        self.p[g..g + 11]
            .iter()
            .map(|e| {
                let u = (((e.p.x - a.x) * dx + (e.p.y - a.y) * dy)
                    / (dx * dx + dy * dy).max(0.001))
                .clamp(min, 1.);
                dist(e.p, pt(a.x + u * dx, a.y + u * dy))
            })
            .fold(f64::INFINITY, f64::min)
    }
    // Facing follows the ball when stationary, blends with running direction at speed.
    fn head(&self, i: usize) -> i16 {
        let a = self.p[i];
        let focus = if self.owner == Some(i) {
            self.carry.map_or(self.goal(), |r| r.dest)
        } else {
            self.b
        };
        let len = dist(focus, a.p).max(0.01);
        let dx = (focus.x - a.p.x) / len + a.dx / 4.;
        let dy = (focus.y - a.p.y) / len + a.dy / 4.;
        dy.atan2(dx).to_degrees().round() as i16
    }
    fn players(&mut self, press: usize) {
        for i in 0..22 {
            let mut a = self.p[i];
            let t = i / 11;
            let r = i % 11;
            let attack = t == self.team;
            let d = self.dir(t);
            let progress = self.x(t, self.b.x);
            let (base, w) = FORM[r];
            let wave = (self.k as f64 * 0.038 + a.phase).sin();
            let mut dest = pt(
                self.x(
                    t,
                    (base + 0.61 * (progress - 52.) + if attack { 8. } else { -4. } + 3. * wave)
                        .clamp(6., 99.),
                ),
                34. + d * (w - 34.) * if attack { 0.95 } else { 0.73 }
                    + (self.b.y - 34.) * if attack { 0.12 } else { 0.31 }
                    + 2. * (self.k as f64 * 0.03 + a.phase).cos(),
            );
            let mut speed = a.v;
            if let Some(f) = self.flight.filter(|f| f.target == Some(i)) {
                dest = f.dest
            } else if r == 0 {
                dest = pt(
                    self.x(t, (progress * 0.13).clamp(1.6, 11.)),
                    34. + ((self.b.y - 34.) * 0.16).clamp(-3., 3.),
                )
            } else if self.owner == Some(i) {
                if let Some(c) = self.carry {
                    dest = c.dest;
                    speed = 4.3
                } else {
                    dest = pt(
                        self.goal().x,
                        if progress > 75. {
                            34.
                        } else {
                            a.p.y + wave * 8.
                        },
                    );
                    speed = 3.65
                }
            } else if let Some(m) = self
                .movement
                .filter(|m| i == 9 || (m.marker == Some(i) && i != press))
            {
                dest = if i == 9 {
                    m.dest
                } else {
                    pt(self.p[9].p.x + self.dir(0) * 2., self.p[9].p.y)
                }
            } else if self.drill.is_some() && self.k <= 24 && self.team == 0 && i == 9 {
                dest = if self.drill == Some(true) {
                    pt(92., 21.)
                } else {
                    pt(68., 30.)
                }
            } else if self.drill.is_some()
                && self.k <= 24
                && self.team == 0
                && i == 14
                && (self.k < 10 || i != press)
            {
                speed = 4.;
                dest = pt(self.p[9].p.x + 2., self.p[9].p.y + 3.)
            } else if i == press {
                dest = self.flight.filter(|f| f.through).map_or(self.b, |f| f.dest)
            } else if !attack && r <= 5 {
                let mark = self.p[self.nearest(self.team * 11 + 6..self.team * 11 + 11, dest)].p;
                if dist(mark, dest) < 14. {
                    dest = pt(
                        0.35 * dest.x + 0.65 * (mark.x - d * 2.),
                        0.35 * dest.y + 0.65 * mark.y,
                    )
                }
            }
            let len = dist(dest, a.p).max(2.);
            a.dx += (speed * (dest.x - a.p.x) / len - a.dx).clamp(-1., 1.);
            a.dy += (speed * (dest.y - a.p.y) / len - a.dy).clamp(-1., 1.);
            a.p = pt(
                round((a.p.x + 0.2 * a.dx).clamp(0.5, 104.5)),
                round((a.p.y + 0.2 * a.dy).clamp(1., 67.)),
            );
            a.dx = round(a.dx);
            a.dy = round(a.dy);
            self.p[i] = a;
        }
    }
    fn shoot(&mut self) {
        let range = dist(self.goal(), self.b);
        self.shots[self.team] += 1;
        self.note(
            &format!(
                "#{} {}",
                self.owner.unwrap() % 11 + 1,
                if range > 25. {
                    "sút xa"
                } else {
                    "dứt điểm"
                }
            ),
            "shot",
        );
        let dest = pt(
            self.goal().x,
            34. + (self.rand() - 0.5) * (7. + range * 0.36),
        );
        self.kick(None, dest, 24., false)
    }
    fn pass(&mut self, i: usize) {
        let a = self.p[i];
        self.note(
            &format!(
                "#{} chuyền cho #{}",
                self.owner.unwrap() % 11 + 1,
                i % 11 + 1
            ),
            "",
        );
        self.kick(
            Some(i),
            pt(
                (a.p.x + a.dx * 0.45).clamp(1., 104.),
                (a.p.y + a.dy * 0.45).clamp(1., 67.),
            ),
            16.,
            false,
        )
    }
    fn step(&mut self) {
        if self
            .movement
            .is_some_and(|m| self.team != 0 || self.k > m.until || self.owner == Some(9))
        {
            self.movement = None
        }
        self.pos[self.team] += 1;
        let g = (1 - self.team) * 11;
        let press = self.nearest(
            g + 1..g + 11,
            self.flight.map_or(self.b, |f| {
                if f.through {
                    f.dest
                } else {
                    f.target.map_or(self.b, |i| self.p[i].p)
                }
            }),
        );
        self.players(press);
        let Some(i) = self.owner else {
            self.fly(g);
            return;
        };
        let a = self.p[i].p;
        self.b = pt(a.x + 0.35 * self.dir(self.team), a.y);
        let gap = dist(self.p[press].p, a);
        let range = dist(self.goal(), self.b);
        if i % 11 != 0 && gap < 1.45 && self.rand() < 0.28 {
            if self.drill.is_none() && self.stoppage_roll() < 0.09 {
                self.b = a;
                let area = self.x(self.team, a.x) >= 88.5 && (a.y - 34.).abs() <= 20.16;
                self.stop(if area {
                    Restart::Penalty
                } else {
                    Restart::Free
                });
                return;
            }
            self.take(press);
            self.note("Đoạt bóng", "");
            return;
        }
        if self.carry.is_some() {
            return;
        }
        self.delay -= 1;
        if self.delay > 0 && gap > 2.3 {
            return;
        }
        if range < 21. && (self.b.y - 34.).abs() < 15. && self.rand() < 0.19 {
            self.shoot();
            return;
        }
        let line = self.line();
        let mut best = f64::NEG_INFINITY;
        let mut target = None;
        for j in self.team * 11 + 1..self.team * 11 + 11 {
            let a = self.p[j].p;
            let l = dist(a, self.b);
            if j == i || l < 4. || self.x(self.team, a.x) > line {
                continue;
            }
            let clear = self.clearance(self.b, a, 0.15);
            let bonus = if self.drill.is_some() && self.k < 15 && i == 6 && j == 9 {
                clear.min(4.) * 2.
            } else {
                0.
            };
            let value = bonus + 0.23 * (range - dist(self.goal(), a)) - 0.32 * (l - 16.).abs()
                + clear.min(5.) * 1.6
                + self.rand() * 11.;
            if value > best {
                best = value;
                target = Some(j)
            }
        }
        if let Some(j) = target {
            self.pass(j)
        }
    }
    fn fly(&mut self, g: usize) {
        let f = self.flight.unwrap();
        for _ in 0..5 {
            let u = (f.speed * 0.04 / dist(self.b, f.dest).max(0.001)).min(1.);
            self.b.x += (f.dest.x - self.b.x) * u;
            self.b.y += (f.dest.y - self.b.y) * u;
            if let Some(i) = f.target {
                let e = self.nearest(g..g + 11, self.b);
                if dist(self.p[e].p, self.b) < 1.25 && dist(self.b, f.start) > 2. {
                    if self.drill.is_none()
                        && self.b.y.min(68. - self.b.y) < 12.
                        && self.stoppage_roll() < 0.36
                    {
                        self.stop(Restart::Throw);
                        return;
                    }
                    self.take(e);
                    self.note("Cắt đường chuyền", "");
                    return;
                }
                if dist(self.p[i].p, self.b) < 1.2 {
                    self.take(i);
                    if let Some(dest) = f.wall {
                        self.movement = None;
                        if self.x(0, self.p[9].p.x) > self.line() {
                            self.note("Giữ bóng · #10 ở thế việt vị", "")
                        } else if self.clearance(self.b, dest, 0.12) < 1.25 {
                            self.note("Giữ bóng · Đường trả bị khóa", "")
                        } else {
                            self.note(&format!("#{} trả một chạm cho #10", i + 1), "");
                            let speed = (dist(self.b, dest)
                                / (dist(self.p[9].p, dest) / self.p[9].v + 0.05))
                                .clamp(10., 19.);
                            self.kick(Some(9), dest, speed, true);
                            self.flight.as_mut().unwrap().returning = true;
                        }
                    } else if f.layoff {
                        self.delay = 5;
                        self.note(&format!("#{} băng lên đón bóng", i + 1), "");
                    } else if f.returning {
                        self.note("#10 nhận lại bóng · Bật tường thành công", "")
                    } else {
                        self.note(&format!("#{} có bóng", i % 11 + 1), "")
                    }
                    return;
                }
            } else if u == 1. {
                let penalty = std::mem::take(&mut self.penalty);
                let wide = (self.b.y - 34.).abs() > 3.66;
                if !wide
                    && self.rand()
                        < if penalty {
                            0.84
                        } else {
                            (0.32 - 0.011 * dist(self.goal(), f.start)
                                + 0.035 * (self.p[g].p.y - self.b.y).abs())
                            .clamp(0.04, 0.5)
                        }
                {
                    self.score[self.team] += 1;
                    self.note(
                        &format!(
                            "VÀO!  #{}  ·  {}–{}",
                            f.from % 11 + 1,
                            self.score[0],
                            self.score[1]
                        ),
                        "goal",
                    );
                    self.pause = 35
                } else if self.drill.is_none() && wide {
                    self.stop(Restart::GoalKick)
                } else if self.drill.is_none() && self.stoppage_roll() < 0.32 {
                    self.stop(Restart::Corner)
                } else {
                    self.take(g);
                    self.note(
                        if wide {
                            "Phát bóng sau cú sút chệch"
                        } else {
                            "Thủ môn cản phá"
                        },
                        "",
                    )
                }
                return;
            }
        }
    }
    fn lead(&self, i: usize) -> Option<Point> {
        let a = self.p[i].p;
        let d = self.dir(0);
        if i == 0 || (a.x - self.b.x) * d < -5. {
            return None;
        }
        let mut best = None;
        let mut value = f64::NEG_INFINITY;
        for dx in [6., 10., 14.] {
            for dy in [0., -4., 4.] {
                let b = pt(a.x + d * dx, a.y + dy);
                if !(2. ..=103.).contains(&b.x)
                    || !(2. ..=66.).contains(&b.y)
                    || (b.x - self.b.x) * d < 5.
                    || dist(self.b, b) > 50.
                {
                    continue;
                }
                let space = dist(self.p[self.nearest(11..22, b)].p, b);
                if space < 3. {
                    continue;
                }
                let score =
                    space.min(14.) * 0.55 + self.clearance(self.b, b, 0.1).min(6.) + dx * 0.35
                        - dy.abs() * 0.25;
                if score > value {
                    best = Some(b);
                    value = score
                }
            }
        }
        best
    }
    fn wall(&self, i: usize) -> Option<Point> {
        let me = self.p[9].p;
        let a = self.p[i].p;
        if i == 0 || !(3. ..=22.).contains(&dist(me, a)) {
            return None;
        }
        let mut best = None;
        let mut value = f64::NEG_INFINITY;
        for dx in [6., 10.] {
            for dy in [0., -5., 5.] {
                let b = pt(me.x + self.dir(0) * dx, me.y + dy);
                if !inside(b) || !(4. ..=26.).contains(&dist(a, b)) {
                    continue;
                }
                let lane = self.clearance(a, b, 0.12);
                if lane < 1.25 {
                    continue;
                }
                let score =
                    lane.min(5.) + self.clearance(me, b, 0.12).min(4.) - 0.3 * dx - 0.12 * dy.abs();
                if score > value {
                    best = Some(b);
                    value = score
                }
            }
        }
        best
    }
    fn routes(&self) -> Vec<(&'static str, Point)> {
        let me = self.p[9].p;
        [
            ("forward", 8., 0.),
            ("up", 4., -7.),
            ("down", 4., 7.),
            ("retreat", -8., 0.),
        ]
        .into_iter()
        .filter_map(|(key, dx, dy)| {
            let b = pt(
                (me.x + dx * self.dir(0)).clamp(1., 104.),
                (me.y + dy).clamp(1., 67.),
            );
            (dist(me, b) > 3. && (dy == 0. || (b.y - me.y).abs() > 2.)).then_some((key, b))
        })
        .collect()
    }
    fn decision(&mut self) -> Option<Value> {
        let i = self.owner?;
        if !self.interactive
            || self.drill.is_some()
            || self.team != 0
            || self.k >= 27000
            || self.pause > 0
        {
            return None;
        }
        let k = self.k;
        if i == 9 {
            if self.delegated
                || k % 13500 >= 13499
                || self.caption.ends_with("Giao bóng")
                || self.carry.is_some_and(|c| k < c.until)
            {
                return None;
            }
            self.movement = None;
            self.carry = None;
            let range = dist(self.b, self.goal());
            let line = self.line();
            let mut ids: Vec<_> = (0..11)
                .filter(|&j| {
                    j != 9 && self.x(0, self.p[j].p.x) <= line && dist(self.p[j].p, self.b) <= 50.
                })
                .collect();
            ids.sort_by(|&a, &b| dist(self.p[a].p, self.b).total_cmp(&dist(self.p[b].p, self.b)));
            let targets:Vec<_>=ids.iter().map(|&j|json!({"i":j,"m":dist(self.p[j].p,self.b).round(),"wall":self.wall(j),"lead":self.lead(j)})).collect();
            let mut options = Vec::new();
            for key in ["pass", "lead", "wall"] {
                for t in &targets {
                    if key == "pass" || !t[key].is_null() {
                        options.push(format!("{}{}", key, t["i"]))
                    }
                }
            }
            options.extend(self.routes().into_iter().map(|(key, _)| key.to_owned()));
            let x = self.x(0, self.b.x);
            if range <= 35. && x < 104. && ((self.b.y - 34.).abs() < 5. || 105. - x > 3.) {
                options.push("shoot".into())
            }
            options.push("auto".into());
            return Some(
                json!({"k":k,"kind":"ball","targets":targets,"range":range,"options":options,"maxShot":35}),
            );
        }
        if k < self.next || k % 13500 >= 13450 || i < 4 || self.delay < 5 {
            return None;
        }
        let me = self.p[9].p;
        let ahead = self.x(0, me.x);
        let gap = ahead - self.x(0, self.b.x);
        let marker = self.nearest(13..15, me);
        let line = self.line();
        if !(60. ..=85.).contains(&ahead)
            || !(9. ..=27.).contains(&gap)
            || dist(me, self.b) > 32.
            || dist(self.p[marker].p, me) > 12.
            || ahead > line
            || line - ahead > 12.
        {
            return None;
        }
        Some(json!({"k":k,"kind":"move","marker":marker,"passer":i,"options":["run","drop"]}))
    }
    /// Return legal actions at a pitch coordinate without advancing time.
    pub fn point_options(&self, x: f64, y: f64) -> Vec<Value> {
        let mut out = vec![];
        let Some(d) = &self.pending else { return out };
        let b = pt(x, y);
        if !inside(b) || dist(self.p[9].p, b) < 1. {
            return out;
        }
        if d["kind"] == "move" {
            return vec![json!({"type":"runTo","x":x,"y":y})];
        }
        let nearest = d["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["i"].as_u64().unwrap() as usize)
            .min_by(|&i, &j| dist(self.p[i].p, b).total_cmp(&dist(self.p[j].p, b)));
        if let Some(i) = nearest.filter(|&i| dist(self.p[i].p, b) <= 18. && dist(self.b, b) <= 50.)
        {
            out.push(json!({"type":"passTo","x":x,"y":y,"i":i}))
        }
        if dist(self.b, b) <= 22. {
            for t in d["targets"].as_array().unwrap() {
                let i = t["i"].as_u64().unwrap() as usize;
                let a = self.p[i].p;
                let ahead = (b.x - a.x) * self.dir(0);
                if i != 0
                    && (self.b.x - a.x) * self.dir(0) >= -2.
                    && (2. ..=18.).contains(&ahead)
                    && (b.y - a.y).abs() <= 6.
                {
                    out.push(json!({"type":"layTo","i":i,"x":x,"y":y}));
                }
            }
        }
        out.push(json!({"type":"carryTo","x":x,"y":y}));
        out
    }
    fn apply(&mut self, pick: &Value) -> Result<(), &'static str> {
        let d = self.pending.as_ref().ok_or("No decision")?;
        let point = if pick.is_object() {
            let b: Point = serde_json::from_value(pick.clone()).map_err(|_| "Invalid point")?;
            if !self
                .point_options(b.x, b.y)
                .iter()
                .any(|v| v["type"] == pick["type"] && v["i"] == pick["i"])
            {
                return Err("Invalid point");
            }
            Some(b)
        } else {
            if !d["options"].as_array().unwrap().contains(pick) {
                return Err("Invalid decision");
            }
            None
        };
        let key = pick.as_str().or_else(|| pick["type"].as_str()).unwrap();
        if d["kind"] == "move" {
            let marker = d["marker"].as_u64().unwrap() as usize;
            let me = self.p[9].p;
            let ahead = self.x(0, me.x);
            let dest = point.unwrap_or_else(|| {
                if key == "run" {
                    pt(
                        self.x(0, (self.line() + 8.).min(99.)),
                        (me.y + if me.y < self.p[marker].p.y { -7. } else { 7. }).clamp(10., 58.),
                    )
                } else {
                    pt(
                        self.x(0, ahead - (ahead - self.x(0, self.b.x) - 4.).min(11.)),
                        me.y + 0.36 * (self.b.y - me.y),
                    )
                }
            });
            self.movement = Some(Run {
                dest,
                marker: Some(marker),
                until: self.k + 22,
            });
            self.next = self.k + 2400;
        } else if key == "shoot" {
            self.shoot()
        } else if key == "auto" {
            self.delegated = true
        } else if key == "layTo" {
            let i = pick["i"].as_u64().unwrap() as usize;
            let dest = point.unwrap();
            let a = self.p[i];
            let eta = dist(a.p, dest) / a.v + 0.15 + (1. - a.dx * self.dir(0) / a.v) * 0.3;
            self.note(&format!("#10 nhả cho #{} băng lên", i + 1), "");
            self.kick(
                Some(i),
                dest,
                (dist(self.b, dest) / eta).clamp(3., 12.),
                true,
            );
            self.flight.as_mut().unwrap().layoff = true;
        } else if key.starts_with("lead") || key == "passTo" {
            let (i, dest, extra, label) = if let Some(b) = point {
                (
                    pick["i"].as_u64().unwrap() as usize,
                    b,
                    0.25,
                    "chuyền tới điểm hẹn",
                )
            } else {
                let i = key[4..].parse().unwrap();
                (i, self.lead(i).unwrap(), 0.35, "chọc khe")
            };
            self.note(&format!("#10 {label} cho #{}", i + 1), "");
            let speed = (dist(self.b, dest) / (dist(self.p[i].p, dest) / self.p[i].v + extra))
                .clamp(6., 19.);
            self.kick(Some(i), dest, speed, true)
        } else if let Some(id) = key.strip_prefix("pass") {
            self.pass(id.parse().unwrap())
        } else if let Some(id) = key.strip_prefix("wall") {
            let i = id.parse().unwrap();
            let dest = self.wall(i).unwrap();
            self.note(&format!("#10 bật tường với #{}", i + 1), "");
            self.kick(Some(i), self.p[i].p, 16., false);
            self.flight.as_mut().unwrap().wall = Some(dest);
            self.movement = Some(Run {
                dest,
                until: self.k + 20,
                marker: None,
            })
        } else {
            let dest =
                point.unwrap_or_else(|| self.routes().into_iter().find(|r| r.0 == key).unwrap().1);
            self.carry = Some(Run {
                dest,
                until: self.k + 10,
                marker: None,
            });
            self.note(
                if point.is_some() {
                    "#10 rê tới điểm chọn"
                } else {
                    "#10 rê bóng"
                },
                "",
            )
        }
        self.pending = None;
        self.k += 1;
        Ok(())
    }
    /// Advance to the next decision or final whistle. Invalid actions leave state untouched.
    pub fn advance(&mut self, pick: Option<&Value>) -> Result<Batch, &'static str> {
        if let Some(pick) = pick {
            self.apply(pick)?
        }
        let end = if self.drill.is_some() { 35 } else { 27000 };
        // Fixed demo roster in shirt order, (height cm, mass kg).
        let bodies = (self.k == 0).then_some([
            (190, 86),
            (174, 69),
            (186, 84),
            (192, 89),
            (179, 73),
            (182, 79),
            (172, 65),
            (181, 75),
            (168, 63),
            (178, 74),
            (184, 78),
            (194, 91),
            (177, 71),
            (189, 87),
            (183, 83),
            (173, 68),
            (185, 80),
            (176, 72),
            (170, 66),
            (175, 69),
            (188, 85),
            (180, 76),
        ]);
        let mut frames = vec![];
        while self.pending.is_none() && self.k <= end {
            if self.k == 0 && self.drill.is_some() {
                let setup = [
                    (9, 34),
                    (48, 8),
                    (39, 25),
                    (39, 43),
                    (48, 60),
                    (54, 34),
                    (62, 21),
                    (64, 46),
                    (78, 7),
                    (76, 32),
                    (78, 57),
                    (101, 34),
                    (82, 55),
                    (85, 42),
                    (80, 35),
                    (83, 11),
                    (71, 39),
                    (66, 46),
                    (58, 18),
                    (52, 56),
                    (44, 34),
                    (49, 11),
                ];
                for (a, (x, y)) in self.p.iter_mut().zip(setup) {
                    a.p = pt(x as f64, y as f64)
                }
                self.take(6);
                self.delay = 6;
                self.note("#7 có bóng", "")
            } else if self.k == 0 || self.k == 13500 {
                self.kickoff(usize::from(self.k > 0));
                if self.k > 0 {
                    self.note("Hiệp hai · Đổi sân", "half")
                }
            } else if self.pause > 0 {
                self.pause -= 1;
                if self.pause == 0 {
                    if let Some(kind) = self.restart.take() {
                        self.restart_play(kind)
                    } else {
                        self.kickoff(1 - self.team)
                    }
                }
            } else {
                self.step()
            }
            frames.push(Frame {
                head: std::array::from_fn(|i| self.head(i)),
                xy: self
                    .p
                    .iter()
                    .map(|a| a.p)
                    .chain([self.b])
                    .flat_map(|p| [p.x as f32, p.y as f32])
                    .collect(),
                score: self.score,
                shots: self.shots,
                pct: (100. * self.pos[0] as f64 / (self.pos[0] + self.pos[1]).max(1) as f64).round()
                    as usize,
                caption: self.caption.clone(),
                owner: self.owner,
                dead: if self.restart.is_some() {
                    self.pause
                } else {
                    0
                },
                reset: self.pause == 40 || self.k == 13500 || self.caption.ends_with("Giao bóng"),
            });
            self.pending = self.decision();
            if self.pending.is_none() {
                self.k += 1
            }
        }
        Ok(Batch {
            bodies,
            frames,
            events: std::mem::take(&mut self.events),
            decision: self.pending.clone(),
        })
    }
}
fn inside(p: Point) -> bool {
    (1. ..=104.).contains(&p.x) && (1. ..=67.).contains(&p.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lead_on_either_wing_direction() {
        let mut m = Match::new(42, true, None);
        for k in [0, 13500] {
            m.k = k;
            m.b = pt(m.x(0, 46.7), 31.6);
            m.p[8].p = pt(m.x(0, 47.7), 10.5);
            for (i, (x, y)) in [
                (42.5, 11.),
                (45.5, 22.),
                (44., 24.),
                (66.5, 22.5),
                (67., 39.),
            ]
            .into_iter()
            .enumerate()
            {
                m.p[11 + i].p = pt(m.x(0, x), y);
            }
            assert!((m.lead(8).unwrap().x - m.p[8].p.x) * m.dir(0) >= 6.);
        }
    }
    #[test]
    fn invalid_choice_does_not_consume_turn() {
        let mut m = Match::new(42, true, None);
        let first = m.advance(None).unwrap();
        assert_eq!(first.frames.len(), 178);
        assert!(m.advance(Some(&json!("pass9"))).is_err());
        assert!(m.point_options(f64::NAN, 10.).is_empty());
        assert_eq!(m.advance(None).unwrap().decision, first.decision);
        let dest = m.p[6].p;
        let pick = m.point_options(dest.x, dest.y).remove(0);
        assert_eq!(pick["i"], 6);
        assert!(!m.advance(Some(&pick)).unwrap().frames.is_empty());
    }
}
