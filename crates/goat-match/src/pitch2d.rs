//! Continuous 11-a-side simulation. Coordinates in metres, five ticks per second.
mod central;
mod contact;
mod corner;
mod loose;
mod legacy_hypot;
mod live_tap;
mod math;
mod moment;
pub use math::with_legacy_hypot;
mod referee;
pub mod report;
mod shot;
mod tactics;
mod wide;
pub use referee::OpponentContact;
mod substitution;
use goat_core::attrs::{AttrId, NUM_ATTRS};
use goat_core::player::PlayerView;
use report::{Incident, Record, Totals};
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
    math::hypot(a.x - b.x, a.y - b.y)
}
fn round(x: f64) -> f64 {
    (x * 10000. + 0.5).floor() / 10000.
}
#[derive(Default, Copy, Clone, Serialize, Deserialize)]
struct Player {
    p: Point,
    dx: f64,
    dy: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    acceleration: Option<Point>,
    v: f64,
    phase: f64,
    fatigue: f64,
    observation: Option<(usize, Point)>,
    runner_memory: Option<(usize, Point, usize)>,
    // Signed modifiers relative to a 50-rated player; zero preserves the legacy drill.
    skills: [f64; NUM_ATTRS],
}
const TURF_DECELERATION: f64 = 1.0;

impl Player {
    fn arrival_time(self, dest: Point) -> f64 {
        let length = dist(self.p, dest);
        if length < 0.001 {
            return 0.;
        }
        let cap = (self.v * (1. - 0.24 * self.fatigue)).max(0.1);
        let v = ((self.dx * (dest.x - self.p.x) + self.dy * (dest.y - self.p.y)) / length)
            .clamp(-cap, cap);
        let accel = 5. + 2. * self.skills[AttrId::Acceleration as usize];
        let ramp = (cap - v) / accel;
        let ramp_distance = 0.5 * (v + cap) * ramp;
        if length <= ramp_distance {
            ((v * v + 2. * accel * length).sqrt() - v) / accel
        } else {
            ramp + (length - ramp_distance) / cap
        }
    }
    fn predict_stride(self, time: f64) -> Point {
        let mut delta = pt(self.dx * time, self.dy * time);
        if let Some(acc) = self.acceleration {
            let speed = math::hypot(self.dx, self.dy);
            let change = math::hypot(acc.x, acc.y);
            if change > 0.001 {
                // Extrapolate the last acceleration briefly. Do not turn braking into a reversal.
                let mut ramp = time.min(0.4);
                let dot = self.dx * acc.x + self.dy * acc.y;
                if dot < 0. {
                    ramp = ramp.min(-dot / (change * change));
                }
                let mut vx = self.dx + acc.x * ramp;
                let mut vy = self.dy + acc.y * ramp;
                let cap = self.v.max(speed).max(0.1);
                let scale = cap / math::hypot(vx, vy).max(cap);
                vx *= scale;
                vy *= scale;
                delta = pt(
                    self.dx * ramp * 0.5 + vx * (time - ramp * 0.5),
                    self.dy * ramp * 0.5 + vy * (time - ramp * 0.5),
                );
            }
        }
        pt(
            (self.p.x + delta.x).clamp(1., 104.),
            (self.p.y + delta.y).clamp(1., 67.),
        )
    }
}
#[derive(Copy, Clone, Serialize, Deserialize)]
struct Flight {
    target: Option<usize>,
    dest: Point,
    start: Point,
    speed: f64,
    from: usize,
    through: bool,
    lofted: bool,
    curve_control: Option<Point>,
    progress: f64,
    wall: Option<Point>,
    returning: bool,
    layoff: bool,
}
impl Flight {
    fn height(self, ball: Point) -> f64 {
        if !self.lofted {
            return 0.;
        }
        let length = dist(self.start, self.dest).max(0.01);
        // Each ground impact retains 28% of vertical speed. At constant
        // horizontal speed the successive hop durations form a geometric series.
        let duration = length / self.speed;
        let mut elapsed = dist(self.start, ball) / self.speed;
        let mut hop = duration * 0.72;
        while hop > 0.04 {
            if elapsed <= hop {
                return (0.5 * 9.81 * elapsed * (hop - elapsed)).max(0.);
            }
            elapsed -= hop;
            hop *= 0.28;
        }
        0.
    }
}
#[derive(Copy, Clone, Serialize, Deserialize)]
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
    #[serde(rename = "tapState", skip_serializing_if = "Option::is_none")]
    tap_state: Option<live_tap::TapState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clock: Option<[usize; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    clock240: Option<usize>,
    #[serde(rename = "dismissedMask", skip_serializing_if = "Option::is_none")]
    dismissed_mask: Option<u32>,
    xy: Vec<f32>,
    score: [usize; 2],
    shots: [usize; 2],
    pct: usize,
    caption: String,
    owner: Option<usize>,
    reset: bool,
    dead: usize,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    goal: bool,
    head: [i16; 22],
    height: f64,
}
#[derive(Serialize)]
pub struct Batch {
    #[serde(rename = "tapAccepted", skip_serializing_if = "Option::is_none")]
    pub tap_accepted: Option<bool>,
    #[serde(rename = "endTick", skip_serializing_if = "Option::is_none")]
    pub end_tick: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    terminal: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    restart: Option<(Restart, usize)>,
    #[serde(rename = "restartState", skip_serializing_if = "Option::is_none")]
    restart_state: Option<referee::Award>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bodies: Option<[(u8, u8); 22]>,
    pub finished: bool,
    pub frames: Vec<Frame>,
    pub events: Vec<Value>,
    pub decision: Option<Value>,
}
#[derive(Default, Clone, Serialize, Deserialize)]
pub struct Match {
    // Never add a serialized default to historical checkpoints: V2 hashes their JSON bytes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    live_tap: Option<live_tap::LiveTap>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    portable_math: bool,
    bounded: bool,
    bench: substitution::Bench,
    identities: [usize; 22],
    event_cursor: u64,
    sub_tick_ms: u16,
    last_touch: Option<BallTouch>,
    established: Option<usize>,
    next_action: u64,
    pending_kick: Option<u64>,
    pending_pass_tick: Option<usize>,
    shot_motion: Option<shot::Motion>,
    loose: Option<loose::Loose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    clock_scale: Option<usize>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    mobile_rules: bool,
    // Absent in older checkpoint formats. Seeded highlights replay their
    // original lead-in before switching to live kickoff rules.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    kickoff_pass_from: Option<usize>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    dead_spans: Vec<[usize; 2]>,
    lost_ticks: [usize; 2],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    moment_spans: Vec<[usize; 3]>,
    advantage: Option<referee::Advantage>,
    offside_candidates: u32,
    press_assignment: [Option<usize>; 2],
    cover: [Option<tactics::Cover>; 2],
    line_shift: [f64; 2],
    counter_outlet: [bool; 2],
    exempt_delivery: bool,
    cautions: [u8; 22],
    dismissed: [bool; 22],
    totals: [Totals; 2],
    control_interval: Option<(usize, usize)>,
    carry_start: Option<(usize, u64, f64)>,
    records: Vec<Record>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    deliveries: Vec<(u64, report::Delivery)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    awards: Vec<referee::Award>,
    seed: u32,
    k: usize,
    p: [Player; 22],
    b: Point,
    team: usize,
    owner: Option<usize>,
    flight: Option<Flight>,
    movement: Option<Run>,
    controlled: usize,
    move_team: usize,
    training: bool,
    wide: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    central: Option<central::Phase>,
    wide_roles: Option<wide::WideRoles>,
    opening_cover: bool,
    defensive_choice: Option<bool>,
    finished: bool,
    abandoned: bool,
    defensive_prompt_at: usize,
    duel_at: usize,
    recovering_until: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    trap_line: Option<(usize, f64)>,
    carry: Option<Run>,
    delay: i32,
    pause: usize,
    restart: Option<Restart>,
    restarted_by: Option<(Restart, usize)>,
    award: Option<referee::Award>,
    retaking: bool,
    corner_plan: Option<corner::CornerPlan>,
    handling: Option<(usize, usize)>,
    penalty: bool,
    penalty_snapshot: Option<referee::PenaltySnapshot>,
    delegated: bool,
    next: usize,
    score: [usize; 2],
    shots: [usize; 2],
    pos: [usize; 2],
    caption: String,
    // A presentation edge for this tick only. Captions can outlive the
    // kickoff by several seconds. Keep checkpoint bytes unchanged.
    #[serde(skip)]
    kickoff_frame: bool,
    events: Vec<Value>,
    pending: Option<Value>,
    drill: Option<bool>,
    interactive: bool,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
struct BallTouch {
    player: usize,
    tick: usize,
    ms: u16,
    point: Point,
    kind: TouchKind,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
enum TouchKind {
    Kick,
    Control,
    Parry,
    Block,
    Deflection,
}

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
enum Restart {
    DropBall,
    Indirect,
    GoalKick,
    Corner,
    Throw,
    Free,
    Penalty,
}
#[derive(Clone, Copy)]
enum Draw {
    Control,
    Shot,
    Feint,
    Challenge,
    ShootDecision,
    PassOption,
    Keeper,
    Tackle,
    Foul,
    PassError,
    FirstTouch,
}

impl Match {
    fn draw(&mut self, purpose: Draw, slot: usize) -> f64 {
        if !self.bounded {
            return self.rand();
        }
        let mut key = (u64::from(self.seed) << 32) ^ self.k as u64;
        key ^= self.next_action.wrapping_mul(0xd6e8feb86659fd93);
        key ^= (purpose as u64) << 48 | ((slot % 11) as u64) << 56;
        key = (key ^ (key >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        key = (key ^ (key >> 27)).wrapping_mul(0x94d049bb133111eb);
        ((key ^ (key >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }
    // Separate draw so checking for a stoppage doesn't consume a movement/shot roll.
    fn stoppage_roll(&self) -> f64 {
        let mut n = self.seed.wrapping_add(self.k as u32);
        n = (n ^ (n >> 16)).wrapping_mul(0x7feb352d);
        n = (n ^ (n >> 15)).wrapping_mul(0x846ca68b);
        (n ^ (n >> 16)) as f64 / 4294967296.
    }
    fn record(
        &mut self,
        action: u64,
        team: usize,
        actor: Option<usize>,
        controller: Option<usize>,
        incident: Incident,
    ) {
        self.totals[team].count(incident);
        self.records.push(Record {
            order: self.event_cursor,
            execution: None,
            sub_tick_ms: self.sub_tick_ms,
            tick: self.k,
            action,
            team,
            actor: actor.map(|slot| self.identities[slot]),
            controller: controller.map(|slot| self.identities[slot]),
            position: [self.b.x, self.b.y],
            incident,
        });
        self.event_cursor += 1;
    }

    fn terminal(&self) -> &'static str {
        if self.abandoned {
            "abandoned"
        } else if self.finished && self.training {
            "trainingEnd"
        } else if self.finished {
            "fullTime"
        } else {
            "live"
        }
    }

    pub fn cursor_state(&self, tick: usize) -> Option<Value> {
        let _math = math::enter(self.portable_math);
        self.bounded.then(|| {
            let mut frame=self.frame();
            frame.clock=Some(self.display_clock(tick));
            frame.clock240=(!self.moment_spans.is_empty()).then(|| self.moment_clock(tick)[1]);
            json!({"endTick":tick,"finished":self.finished,"frames":[frame],"decision":self.pending,"terminal":self.terminal(),"restart":self.restart.map(|kind|(kind,self.team)),"restartState":self.award.filter(|_|self.restart.is_some()),"identities":self.identities})
        })
    }

    pub fn report_details(&self) -> Value {
        json!({"deliveries":self.deliveries,"restarts":self.awards})
    }

    /// Older preview reports predate the auxiliary delivery and restart fields.
    pub fn original_report_digest(&mut self) -> Result<String, serde_json::Error> {
        self.awards.clear();
        self.deliveries.clear();
        self.state_digest()
    }

    fn label_delivery(&mut self, delivery: report::Delivery) {
        if let Some(id) = self.pending_kick {
            self.deliveries.push((id, delivery));
        }
    }

    pub fn records(&self) -> &[Record] {
        &self.records
    }
    pub fn is_report_ready(&self) -> bool {
        self.bounded && self.finished && !self.abandoned && !self.training && self.drill.is_none()
    }
    pub fn scoreboard(&self) -> [usize; 2] {
        self.score
    }
    pub fn abandoned(&self) -> bool {
        self.abandoned
    }
    pub fn first_half_ticks(&self) -> usize {
        self.half_end()
    }
    pub fn totals(&self) -> &[Totals; 2] {
        &self.totals
    }

    fn change_credit(&mut self, credit: Option<usize>) {
        if !self.bounded || self.control_interval.map(|v| v.0) == credit {
            return;
        }
        if let Some((team, start)) = self.control_interval {
            let ticks = (self.k - start) as u32;
            if ticks > 0 {
                self.record(0, team, None, None, Incident::Possession { ticks });
            }
        }
        self.control_interval = credit.map(|team| (team, self.k));
    }

    fn track_carry(&mut self, before: Option<Point>) {
        if let (true, Some(i), Some(before)) = (self.bounded, self.owner, before) {
            let length = dist(before, self.p[i].p);
            if length > 0. {
                if self.carry_start.is_none() {
                    self.next_action += 1;
                    self.record(
                        self.next_action,
                        self.team,
                        Some(i),
                        Some(i),
                        Incident::CarryStarted,
                    );
                    self.carry_start = Some((i, self.next_action, 0.));
                }
                self.carry_start.as_mut().unwrap().2 += length;
            }
        }
    }

    fn close_carry(&mut self) {
        if let Some((i, action, distance)) = self.carry_start.take() {
            self.record(
                action,
                i / 11,
                Some(i),
                self.owner,
                Incident::CarryEnded {
                    centimetres: (100. * distance).round() as u32,
                },
            );
        }
    }

    fn resolve_kick(&mut self, controller: Option<usize>) {
        if let (Some(action), Some(f)) = (self.pending_kick.take(), self.flight) {
            let incident = if f.target.is_some()
                && controller.is_some_and(|i| i != f.from && i / 11 == f.from / 11)
            {
                Incident::PassCompleted
            } else {
                Incident::ActionEnded
            };
            if let Some(start) = self.pending_pass_tick.take() {
                if incident == Incident::PassCompleted {
                    self.record(
                        action,
                        f.from / 11,
                        Some(f.from),
                        controller,
                        Incident::Possession {
                            ticks: (self.k - start) as u32,
                        },
                    );
                }
            }
            self.record(action, f.from / 11, Some(f.from), controller, incident);
        }
    }

    fn confirm_foul(&mut self, offender: usize, reckless: bool) {
        if !self.bounded {
            return;
        }
        self.next_action += 1;
        let action = self.next_action;
        self.record(
            action,
            offender / 11,
            Some(offender),
            self.owner,
            Incident::FoulConfirmed,
        );
        if reckless {
            self.cautions[offender] += 1;
            self.record(
                action,
                offender / 11,
                Some(offender),
                self.owner,
                Incident::Caution,
            );
            if self.cautions[offender] >= 2 {
                self.dismiss(offender, action);
            }
        }
    }

    fn dismiss(&mut self, offender: usize, action: u64) {
        self.dismissed[offender] = true;
        self.record(
            action,
            offender / 11,
            Some(offender),
            self.owner,
            Incident::Dismissal,
        );
        let base = offender / 11 * 11;
        if (base..base + 11).filter(|&i| self.active(i)).count() < 7 {
            self.finished = true;
            self.abandoned = true;
            self.change_credit(None);
        }
    }

    fn restart_pause_ticks(&self) -> usize {
        if self.mobile_rules {
            4
        } else {
            40
        }
    }

    fn goal_pause_ticks(&self) -> usize {
        if self.mobile_rules {
            8
        } else {
            35
        }
    }

    fn stop(&mut self, kind: Restart) {
        self.trap_line = None;
        self.begin_window();
        self.restarted_by = None;
        self.handling = None;
        self.penalty_snapshot = None;
        if self.bounded && !self.retaking && kind == Restart::Corner {
            self.next_action += 1;
            self.record(
                self.next_action,
                self.team,
                None,
                None,
                Incident::CornerAwarded,
            );
        }
        if self.bounded && !self.retaking && kind == Restart::Penalty {
            self.record(
                self.next_action,
                self.team,
                self.owner,
                None,
                Incident::PenaltyAwarded,
            );
        }
        self.change_credit(None);
        self.close_carry();
        self.resolve_kick(None);
        use Restart::*;
        if self.wide {
            self.finished = true;
            self.note(
                match kind {
                    GoalKick => "Sút chệch",
                    Corner => "Bóng ra biên ngang",
                    Throw => "Phá bóng ra biên",
                    DropBall => "Thả bóng",
                    Indirect => "Việt vị",
                    Free | Penalty => "Phạm lỗi",
                },
                "",
            );
            return;
        }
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
            DropBall => (self.b, "Thả bóng", "dropBall"),
            Indirect => (self.b, "Việt vị · Phạt gián tiếp", "offside"),
            Free => (self.b, "Bị phạm lỗi · Đá phạt", "free"),
            Penalty => (
                pt(self.x(t, 94.), 34.),
                "Bị phạm lỗi trong vòng cấm · Phạt đền",
                "penalty",
            ),
        };
        let base = t * 11;
        let taker = match kind {
            GoalKick => self.goalkeeper(t),
            Penalty => self.preferred_taker(t, 9, spot),
            DropBall if self.x(t, spot.x) <= 16.5 && (spot.y - 34.).abs() <= 20.16 => {
                self.goalkeeper(t)
            }
            DropBall | Indirect => self.nearest(base..base + 11, spot),
            Free => self
                .owner
                .filter(|&i| i / 11 == t && self.active(i))
                .unwrap_or_else(|| self.nearest(base..base + 11, spot)),
            _ => self.nearest(base + 1..base + 11, spot),
        };
        if self.bounded && !self.retaking {
            self.award = Some(referee::Award {
                id: self.event_cursor,
                kind,
                team: t,
                spot,
                taker,
                tick: self.k,
            });
            self.awards.push(referee::Award {
                taker: self.identities[taker],
                ..self.award.unwrap()
            });
        }
        for j in 0..22 {
            let mut a = self.p[j].p;
            let enemy = j / 11 != t;
            let x = self.x(t, a.x);
            if j == taker {
                a = spot
            } else if kind == Penalty {
                if enemy && j == self.goalkeeper(1 - t) {
                    a = pt(self.x(t, 105.), 34.)
                } else if x > 84. {
                    a.x = self.x(t, 84.)
                }
            } else if kind == DropBall && dist(a, spot) < 4. {
                a.x = (spot.x + if spot.x < 52.5 { 4. } else { -4. }).clamp(0., 105.);
            } else if enemy && kind == GoalKick && x < 17. && (a.y - 34.).abs() < 20.2 {
                a.x = self.x(t, 17.)
            } else if enemy && matches!(kind, Throw | Corner | Free | Indirect) {
                let radius = if kind == Throw { 2. } else { 9.15 };
                if dist(a, spot) < radius {
                    let dx = if spot.x < 52.5 { radius } else { -radius };
                    a.x = spot.x + dx;
                }
            }
            self.p[j].p = a;
            self.p[j].dx = 0.;
            self.p[j].dy = 0.;
            self.p[j].acceleration = None;
        }
        let last = self.last_touch;
        self.take(taker);
        self.last_touch = last;
        self.established = None;
        self.corner_plan = (self.bounded && !self.wide && kind == Restart::Corner)
            .then(|| self.corner_plan(taker));
        self.movement = None;
        self.restart = Some(kind);
        self.pause = self.restart_pause_ticks();
        self.note(label, event)
    }
    fn restart_play(&mut self, kind: Restart) {
        let taker = self.owner.unwrap();
        if self.bounded {
            self.restarted_by = Some((kind, taker));
        }
        if kind == Restart::Corner && self.counter_outlet[self.team] && self.corner_plan.is_some() {
            self.restart = Some(kind);
            self.play_short_corner().expect("corner assignments exist");
            return;
        }
        self.corner_plan = None;
        if kind == Restart::DropBall {
            self.delay = 1;
            return;
        }
        if kind == Restart::Penalty {
            if self.bounded {
                self.penalty_snapshot = Some(self.penalty_snapshot(taker));
                self.record(
                    self.next_action + 1,
                    self.team,
                    self.owner,
                    None,
                    Incident::PenaltyKick,
                );
            }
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
            if i == taker || !self.active(i) {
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
        self.exempt_delivery = matches!(kind, Restart::Throw | Restart::GoalKick | Restart::Corner);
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
            controlled: 9,
            ..Default::default()
        };
        for i in 0..22 {
            s.p[i].v = 5.6 + s.rand();
            s.p[i].phase = s.rand() * 6.;
        }
        s
    }
    pub fn can_continue_training(&self) -> bool {
        self.training && !self.finished && self.pending.is_none()
    }

    pub fn enable_training(&mut self) {
        self.training = true;
    }

    pub fn enable_wide_training(&mut self, defend: bool, opening_cover: bool) -> usize {
        self.training = true;
        self.wide = true;
        self.opening_cover = opening_cover;
        self.controlled = if defend { 14 } else { 8 };
        self.next = 0;
        self.controlled
    }

    fn goalkeeper(&self, team: usize) -> usize {
        let base = team * 11;
        if !self.dismissed[base] {
            return base;
        }
        (base + 1..base + 11)
            .find(|&slot| !self.dismissed[slot])
            .expect("minimum seven active players")
    }

    fn preferred_taker(&self, team: usize, role: usize, spot: Point) -> usize {
        let base = team * 11;
        let preferred = base + role;
        if !self.dismissed[preferred] {
            return preferred;
        }
        let keeper = self.goalkeeper(team);
        (base..base + 11)
            .filter(|&slot| self.active(slot) && slot != keeper)
            .min_by(|&a, &b| dist(self.p[a].p, spot).total_cmp(&dist(self.p[b].p, spot)))
            .unwrap()
    }

    fn active(&self, i: usize) -> bool {
        let r = self.wide_roles();
        !self.dismissed[i]
            && (!self.wide || [r.carrier, r.support, r.runner, r.press, r.cover, 11].contains(&i))
    }

    fn start_training(&mut self) {
        if self.wide {
            for a in &mut self.p {
                a.p = pt(-200., -200.);
            }
            for (i, x, y) in [
                (8, 76., 9.),
                (6, 74., 16.),
                (9, 82., 27.),
                (14, 83., 13.),
                (13, 87., 24.),
                (11, 102., 34.),
            ] {
                self.p[i].p = pt(x, y);
            }
            if self.bounded {
                let defend = self.controlled == 14;
                self.assign_wide_roles(8, [6, 9], [13, 14]);
                self.controlled = if defend {
                    self.wide_roles().press
                } else {
                    self.wide_roles().carrier
                };
            }
            self.take(8);
            self.delay = 8;
            self.note("3 đánh 2 ở biên", "");
            return;
        }
        for i in 0..22 {
            let (x, y) = FORM[i % 11];
            self.p[i].p = if i < 11 {
                pt(x, y)
            } else {
                pt(105. - x, 68. - y)
            };
        }
        let owner = if self.controlled == 2 {
            self.p[20].p = pt(self.p[2].p.x + 2., self.p[2].p.y);
            20
        } else {
            self.controlled
        };
        self.take(owner);
        self.note("Bắt đầu bài tập", "");
    }

    pub fn set_controlled_outfielder(&mut self, slot: usize) -> Result<(), &'static str> {
        if !(1..11).contains(&slot) {
            return Err("Invalid outfield slot");
        }
        self.controlled = slot;
        Ok(())
    }

    pub fn set_player(&mut self, slot: usize, view: &PlayerView) {
        let a = &mut self.p[slot];
        a.skills = view
            .current
            .map(|v| (v.to_int().clamp(1, 99) as f64 - 50.) / 49.);
        a.v = 6.1 + 1.6 * a.skills[AttrId::SprintSpeed as usize];
    }

    fn rand(&mut self) -> f64 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        self.seed as f64 / 4294967296.
    }
    pub fn enable_short_clock(&mut self) {
        self.clock_scale = Some(30);
    }
    pub fn clock_scale(&self) -> usize {
        self.clock_scale.unwrap_or(1)
    }
    fn regulation_half(&self) -> usize {
        13500 / self.clock_scale()
    }
    pub fn enable_mobile_rules(&mut self) {
        self.mobile_rules = true;
    }
    /// Start new friendlies at tick zero. A saved scenario can opt in later.
    pub fn enable_kickoff_pass(&mut self, from_tick: usize) {
        self.kickoff_pass_from = Some(from_tick);
    }
    pub fn dead_spans(&self) -> &[[usize; 2]] {
        &self.dead_spans
    }
    fn display_clock(&self, tick: usize) -> [usize; 2] {
        if !self.moment_spans.is_empty() {
            let [period, units] = self.moment_clock(tick);
            return [period, units / 48];
        }
        if self.mobile_rules {
            let second = !self.training && tick >= self.half_end();
            let base = if second { self.half_end() } else { 0 };
            let dead: usize = self
                .dead_spans
                .iter()
                .map(|&[first, last]| last.min(tick).saturating_sub(first.max(base + 1) - 1))
                .sum();
            return [
                if second { 2 } else { 1 },
                (tick - base - dead) * self.clock_scale(),
            ];
        }
        if self.training || tick < self.half_end() {
            [1, tick * self.clock_scale()]
        } else {
            [2, (tick - self.half_end()) * self.clock_scale()]
        }
    }
    fn half_end(&self) -> usize {
        self.regulation_half() + self.lost_ticks[0] + self.moment_extension(0)
    }
    fn end_tick(&self) -> usize {
        if self.drill.is_some() {
            35
        } else {
            self.half_end() + self.regulation_half() + self.lost_ticks[1] + self.moment_extension(1)
        }
    }

    fn dir(&self, t: usize) -> f64 {
        if (self.training || self.k < self.half_end()) == (t == 0) {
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
            let mut event = json!({"k":self.k,"kind":kind,"caption":self.caption});
            if self.bounded {
                event["order"] = self.event_cursor.into();
                self.event_cursor += 1;
            }
            self.events.push(event);
        }
    }
    fn touch(&mut self, slot: usize, kind: TouchKind) {
        if self.bounded {
            if self.restarted_by.is_some_and(|(_, kicker)| kicker != slot) {
                self.restarted_by = None;
            }
            self.last_touch = Some(BallTouch {
                player: self.identities[slot],
                tick: self.k,
                ms: self.sub_tick_ms,
                point: self.b,
                kind,
            });
        }
    }
    fn take(&mut self, i: usize) {
        if let Some((kind, taker)) = self.restarted_by.take() {
            if taker == i && kind != Restart::DropBall && self.flight.is_some() {
                self.team = 1 - i / 11;
                self.stop(Restart::Indirect);
                return;
            }
        }
        self.handling = None;
        self.loose = None;
        self.shot_motion = None;
        self.close_carry();
        self.resolve_kick(Some(i));
        self.delegated = false;
        self.carry = None;
        self.owner = Some(i);
        self.established = Some(self.identities[i]);
        self.touch(i, TouchKind::Control);
        if self.team != i / 11 {
            self.trap_line = None;
        }
        self.team = i / 11;
        self.flight = None;
        self.delay = 5 + (self.draw(Draw::Control, i) * 13.) as i32;
        self.b = self.p[i].p
    }
    fn kickoff(&mut self, t: usize) {
        self.kickoff_frame = true;
        self.trap_line = None;
        if self.bounded && self.k > 0 && self.k != self.half_end() {
            self.record(0, t, None, None, Incident::KickOff);
        }
        self.movement = None;
        self.pause = 0;
        self.restart = None;
        self.restarted_by = None;
        self.penalty = false;
        for i in 0..22 {
            let (x, y) = FORM[i % 11];
            self.p[i].p = pt(
                self.x(i / 11, (x * 0.65 - 2.).max(3.)),
                if self.dir(i / 11) > 0. { y } else { 68. - y },
            );
            self.p[i].dx = 0.;
            self.p[i].dy = 0.;
            self.p[i].acceleration = None;
        }
        let centre = pt(52.5, 34.);
        let i = self.preferred_taker(t, 9, centre);
        let pass_back = self.kickoff_pass_from.is_some_and(|start| self.k >= start);
        if pass_back {
            // The replacement taker may normally play on the wing.
            self.p[i].p = centre;
        } else {
            self.p[i].p.x = centre.x;
        }
        self.take(i);
        self.delay = 1;
        self.note("Giao bóng", "");
        if pass_back {
            // Offer a short diagonal outlet in our own half. Release the ball
            // at the centre spot, before the normal carrier AI can move it.
            let keeper = self.goalkeeper(t);
            let receiver = [7, 6, 5]
                .into_iter()
                .chain(1..11)
                .map(|role| t * 11 + role)
                .find(|&slot| slot != i && slot != keeper && self.active(slot))
                .expect("minimum seven active players");
            let side = if FORM[receiver % 11].1 < 34. { -4. } else { 4. };
            let dest = pt(self.x(t, centre.x - 11.), centre.y + self.dir(t) * side);
            self.p[receiver].p = dest;
            self.kick(Some(receiver), dest, 13., false);
        }
    }
    fn kick(&mut self, target: Option<usize>, mut dest: Point, speed: f64, through: bool) {
        self.touch(self.owner.unwrap(), TouchKind::Kick);
        let intended = dest;
        self.close_carry();
        let line = self.line();
        if self.bounded || self.mobile_rules {
            self.offside_candidates = 0;
            if !self.exempt_delivery
                && (self.bounded || self.trap_line.is_some_and(|(until, _)| self.k < until))
            {
                for slot in self.team * 11..self.team * 11 + 11 {
                    if self.active(slot) && self.x(self.team, self.p[slot].p.x) > line {
                        self.offside_candidates |= 1 << slot;
                    }
                }
            }
            self.exempt_delivery = false;
        }
        if self.bounded {
            self.change_credit(None);
            self.pending_pass_tick = target.map(|_| self.k);
            let i = self.owner.unwrap();
            let opp = (1 - self.team) * 11;
            let pressure = dist(self.b, self.p[self.nearest(opp..opp + 11, self.b)].p);
            if target.is_some() {
                let a = self.p[i];
                let length = dist(self.b, dest);
                let skill = a.skills[if length > 25. {
                    AttrId::LongPassing
                } else {
                    AttrId::ShortPassing
                } as usize];
                let aim = pt(dest.x - self.b.x, dest.y - self.b.y);
                let facing = (self.head(i) as f64).to_radians();
                let alignment = (aim.x * math::cos(facing) + aim.y * math::sin(facing)) / length.max(0.001);
                let spread = (0.06 * length + 0.15)
                    * (1. - 0.55 * skill)
                    * (1. + 0.4 * a.fatigue + 0.3 * (1. - alignment) + 1. / pressure.max(0.8));
                let offset = (self.draw(Draw::PassError, i) - 0.5) * spread;
                dest.x -= aim.y / length.max(0.001) * offset;
                dest.y += aim.x / length.max(0.001) * offset;
            }
            self.next_action += 1;
            self.pending_kick = Some(self.next_action);
            self.record(
                self.next_action,
                self.team,
                self.owner,
                None,
                if target.is_some() {
                    Incident::PassPlayed
                } else {
                    Incident::ShotTaken
                },
            );
            let evidence = report::Execution {
                intended: [intended.x, intended.y],
                destination: [dest.x, dest.y],
                receiver: target.map(|slot| self.identities[slot]),
                opponent_distance: pressure,
                defensive_line: line,
                direction: self.dir(self.team),
                fatigue: self.p[i].fatigue,
            };
            self.records.last_mut().unwrap().execution = Some(evidence);
        }
        let passer = self.p[self.owner.unwrap()];
        let pass_skill = if dist(self.b, dest) > 25. {
            AttrId::LongPassing
        } else {
            AttrId::ShortPassing
        };
        let speed = if target.is_some() {
            speed * (1. + 0.2 * passer.skills[pass_skill as usize])
        } else {
            speed
        };
        if self.bounded && target.is_none() {
            self.shot_motion = Some(shot::Motion::launch(
                self.b,
                dest,
                speed,
                self.owner.unwrap(),
                3.,
            ));
        }
        self.flight = Some(Flight {
            target,
            dest,
            speed,
            through,
            lofted: false,
            curve_control: None,
            progress: 0.,
            start: self.b,
            from: self.owner.take().unwrap(),
            wall: None,
            returning: false,
            layoff: false,
        })
    }
    fn nearest(&self, ids: std::ops::Range<usize>, point: Point) -> usize {
        ids.rev()
            .filter(|&i| self.active(i))
            .min_by(|&a, &b| dist(self.p[a].p, point).total_cmp(&dist(self.p[b].p, point)))
            .unwrap()
    }
    fn line(&self) -> f64 {
        let t = self.team;
        let mut xs: [f64; 11] = std::array::from_fn(|i| {
            let slot = (1 - t) * 11 + i;
            if self.dismissed[slot] {
                f64::NEG_INFINITY
            } else {
                self.x(t, self.p[slot].p.x)
            }
        });
        xs.sort_by(f64::total_cmp);
        xs[9].max(52.5).max(self.x(t, self.b.x))
    }
    fn clearance(&self, a: Point, b: Point, min: f64) -> f64 {
        let dx = b.x - a.x;
        let dy = b.y - a.y;
        let g = (1 - self.team) * 11;
        (g..g + 11)
            .filter(|&i| !self.dismissed[i])
            .map(|i| {
                let e = self.p[i];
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
        math::atan2(dy, dx).to_degrees().round() as i16
    }
    // Four covering lanes slide together. Only the designated presser leaves the block.
    pub fn set_tactics(&mut self, team: usize, line_shift: f64, counter_outlet: bool) {
        self.line_shift[team] = line_shift.clamp(-10., 10.);
        self.counter_outlet[team] = counter_outlet;
    }

    fn back_line_target(&self, defender: usize) -> Point {
        let team = defender / 11;
        let progress = self.x(team, self.b.x);
        let depth = (0.54 * progress - 2. + self.line_shift[team])
            .min(progress - 4.)
            .clamp(3., 48.);
        let spread = (0.48 + progress * 0.003).min(0.78);
        let center = 34. + (self.b.y - 34.) * 0.30;
        let lane = center + self.dir(team) * (FORM[defender % 11].1 - 34.) * spread;
        let anchor = pt(self.x(team, depth), lane);
        let opponent = (1 - team) * 11;
        let skills = &self.p[defender].skills;
        let marking = skills[AttrId::Marking as usize];
        let reading = skills[AttrId::Interceptions as usize];
        let reactions = skills[AttrId::Reactions as usize];
        let runner = self.p[self.nearest(opponent + 1..opponent + 11, anchor)];
        if dist(anchor, runner.p) > 14. + 4. * reading {
            return anchor;
        }
        // Track the runner goal-side, without dragging both centre backs into one lane.
        let anticipation = 0.35 * (1. + reactions);
        let threat = pt(
            runner.p.x + runner.dx * anticipation,
            runner.p.y + runner.dy * anticipation,
        );
        let cover = (self.x(team, threat.x) - 2.).clamp((depth - 4.).max(1.), depth + 2.);
        pt(
            self.x(team, cover),
            lane + ((threat.y - lane) * (0.6 + 0.22 * marking)).clamp(-3., 3.),
        )
    }

    fn wide_defensive_target(&self, cover: bool) -> Point {
        if cover {
            pt(
                (self.b.x + 7.).min(103.),
                self.b.y + (34. - self.b.y) * 0.40,
            )
        } else {
            self.b
        }
    }

    fn arrival(&self, slot: usize, target: Point) -> f64 {
        let a = self.p[slot];
        let (seen, point) = a.observation.unwrap_or((self.k, target));
        let age = self.k.saturating_sub(seen) as f64 * 0.2;
        let dest = if age > 0. { point } else { target };
        let length = dist(a.p, dest).max(0.1);
        let projected = (a.dx * (dest.x - a.p.x) + a.dy * (dest.y - a.p.y)) / length;
        length / (a.v * (1. - 0.25 * a.fatigue)).max(1.) - 0.10 * projected + age.min(4.) * 0.25
    }

    fn assign_press(&mut self, team: usize, target: Point) -> usize {
        let slots = team * 11 + 1..team * 11 + 11;
        let keeper = self.goalkeeper(team);
        let available = |i| self.active(i) && i != keeper && self.available_for_press(i);
        let best = slots
            .filter(|&i| available(i))
            .min_by(|&a, &b| self.arrival(a, target).total_cmp(&self.arrival(b, target)))
            .unwrap();
        let chosen = self.press_assignment[team]
            .filter(|&old| {
                available(old) && self.arrival(old, target) < self.arrival(best, target) + 0.3
            })
            .unwrap_or(best);
        let chosen = self.live_presser(chosen, target);
        self.press_assignment[team] = Some(chosen);
        chosen
    }

    fn players(&mut self, press: usize) {
        self.move_in_order(press, 0..22);
    }

    fn move_in_order(&mut self, press: usize, slots: impl Iterator<Item = usize>) {
        let mut staged = self.p;
        for i in slots {
            if !self.active(i) {
                continue;
            }
            let mut a = self.p[i];
            let t = i / 11;
            let r = i % 11;
            let attack = t == self.team;
            let d = self.dir(t);
            let progress = self.x(t, self.b.x);
            let (base, w) = FORM[r];
            let wave = math::sin(self.k as f64 * 0.038 + a.phase);
            let mut dest = pt(
                self.x(
                    t,
                    (base + 0.61 * (progress - 52.) + if attack { 8. } else { -4. } + 3. * wave)
                        .clamp(6., 99.),
                ),
                34. + d * (w - 34.) * if attack { 0.95 } else { 0.73 }
                    + (self.b.y - 34.) * if attack { 0.12 } else { 0.31 }
                    + 2. * math::cos(self.k as f64 * 0.03 + a.phase),
            );
            if self.counter_outlet[t] && r == 10 && !attack {
                dest.x = self.x(t, (progress + 20.).clamp(45., 88.));
            }
            if attack && r != 0 {
                dest.x =
                    (dest.x + d * 3. * a.skills[AttrId::AttPositioning as usize]).clamp(1., 104.);
            }
            if self.bounded && self.sees(i, self.b) {
                a.observation = Some((self.k, self.b));
            }
            let mut speed = a.v;
            if self.loose.is_some()
                && (i == press || i == self.nearest(self.team * 11..self.team * 11 + 11, self.b))
            {
                dest = self.b;
            } else if let Some(f) = self.flight.filter(|f| f.target == Some(i)) {
                dest = f.dest
            } else if i == self.goalkeeper(t) {
                dest = pt(
                    self.x(t, (progress * 0.13).clamp(1.6, 11.)),
                    34. + ((self.b.y - 34.) * 0.16).clamp(-3., 3.),
                )
            } else if self.owner == Some(i) {
                if let Some(c) = self.carry {
                    dest = c.dest;
                    speed = 4.3 + a.skills[AttrId::CloseControl as usize]
                } else {
                    dest = pt(
                        self.goal().x,
                        if progress > 75. {
                            34.
                        } else {
                            a.p.y + wave * 8.
                        },
                    );
                    speed = 3.65 + a.skills[AttrId::CloseControl as usize]
                }
            } else if let Some(m) = self
                .movement
                .filter(|m| i == self.controlled || (m.marker == Some(i) && i != press))
            {
                dest =
                    if self.wide && i == self.wide_roles().press && self.defensive_choice.is_some()
                    {
                        self.wide_defensive_target(self.defensive_choice.unwrap())
                    } else if i == self.controlled {
                        m.dest
                    } else {
                        pt(
                            self.p[self.controlled].p.x + self.dir(0) * 2.,
                            self.p[self.controlled].p.y,
                        )
                    }
            } else if self.drill.is_some() && self.k <= 24 && self.team == 0 && i == self.controlled
            {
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
                dest = pt(
                    self.p[self.controlled].p.x + 2.,
                    self.p[self.controlled].p.y + 3.,
                )
            } else if self
                .carry
                .is_some_and(|c| c.marker == Some(i) && self.k + 4 < c.until)
            {
                // Step towards the feinted side before recovering to chase the carrier.
                let run = self.carry.unwrap();
                dest = pt(a.p.x, a.p.y + (self.b.y - run.dest.y).signum() * 2.);
            } else if self.wide
                && i == self.wide_roles().press
                && self.controlled == self.wide_roles().carrier
                && self.k <= 22
            {
                dest = self.wide_defensive_target(self.opening_cover);
            } else if self.wide && attack {
                let roles = self.wide_roles();
                let support =
                    i == roles.support || (self.owner == Some(roles.support) && i == roles.carrier);
                let reading = a.skills[AttrId::AttPositioning as usize];
                dest = if support {
                    pt(
                        self.b.x - 3. + reading,
                        if i == roles.carrier {
                            7.
                        } else {
                            (self.b.y + 9.).min(27.)
                        },
                    )
                } else {
                    let gap = (self.p[roles.press].p.y + self.p[roles.cover].p.y) * 0.5;
                    pt(
                        (self.b.x + 12. + 3. * reading).min(self.line()),
                        if self.b.x > 88. { 30. } else { gap },
                    )
                };
            } else if self.wide && i != press {
                let roles = self.wide_roles();
                let runner = [roles.support, roles.carrier, roles.runner]
                    .into_iter()
                    .filter(|&j| self.owner != Some(j))
                    .min_by(|&j, &k| {
                        dist(self.p[j].p, self.goal()).total_cmp(&dist(self.p[k].p, self.goal()))
                    })
                    .unwrap();
                let runner = self.p[runner];
                let mark = 0.5 + 0.2 * a.skills[AttrId::Marking as usize];
                let horizon = 0.5 + 0.3 * a.skills[AttrId::Reactions as usize];
                let screen = pt(self.b.x + 6., self.b.y + (34. - self.b.y) * 0.45);
                dest = pt(
                    screen.x * (1. - mark) + (runner.p.x + 2. + runner.dx * horizon) * mark,
                    screen.y * (1. - mark) + (runner.p.y + runner.dy * horizon) * mark,
                );
            } else if i == press {
                dest = self.flight.filter(|f| f.through).map_or(self.b, |f| f.dest)
            } else if !attack && r <= 4 && self.drill.is_none() {
                dest = self.back_line_target(i);
            } else if !attack && r <= 5 {
                let mark = self.p[self.nearest(self.team * 11 + 6..self.team * 11 + 11, dest)].p;
                if dist(mark, dest) < 14. {
                    dest = pt(
                        0.35 * dest.x + 0.65 * (mark.x - d * 2.),
                        0.35 * dest.y + 0.65 * mark.y,
                    )
                }
            }
            if i == self.controlled && self.k < self.recovering_until {
                speed *= 0.3;
            }
            if self.bounded {
                if !attack && !self.wide && self.movement.filter(|_| i == self.controlled).is_none()
                {
                    if let Some(role) =
                        self.cover[t].filter(|role| role.defender == i && role.defender != press)
                    {
                        let runner = self.p[role.receiver];
                        if self.sees(i, runner.p) {
                            a.runner_memory = Some((role.receiver, runner.p, self.k));
                            dest = role.point;
                        } else if let Some((id, last, seen)) = a.runner_memory {
                            if id == role.receiver && self.k.saturating_sub(seen) <= 15 {
                                dest = pt(
                                    0.4 * self.b.x + 0.6 * last.x,
                                    0.4 * self.b.y + 0.6 * last.y,
                                );
                            }
                        }
                    }
                }
                if i == press && !attack && !self.wide {
                    if let Some((_, seen)) = a.observation {
                        dest = seen;
                        let progress = self.x(t, seen.x);
                        if self.counter_outlet[t] && progress > 56. && dist(a.p, seen) > 5. {
                            dest.x = self.x(t, 54.);
                            dest.y = 34. + 0.6 * (seen.y - 34.);
                        }
                    }
                }
                let intensity = math::hypot(a.dx, a.dy) / a.v.max(1.);
                let delta = if intensity > 0.82 {
                    0.00038 * (1. - 0.4 * a.skills[AttrId::Stamina as usize])
                } else {
                    -0.00018
                };
                a.fatigue = (a.fatigue + delta).clamp(0., 1.);
                speed *= 1. - 0.24 * a.fatigue;
            }
            if self.mobile_rules && i == self.controlled {
                if let Some(run) = self.movement {
                    dest = run.dest;
                }
            }
            if !attack
                && t == self.controlled / 11
                && (1..=4).contains(&r)
                && i != self.goalkeeper(t)
            {
                if let Some((until, line)) = self.trap_line {
                    if self.k < until {
                        dest = pt(line, a.p.y);
                    }
                }
            }
            let len = dist(dest, a.p).max(2.);
            let accel = 1. + 0.4 * a.skills[AttrId::Acceleration as usize];
            let previous = (a.dx, a.dy);
            a.dx += (speed * (dest.x - a.p.x) / len - a.dx).clamp(-accel, accel);
            a.dy += (speed * (dest.y - a.p.y) / len - a.dy).clamp(-accel, accel);
            if self.mobile_rules {
                a.acceleration = Some(pt((a.dx - previous.0) / 0.2, (a.dy - previous.1) / 0.2));
            }
            a.p = pt(
                round((a.p.x + 0.2 * a.dx).clamp(0.5, 104.5)),
                round((a.p.y + 0.2 * a.dy).clamp(1., 67.)),
            );
            a.dx = round(a.dx);
            a.dy = round(a.dy);
            if self.bounded {
                staged[i] = a;
            } else {
                self.p[i] = a;
            }
        }
        if self.bounded {
            self.p = staged;
        }
    }
    fn shoot(&mut self) {
        self.shoot_with_sample(None);
    }

    fn shoot_with_sample(&mut self, sample: Option<f64>) {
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
        let skill = if range > 25. {
            AttrId::LongShots
        } else {
            AttrId::Finishing
        };
        let spread =
            (7. + range * 0.36) * (1. - 0.35 * self.p[self.owner.unwrap()].skills[skill as usize]);
        let spread = if self.bounded {
            let i = self.owner.unwrap();
            let p = self.p[i];
            let base = (1 - self.team) * 11;
            let pressure = dist(self.b, self.p[self.nearest(base..base + 11, self.b)].p);
            let heading = (self.head(i) as f64).to_radians();
            let goal = self.goal();
            let aligned = ((goal.x - self.b.x) * math::cos(heading)
                + (goal.y - self.b.y) * math::sin(heading))
                / range.max(0.001);
            spread * (1. + 0.35 * p.fatigue + 0.15 * (1. - aligned) + 0.4 / pressure.max(0.8))
        } else {
            spread
        };
        let dest = pt(
            self.goal().x,
            34. + (sample.unwrap_or_else(|| self.draw(Draw::Shot, self.owner.unwrap())) - 0.5)
                * spread,
        );
        self.kick(None, dest, 24., false);
        if self.bounded {
            self.records
                .last_mut()
                .unwrap()
                .execution
                .as_mut()
                .unwrap()
                .intended = [dest.x, 34.];
        }
    }
    fn cross_target(&self, receiver: usize) -> Option<Point> {
        if !self.wide || self.b.x < 75. || self.b.y > 18. || self.p[receiver].p.y < self.b.y + 9. {
            return None;
        }
        let a = self.p[receiver];
        let dest = pt(
            (a.p.x + a.dx * 0.65 + 1.5).clamp(1., 103.),
            (a.p.y + a.dy * 0.65).clamp(1., 67.),
        );
        self.sees(self.owner?, dest).then_some(dest)
    }

    fn cross(&mut self, receiver: usize, dest: Point) {
        let skill = self.p[self.owner.unwrap()].skills[AttrId::Crossing as usize];
        self.note("Căng ngang sệt", "");
        self.kick(Some(receiver), dest, 17. + skill * 2., true);
        self.label_delivery(report::Delivery::Cross);
    }

    fn pass(&mut self, i: usize) {
        self.pass_to_receiver(i, false);
    }
    fn pass_to_receiver(&mut self, i: usize, assisted: bool) {
        let a = self.p[i];
        self.note(
            &format!(
                "#{} chuyền cho #{}",
                self.owner.unwrap() % 11 + 1,
                i % 11 + 1
            ),
            "",
        );
        let lookahead = if assisted && self.mobile_rules {
            let passing = self.p[self.owner.unwrap()].skills[if dist(self.b, a.p) > 25. {
                AttrId::LongPassing
            } else {
                AttrId::ShortPassing
            } as usize];
            (dist(self.b, a.p) / 16.).clamp(0.15, 1.2)
                * (0.5 + 0.25 * passing + 0.25 * a.skills[AttrId::BallControl as usize])
        } else {
            0.45
        };
        self.kick(
            Some(i),
            if assisted && self.mobile_rules {
                a.predict_stride(lookahead)
            } else {
                pt(
                    (a.p.x + a.dx * lookahead).clamp(1., 104.),
                    (a.p.y + a.dy * lookahead).clamp(1., 67.),
                )
            },
            16.,
            false,
        )
    }
    // A feint is available against a nearby outfielder ahead or alongside the carrier.
    fn feint_marker(&self) -> Option<usize> {
        let me = self.p[self.controlled].p;
        (12..22)
            .filter(|&i| {
                let p = self.p[i].p;
                dist(me, p) <= 4. && (p.x - me.x) * self.dir(0) >= -0.5
            })
            .min_by(|&i, &j| dist(me, self.p[i].p).total_cmp(&dist(me, self.p[j].p)))
    }

    fn feint(&mut self) -> Result<(), &'static str> {
        let marker = self.feint_marker().ok_or("No defender in reach")?;
        let attacker = self.p[self.controlled];
        let defender = self.p[marker];
        let chance = (0.50
            + 0.16 * attacker.skills[AttrId::CloseControl as usize]
            + 0.10 * attacker.skills[AttrId::Agility as usize]
            - 0.16 * defender.skills[AttrId::StandingTackle as usize]
            - 0.10 * defender.skills[AttrId::Reactions as usize])
            .clamp(0.10, 0.90);
        if self.draw(Draw::Feint, marker) >= chance {
            if self.bounded {
                self.next_action += 1;
                self.record(
                    self.next_action,
                    self.team,
                    Some(self.controlled),
                    self.owner,
                    Incident::FeintFailed,
                );
                self.delay = 2;
                return Ok(());
            }
            self.take(marker);
            self.note("Đọc được động tác giả · Đoạt bóng", "tackle");
        } else {
            if self.bounded {
                self.next_action += 1;
                self.record(
                    self.next_action,
                    self.team,
                    Some(self.controlled),
                    self.owner,
                    Incident::FeintSucceeded,
                );
            }
            let side = if attacker.p.y < 5. {
                1.
            } else if attacker.p.y > 63. || attacker.p.y < defender.p.y {
                -1.
            } else {
                1.
            };
            let dest = pt(
                (defender.p.x + self.dir(0) * 4.).clamp(1., 104.),
                (attacker.p.y + side * 3.).clamp(1., 67.),
            );
            self.carry = Some(Run {
                dest,
                marker: Some(marker),
                until: self.k + 8,
            });
            self.note("Đảo chân · Đẩy bóng qua người", "skill");
        }
        Ok(())
    }

    fn step(&mut self) {
        if self.movement.is_some_and(|m| {
            self.team != self.move_team || self.k > m.until || self.owner == Some(self.controlled)
        }) {
            self.movement = None
        }
        self.change_credit(self.owner.map(|i| i / 11));
        self.pos[self.team] += 1;
        let g = (1 - self.team) * 11;
        let mut press = self.nearest(
            g + 1..g + 11,
            self.flight.map_or(self.b, |f| {
                if f.through {
                    f.dest
                } else {
                    f.target.map_or(self.b, |i| self.p[i].p)
                }
            }),
        );
        if self.bounded && !self.wide {
            press = self.assign_press(g / 11, self.b);
        }
        if self.wide
            && self.team == 0
            && ((self.controlled == self.wide_roles().carrier && self.k <= 22)
                || (self.controlled == self.wide_roles().press
                    && self.movement.is_some()
                    && self.defensive_choice.is_some()))
        {
            press = self.wide_roles().press;
        }
        let before = self.owner.map(|i| self.p[i].p);
        if self.bounded && !self.wide {
            self.coordinate_cover(press);
            self.track_live_press(press);
        }
        self.players(press);
        self.track_carry(before);
        let Some(i) = self.owner else {
            self.fly(g);
            return;
        };
        let a = self.p[i].p;
        self.b = pt(a.x + 0.35 * self.dir(self.team), a.y);
        let press = if self
            .carry
            .is_some_and(|c| c.marker == Some(press) && self.k + 4 < c.until)
        {
            (g + 1..g + 11)
                .filter(|&j| j != press && self.active(j) && j != self.goalkeeper(g / 11))
                .min_by(|&j, &k| dist(self.p[j].p, a).total_cmp(&dist(self.p[k].p, a)))
                .unwrap()
        } else {
            press
        };
        let press = if self.wide && self.carry.is_none() {
            self.nearest(12..22, a)
        } else {
            press
        };
        let gap = dist(self.p[press].p, a);
        let range = dist(self.goal(), self.b);
        if i != self.goalkeeper(i / 11)
            && (press != self.controlled || self.k >= self.recovering_until)
            && gap < 1.45
            && self.draw(Draw::Challenge, press)
                < 0.28
                    + 0.09
                        * (self.p[press].skills[AttrId::StandingTackle as usize]
                            - self.p[i].skills[AttrId::CloseControl as usize])
        {
            if self.drill.is_none() && self.stoppage_roll() < 0.09 {
                let closing =
                    math::hypot(self.p[press].dx - self.p[i].dx, self.p[press].dy - self.p[i].dy);
                if self.bounded {
                    self.officiate(&mut [(
                        self.sub_tick_ms,
                        a,
                        referee::TimedDecision::Foul {
                            offender: press,
                            victim: i,
                            reckless: closing > 6.5,
                        },
                    )]);
                } else {
                    self.handle_foul(press, i, false);
                }
                return;
            }
            if self.bounded {
                self.next_action += 1;
                self.record(
                    self.next_action,
                    press / 11,
                    Some(press),
                    Some(press),
                    Incident::TackleWon,
                );
            }
            self.take(press);
            self.note("Đoạt bóng", "");
            return;
        }
        if self.carry.is_some() {
            return;
        }
        if self.mobile_rules && i != self.goalkeeper(i / 11) && range <= 30. {
            // Value a central, clear shooting lane before releasing an automatic pass.
            let central = (self.b.y - 34.).abs() < 18.;
            let open = self.clearance(self.b, self.goal(), 0.12) > 1.0;
            let chance = if range <= 14. && central {
                0.85
            } else if range <= 22. && central {
                0.50
            } else if open && central {
                0.18
            } else {
                0.
            };
            if chance > 0.
                && (self.delay <= 5 || range < 14.)
                && self.draw(Draw::ShootDecision, i) < chance
            {
                self.shoot();
                return;
            }
        }
        self.delay -= 1;
        if self.delay > 0 && gap > 2.3 {
            return;
        }
        if range < 21. && (self.b.y - 34.).abs() < 15. && self.draw(Draw::ShootDecision, i) < 0.19 {
            self.shoot();
            return;
        }
        let line = self.line();
        let mut best = f64::NEG_INFINITY;
        let mut target = None;
        for j in self.team * 11 + 1..self.team * 11 + 11 {
            let a = self.p[j].p;
            let l = dist(a, self.b);
            if !self.active(j)
                || j == i
                || l < 4.
                || self.x(self.team, a.x) > line
                || (self.drill.is_none() && !self.sees(i, a))
            {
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
                + self.draw(Draw::PassOption, j)
                    * (11. - 5. * self.p[i].skills[AttrId::Vision as usize]);
            if value > best {
                best = value;
                target = Some(j)
            }
        }
        if let Some(j) = target {
            if let Some(dest) = self.cross_target(j) {
                self.cross(j, dest)
            } else {
                self.pass(j)
            }
        }
    }
    fn curved_pass(&mut self, target: usize, dest: Point, left: bool) {
        let dx = dest.x - self.b.x;
        let dy = dest.y - self.b.y;
        let length = math::hypot(dx, dy).max(0.01);
        let skill = self.p[self.controlled].skills[AttrId::Curve as usize];
        let offset = (0.32 * length).min(12.) * (1. + 0.45 * skill) * if left { 1. } else { -1. };
        let control = pt(
            ((self.b.x + dest.x) * 0.5 + offset * dy / length).clamp(0.5, 104.5),
            ((self.b.y + dest.y) * 0.5 - offset * dx / length).clamp(0.5, 67.5),
        );
        self.note(
            &format!(
                "Chuyền xoáy {} cho #{}",
                if left { "trái" } else { "phải" },
                target + 1
            ),
            "",
        );
        self.kick(Some(target), dest, 16., false);
        self.flight.as_mut().unwrap().curve_control = Some(control);
        self.label_delivery(report::Delivery::Curved);
    }
    fn receive_pass(&mut self, f: Flight, i: usize) {
        if !self.bounded && self.mobile_rules && self.offside_candidates & (1 << i) != 0 {
            self.team = 1 - i / 11;
            self.stop(Restart::Indirect);
            return;
        }
        if self.interfering_attacker(i, self.b.x, self.b.y) {
            return;
        }
        if self.bounded {
            let other = (1 - i / 11) * 11;
            let pressure = dist(self.b, self.p[self.nearest(other..other + 11, self.b)].p);
            if pressure < 3. {
                let error = self.draw(Draw::FirstTouch, i);
                let chance = ((3. - pressure) * 0.08
                    + 0.06 * self.p[i].fatigue
                    + (f.speed - 16.).max(0.) * 0.004)
                    * (1. - 0.55 * self.p[i].skills[AttrId::BallControl as usize]);
                if error < chance {
                    self.heavy_touch(f, i);
                    return;
                }
            }
        }
        self.take(i);
        if let Some(dest) = f.wall.filter(|_| f.target == Some(i)) {
            self.movement = None;
            if self.x(0, self.p[self.controlled].p.x) > self.line() {
                self.note(
                    &format!("Giữ bóng · #{} ở thế việt vị", self.controlled + 1),
                    "",
                )
            } else if self.clearance(self.b, dest, 0.12) < 1.25 {
                self.note("Giữ bóng · Đường trả bị khóa", "")
            } else {
                self.note(
                    &format!("#{} trả một chạm cho #{}", i + 1, self.controlled + 1),
                    "",
                );
                let speed = (dist(self.b, dest)
                    / (dist(self.p[self.controlled].p, dest) / self.p[self.controlled].v + 0.05))
                    .clamp(10., 19.);
                self.kick(Some(self.controlled), dest, speed, true);
                self.flight.as_mut().unwrap().returning = true;
            }
        } else if f.layoff {
            self.delay = 5;
            self.note(&format!("#{} băng lên đón bóng", i + 1), "");
        } else if f.returning {
            self.note(
                &format!(
                    "#{} nhận lại bóng · Bật tường thành công",
                    self.controlled + 1
                ),
                "",
            )
        } else {
            self.note(&format!("#{} có bóng", i % 11 + 1), "")
        }
    }

    fn fly(&mut self, g: usize) {
        if self.loose.is_some() {
            self.loose_step();
            return;
        }
        if self.shot_motion.is_some() {
            self.fly_shot(self.goalkeeper(g / 11));
            return;
        }
        for sub in 0..5 {
            let mut f = self.flight.unwrap();
            let travel = if self.mobile_rules && f.target.is_some() && !f.lofted {
                let moving = 0.04_f64.min(f.speed / TURF_DECELERATION);
                let length = (f.speed - 0.5 * TURF_DECELERATION * moving) * moving;
                f.speed = (f.speed - TURF_DECELERATION * moving).max(0.);
                self.flight.as_mut().unwrap().speed = f.speed;
                length
            } else {
                f.speed * 0.04
            };
            self.sub_tick_ms = sub * 40;
            let before = self.b;
            let u = (travel / dist(self.b, f.dest).max(0.001)).min(1.);
            if let Some(c) = f.curve_control {
                let flight = self.flight.as_mut().unwrap();
                let t = flight.progress;
                let vx = 2. * ((1. - t) * (c.x - f.start.x) + t * (f.dest.x - c.x));
                let vy = 2. * ((1. - t) * (c.y - f.start.y) + t * (f.dest.y - c.y));
                let t = (t + travel / math::hypot(vx, vy).max(0.001)).min(1.);
                flight.progress = t;
                self.b = pt(
                    ((1. - t) * (1. - t)) * f.start.x + 2. * (1. - t) * t * c.x + t * t * f.dest.x,
                    ((1. - t) * (1. - t)) * f.start.y + 2. * (1. - t) * t * c.y + t * t * f.dest.y,
                );
            } else {
                self.b.x += (f.dest.x - self.b.x) * u;
                self.b.y += (f.dest.y - self.b.y) * u;
            }
            if let Some(i) = f.target {
                if self.bounded {
                    if let Some((contact, t)) = self.pass_contact(before, self.b, f) {
                        self.b = pt(
                            before.x + (self.b.x - before.x) * t,
                            before.y + (self.b.y - before.y) * t,
                        );
                        self.sub_tick_ms += (40. * t).round() as u16;
                        match contact {
                            contact::Contact::Side => self.officiate(&mut [(
                                self.sub_tick_ms,
                                self.b,
                                referee::TimedDecision::PassExit {
                                    side: true,
                                    flight: f,
                                },
                            )]),
                            contact::Contact::End => self.officiate(&mut [(
                                self.sub_tick_ms,
                                self.b,
                                referee::TimedDecision::PassExit {
                                    side: false,
                                    flight: f,
                                },
                            )]),
                            contact::Contact::Player(slot) if slot / 11 != f.from / 11 => {
                                self.record(
                                    self.pending_kick.unwrap(),
                                    slot / 11,
                                    Some(slot),
                                    Some(slot),
                                    Incident::Interception,
                                );
                                self.classify_opponent_touch(OpponentContact::DeliberatePlay);
                                self.take(slot);
                                self.note("Cắt đường chuyền", "");
                            }
                            contact::Contact::Player(slot) => self.receive_pass(f, slot),
                        }
                        return;
                    }
                    if dist(self.b, f.dest) < 0.001 || f.speed == 0. {
                        self.overrun_pass(f, before);
                        return;
                    }
                    continue;
                }
                let e = self.nearest(g..g + 11, self.b);
                let height = f.height(self.b);
                if dist(self.p[e].p, self.b)
                    < 1.25 + 0.3 * self.p[e].skills[AttrId::Interceptions as usize]
                    && height <= 2. + 0.4 * self.p[e].skills[AttrId::Jumping as usize]
                    && dist(self.b, f.start) > 2.
                {
                    if !self.bounded
                        && self.drill.is_none()
                        && self.b.y.min(68. - self.b.y) < 12.
                        && self.stoppage_roll() < 0.36
                    {
                        self.stop(Restart::Throw);
                        return;
                    }
                    if let Some(id) = self.pending_kick {
                        self.record(id, e / 11, Some(e), Some(e), Incident::Interception);
                    }
                    self.take(e);
                    self.note("Cắt đường chuyền", "");
                    return;
                }
                if dist(self.p[i].p, self.b)
                    < 1.2 + 0.3 * self.p[i].skills[AttrId::BallControl as usize]
                    && height <= 1.6 + 0.4 * self.p[i].skills[AttrId::Jumping as usize]
                {
                    self.receive_pass(f, i);
                    return;
                }
                if self.mobile_rules && (dist(self.b, f.dest) < 0.001 || f.speed == 0.) {
                    self.overrun_pass(f, before);
                    return;
                }
            } else if u == 1. {
                let penalty = std::mem::take(&mut self.penalty);
                let wide = (self.b.y - 34.).abs() > 3.66;
                if !wide
                    && self.draw(Draw::Keeper, g)
                        < if penalty {
                            (0.84 + 0.08 * self.p[f.from].skills[AttrId::Penalties as usize]
                                - 0.06 * self.p[g].skills[AttrId::Reactions as usize])
                                .clamp(0.55, 0.98)
                        } else {
                            (0.32
                                - 0.08 * self.p[g].skills[AttrId::Reactions as usize]
                                - 0.011 * dist(self.goal(), f.start)
                                + 0.035 * (self.p[g].p.y - self.b.y).abs())
                            .clamp(0.04, 0.5)
                        }
                {
                    if let Some(action) = self.pending_kick {
                        self.record(
                            action,
                            self.team,
                            Some(f.from),
                            None,
                            Incident::ShotOnTarget,
                        );
                        self.record(action, self.team, Some(f.from), None, Incident::GoalAwarded);
                        self.resolve_kick(None);
                    }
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
                    self.pause = self.goal_pause_ticks()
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
    // A short all-round awareness radius supplements the forward passing cone.
    fn vision(&self, i: usize) -> (f64, f64) {
        let skill = self.p[i].skills[AttrId::Vision as usize];
        (38. + 12. * skill, 90. + 30. * skill)
    }
    fn sees(&self, i: usize, dest: Point) -> bool {
        let origin = self.p[i].p;
        let distance = dist(origin, dest);
        let (radius, half_angle) = self.vision(i);
        let heading = (self.head(i) as f64).to_radians();
        let forward = (dest.x - origin.x) * math::cos(heading) + (dest.y - origin.y) * math::sin(heading);
        distance <= 8.
            || (distance <= radius && forward >= distance * math::cos(half_angle.to_radians()))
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
                    || !self.sees(self.controlled, b)
                {
                    continue;
                }
                let space = dist(self.p[self.nearest(11..22, b)].p, b);
                if space < 3. {
                    continue;
                }
                let runner = self.p[i];
                let momentum = if self.mobile_rules {
                    let passing = self.p[self.controlled].skills[if dist(self.b, b) > 25. {
                        AttrId::LongPassing
                    } else {
                        AttrId::ShortPassing
                    } as usize];
                    let along_run = (runner.dx * d * dx + runner.dy * dy) / math::hypot(dx, dy);
                    along_run * 0.8
                        - (1. - passing) * dist(self.b, b) * 0.12
                        - (1. - runner.skills[AttrId::BallControl as usize]) * (8. - space).max(0.)
                } else {
                    0.
                };
                let score = momentum
                    + space.min(14.) * 0.55
                    + self.clearance(self.b, b, 0.1).min(6.)
                    + dx * 0.35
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
        let me = self.p[self.controlled].p;
        let a = self.p[i].p;
        if i == 0 || !(3. ..=22.).contains(&dist(me, a)) {
            return None;
        }
        let mut best = None;
        let mut value = f64::NEG_INFINITY;
        for dx in [6., 10.] {
            for dy in [0., -5., 5.] {
                let b = pt(me.x + self.dir(0) * dx, me.y + dy);
                if !inside(b)
                    || !self.sees(self.controlled, b)
                    || !(4. ..=26.).contains(&dist(a, b))
                {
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
        let me = self.p[self.controlled].p;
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
        if let Some(phase) = self.central {
            return (phase == central::Phase::Choice)
                .then(|| json!({"k":self.k,"kind":"move","options":["hold","runBeyond"]}));
        }
        let i = self.owner?;
        if i != self.controlled && self.has_live_order() {
            return None;
        }
        if self.bounded && self.interactive && self.dismissed[self.controlled] {
            return None;
        }
        if !self.interactive
            || self.drill.is_some()
            || (!self.training && self.k >= self.end_tick())
            || self.pause > 0
        {
            return None;
        }
        let k = self.k;
        if self.team != self.controlled / 11 {
            if self.controlled == 2 || self.wide {
                let gap = dist(self.p[self.controlled].p, self.p[i].p);
                let mut options = vec![];
                if k >= self.duel_at && gap <= 2.5 {
                    options.push("tackle");
                }
                if k >= self.duel_at && gap <= 4.5 {
                    options.push("slide");
                }
                if !options.is_empty() || (k >= self.defensive_prompt_at && gap < 20.) {
                    options.extend(["cover", "press"]);
                    if self.mobile_rules && !self.wide {
                        options.push("offsideTrap");
                    }
                    return Some(json!({"k":k,"kind":"move","defending":true,"options":options}));
                }
                return None;
            }
            if self.controlled != 9
                && k >= self.next
                && dist(self.p[self.controlled].p, self.b) < 20.
            {
                let mut options = vec!["press", "cover"];
                if self.mobile_rules {
                    options.push("offsideTrap");
                }
                return Some(json!({"k":k,"kind":"move","options":options}));
            }
            return None;
        }
        if i == self.controlled {
            if self.delegated
                || (!self.training && self.near_whistle(1))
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
                    self.active(j)
                        && j != self.controlled
                        && self.sees(i, self.p[j].p)
                        && self.x(0, self.p[j].p.x) <= line
                        && dist(self.p[j].p, self.b) <= 50.
                })
                .collect();
            ids.sort_by(|&a, &b| dist(self.p[a].p, self.b).total_cmp(&dist(self.p[b].p, self.b)));
            let targets:Vec<_>=ids.iter().map(|&j|json!({"i":j,"m":dist(self.p[j].p,self.b).round(),"wall":self.wall(j),"lead":self.lead(j)})).collect();
            let mut options = Vec::new();
            for key in ["pass", "lead", "wall", "curl", "bend"] {
                for t in &targets {
                    if matches!(key, "pass" | "curl" | "bend") || !t[key].is_null() {
                        options.push(format!("{}{}", key, t["i"]))
                    }
                }
            }
            for j in ids {
                if self.cross_target(j).is_some() {
                    options.push(format!("cross{j}"));
                }
            }
            options.extend(self.routes().into_iter().map(|(key, _)| key.to_owned()));
            let x = self.x(0, self.b.x);
            if range <= 35. && x < 104. && ((self.b.y - 34.).abs() < 5. || 105. - x > 3.) {
                options.push("shoot".into())
            }
            if self.feint_marker().is_some() {
                options.push("feint".into());
                if self.bounded {
                    options.push("takeOn".into());
                }
            }
            options.push("auto".into());
            let (radius, half_angle) = self.vision(i);
            return Some(
                json!({"k":k,"kind":"ball","targets":targets,"range":range,"options":options,"maxShot":35,"vision":{"radius":radius,"halfAngle":half_angle,"near":8.,"heading":self.head(i)}}),
            );
        }
        if self.controlled != 9 {
            if k >= self.next && dist(self.b, self.p[self.controlled].p) < 32. {
                let options = if self.bounded {
                    vec!["hold", "runBeyond", "support", "wide"]
                } else {
                    vec!["support", "wide"]
                };
                return Some(json!({"k":k,"kind":"move","options":options}));
            }
            return None;
        }
        if k < self.next
            || (!self.training
                && self.near_whistle((50 / self.clock_scale()).max(1)))
            || i < 4
            || self.delay < 5
        {
            return None;
        }
        let me = self.p[self.controlled].p;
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
        let _math = math::enter(self.portable_math);
        let mut out = vec![];
        let Some(d) = &self.pending else { return out };
        let b = pt(x, y);
        let valid = if self.mobile_rules {
            (0. ..=105.).contains(&x) && (0. ..=68.).contains(&y)
        } else {
            inside(b)
        };
        if !valid || dist(self.p[self.controlled].p, b) < 1. {
            return out;
        }
        if d["kind"] == "move" {
            return vec![json!({"type":"runTo","x":x,"y":y})];
        }
        if !self.sees(self.controlled, b) {
            return vec![json!({"type":"carryTo","x":x,"y":y})];
        }
        let nearest = d["targets"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["i"].as_u64().unwrap() as usize)
            .min_by(|&i, &j| dist(self.p[i].p, b).total_cmp(&dist(self.p[j].p, b)));
        if let Some(i) = nearest.filter(|&i| dist(self.p[i].p, b) <= 18. && dist(self.b, b) <= 50.)
        {
            for kind in ["groundToFeet", "loftToFeet", "passTo", "curlTo", "bendTo"] {
                out.push(
                    json!({"type":kind,"x":x,"y":y,"i":i,"ahead":(x-self.p[i].p.x)*self.dir(0)>1.}),
                );
            }
            if (x - self.p[i].p.x) * self.dir(0) > 1. {
                out.push(json!({"type":"loftThrough","x":x,"y":y,"i":i}));
            }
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
        if key == "offsideTrap" {
            let t = self.controlled / 11;
            let front = (1..=4)
                .map(|r| t * 11 + r)
                .filter(|&i| self.active(i))
                .map(|i| self.x(t, self.p[i].p.x))
                .fold(0., f64::max);
            self.trap_line = Some((self.k + 12, self.x(t, (front + 6.).min(103.))));
            self.movement = None;
            self.next = self.k + 20;
            self.defensive_prompt_at = self.next;
            self.duel_at = self.next;
        } else if key == "tackle" || key == "slide" {
            let carrier = self.owner.ok_or("No ball carrier")?;
            let slide = key == "slide";
            let skill = if slide {
                AttrId::SlidingTackle
            } else {
                AttrId::StandingTackle
            };
            let defender = self.p[self.controlled];
            let attacker = self.p[carrier];
            let gap = dist(defender.p, attacker.p);
            let chance = (0.72 - 0.08 * gap + 0.18 * defender.skills[skill as usize]
                - 0.14 * attacker.skills[AttrId::CloseControl as usize])
                .clamp(0.1, 0.9);
            self.movement = None;
            self.duel_at = self.k + 15;
            self.defensive_prompt_at = self.k + 60;
            let closing = math::hypot(defender.dx - attacker.dx, defender.dy - attacker.dy);
            // A high-speed slide through an opponent can endanger them even if the ball is reachable.
            if self.bounded && slide && gap <= 1.45 && closing > 9. {
                let action = self.next_action + 1;
                self.handle_foul(self.controlled, carrier, false);
                self.dismiss(self.controlled, action);
            } else if self.draw(Draw::Tackle, self.controlled) < chance {
                if self.bounded {
                    self.next_action += 1;
                    self.record(
                        self.next_action,
                        self.controlled / 11,
                        Some(self.controlled),
                        Some(self.controlled),
                        Incident::TackleWon,
                    );
                }
                self.take(self.controlled);
                self.note(
                    if slide {
                        "Xoạc trúng bóng"
                    } else {
                        "Tắc bóng thành công"
                    },
                    "tackle",
                );
            } else {
                self.recovering_until = self.k + if slide { 10 } else { 4 };
                if slide && self.draw(Draw::Foul, self.controlled) < 0.28 {
                    self.handle_foul(self.controlled, carrier, true);
                } else {
                    self.note("Thoát khỏi pha tranh bóng", "duel");
                }
            }
        } else if d["kind"] == "move" {
            self.defensive_choice = match key {
                "cover" => Some(true),
                "press" => Some(false),
                _ => None,
            };
            let marker = d["marker"].as_u64().map(|n| n as usize);
            let me = self.p[self.controlled].p;
            let ahead = self.x(0, me.x);
            let dest = point.unwrap_or_else(|| {
                if key == "hold" {
                    me
                } else if key == "runBeyond" {
                    pt(
                        (self.b.x + self.dir(self.controlled / 11) * 8.).clamp(1., 104.),
                        me.y,
                    )
                } else if key == "press" {
                    self.b
                } else if self.mobile_rules && matches!(key, "cover" | "support" | "drop") {
                    let d = self.dir(self.controlled / 11);
                    let goal_side = (me.x * d - 6.).min(self.b.x * d - 3.);
                    pt(
                        (goal_side * d).clamp(1., 104.),
                        me.y + 0.3 * (self.b.y - me.y),
                    )
                } else if key == "cover" {
                    pt(
                        self.b.x - self.dir(self.controlled / 11) * 6.,
                        0.6 * self.b.y + 0.4 * 34.,
                    )
                } else if key == "support" {
                    pt(self.b.x - self.dir(0) * 7., (self.b.y + me.y) * 0.5)
                } else if key == "wide" {
                    pt(me.x + self.dir(0) * 4., if me.y < 34. { 9. } else { 59. })
                } else if key == "run" {
                    pt(
                        self.x(0, (self.line() + 8.).min(99.)),
                        (me.y
                            + if me.y < self.p[marker.unwrap()].p.y {
                                -7.
                            } else {
                                7.
                            })
                        .clamp(10., 58.),
                    )
                } else {
                    pt(
                        self.x(0, ahead - (ahead - self.x(0, self.b.x) - 4.).min(11.)),
                        me.y + 0.36 * (self.b.y - me.y),
                    )
                }
            });
            if self.mobile_rules
                && matches!(key, "cover" | "support" | "drop")
                && self.p[self.controlled].dx * self.dir(self.controlled / 11) > 0.
            {
                self.p[self.controlled].dx = 0.;
            }
            self.movement = Some(Run {
                dest,
                marker,
                until: self.k + 22,
            });
            self.move_team = self.team;
            if self.wide {
                self.defensive_prompt_at = self.k + 12;
                self.duel_at = self.k + 4;
                self.next = self.k + 12;
            } else if self.team == 1 && self.controlled == 2 {
                self.defensive_prompt_at = self.k + 60;
                if key == "cover" || key == "runTo" {
                    self.duel_at = self.k + 12;
                } else {
                    self.duel_at = self.k + 4;
                }
            } else {
                self.next = self.k + 2400;
            }
        } else if key == "takeOn" {
            let defender = self.feint_marker().ok_or("No defender in reach")?;
            self.next_action += 1;
            let action = self.next_action;
            let attacker = self.controlled;
            let chance = (0.5 + 0.18 * self.p[attacker].skills[AttrId::CloseControl as usize]
                - 0.18 * self.p[defender].skills[AttrId::StandingTackle as usize])
                .clamp(0.1, 0.9);
            if self.draw(Draw::Challenge, defender) >= chance {
                self.take(defender);
                self.record(
                    action,
                    attacker / 11,
                    Some(attacker),
                    Some(defender),
                    Incident::TakeOnLost,
                );
                self.record(
                    action,
                    defender / 11,
                    Some(defender),
                    Some(defender),
                    Incident::TackleWon,
                );
            } else {
                let dest = pt(self.b.x + 4. * self.dir(self.team), self.b.y);
                self.carry = Some(Run {
                    dest,
                    until: self.k + 8,
                    marker: Some(defender),
                });
                self.record(
                    action,
                    self.team,
                    Some(attacker),
                    Some(attacker),
                    Incident::TakeOnWon,
                );
            }
        } else if key == "feint" {
            self.feint()?;
        } else if key == "shoot" {
            self.shoot()
        } else if key == "auto" {
            self.delegated = true
        } else if key == "layTo" {
            let i = pick["i"].as_u64().unwrap() as usize;
            let dest = point.unwrap();
            let a = self.p[i];
            let eta = dist(a.p, dest) / a.v + 0.15 + (1. - a.dx * self.dir(0) / a.v) * 0.3;
            self.note(
                &format!("#{} nhả cho #{} băng lên", self.controlled + 1, i + 1),
                "",
            );
            self.kick(
                Some(i),
                dest,
                (dist(self.b, dest) / eta).clamp(3., 12.),
                true,
            );
            self.flight.as_mut().unwrap().layoff = true;
        } else if key.starts_with("curl") || key.starts_with("bend") {
            let (i, dest) = if let Some(dest) = point {
                (pick["i"].as_u64().unwrap() as usize, dest)
            } else {
                let i: usize = key[4..].parse().unwrap();
                (i, self.p[i].p)
            };
            self.curved_pass(i, dest, key.starts_with("curl"));
        } else if matches!(key, "groundToFeet" | "loftToFeet" | "loftThrough") {
            let i = pick["i"].as_u64().unwrap() as usize;
            if key == "groundToFeet" {
                self.note(&format!("Chuyền sệt tới điểm hẹn cho #{}", i + 1), "");
                self.kick(Some(i), point.unwrap(), 16., false);
            } else {
                let through = key == "loftThrough";
                let dest = point.unwrap();
                let description = if through {
                    "chọc khe bổng"
                } else {
                    "chuyền bổng"
                };
                self.note(
                    &format!("#{} {description} cho #{}", self.controlled + 1, i + 1),
                    "",
                );
                self.kick(Some(i), dest, 14., through);
                self.flight.as_mut().unwrap().lofted = true;
                self.label_delivery(report::Delivery::Lofted);
            }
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
            self.note(
                &format!("#{} {label} cho #{}", self.controlled + 1, i + 1),
                "",
            );
            let speed = if self.mobile_rules {
                let length = dist(self.b, dest);
                let eta = (self.p[i].arrival_time(dest) + extra)
                    .min((2. * length / TURF_DECELERATION).sqrt())
                    .max(0.01);
                length / eta + 0.5 * TURF_DECELERATION * eta
            } else {
                dist(self.b, dest) / (dist(self.p[i].p, dest) / self.p[i].v + extra)
            }
            .clamp(6., 19.);
            self.kick(Some(i), dest, speed, true);
            self.label_delivery(report::Delivery::Through);
        } else if let Some(id) = key.strip_prefix("cross") {
            let i = id.parse().unwrap();
            self.cross(i, self.cross_target(i).unwrap());
        } else if let Some(id) = key.strip_prefix("pass") {
            self.pass_to_receiver(id.parse().unwrap(), true)
        } else if let Some(id) = key.strip_prefix("wall") {
            let i = id.parse().unwrap();
            let dest = self.wall(i).unwrap();
            self.note(
                &format!("#{} bật tường với #{}", self.controlled + 1, i + 1),
                "",
            );
            self.kick(Some(i), self.p[i].p, 16., false);
            self.flight.as_mut().unwrap().wall = Some(dest);
            self.move_team = self.team;
            self.movement = Some(Run {
                dest,
                until: self.k + 20,
                marker: None,
            })
        } else {
            let dest =
                point.unwrap_or_else(|| self.routes().into_iter().find(|r| r.0 == key).unwrap().1);
            if self.mobile_rules
                && key == "retreat"
                && self.p[self.controlled].dx * self.dir(self.controlled / 11) > 0.
            {
                self.p[self.controlled].dx = 0.;
            }
            self.carry = Some(Run {
                dest,
                until: self.k + 10,
                marker: None,
            });
            self.note(
                if point.is_some() {
                    "Rê tới điểm chọn"
                } else {
                    "Rê bóng"
                },
                "",
            )
        }
        self.pending = None;
        self.k += 1;
        Ok(())
    }
    /// Advance to the next decision or final whistle. Invalid actions leave state untouched.
    pub fn can_continue(&self) -> bool {
        (self.bounded || self.training) && !self.finished && self.pending.is_none()
    }

    // Expose the first frame of the stoppage. Continuing must consume the
    // countdown normally, without pausing again for this same restart.
    fn opens_substitution_window(&self) -> bool {
        self.bounded
            && self.interactive
            && !self.training
            && !self.finished
            && self.restart.is_some()
            && self.pause == self.restart_pause_ticks()
    }

    /// Advance without allocating animation frames, using the live batch boundaries.
    pub fn headless_batch(&mut self, pick: Option<&Value>) -> Result<(usize, bool), &'static str> {
        self.headless_batch_until(pick, None)
    }

    /// Older reports could record a substitution partway through a stoppage
    /// when the old 50-frame boundary happened to land there.
    pub fn headless_batch_until(
        &mut self,
        pick: Option<&Value>,
        command_tick: Option<u64>,
    ) -> Result<(usize, bool), &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded {
            return Err("Version two required");
        }
        if let Some(pick) = pick {
            self.apply(pick)?;
        }
        // A decision can itself cause a restart before the next tick consumes its first pause.
        let decision_restart = pick.is_some() && self.opens_substitution_window();
        for _ in 0..50 {
            if self.finished || self.pending.is_some() {
                break;
            }
            let tick = self.k;
            self.simulate_tick();
            self.finish_tick(self.end_tick());
            if decision_restart || self.opens_substitution_window() || command_tick == Some(tick as u64) {
                break;
            }
        }
        self.events.clear();
        let tick = if self.pending.is_some() {
            self.k
        } else {
            self.k.saturating_sub(1)
        };
        Ok((tick, self.finished))
    }

    /// Stable FNV-1a digest of the canonical, round-trippable checkpoint.
    pub fn state_digest(&self) -> Result<String, serde_json::Error> {
        let mut hash = 0xcbf29ce484222325u64;
        for byte in serde_json::to_vec(self)? {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100000001b3);
        }
        Ok(format!("{hash:016x}"))
    }

    pub fn headless_ticks(&mut self, limit: usize) -> Result<Vec<Value>, &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded || self.interactive || self.training {
            return Err("Headless stepping requires an autonomous version-two match");
        }

        for _ in 0..limit {
            if self.finished {
                break;
            }
            self.simulate_tick();
            self.finish_tick(self.end_tick());
        }
        Ok(std::mem::take(&mut self.events))
    }

    /// Exchange the two configured elevens while preserving each footballer's attributes and identity.
    pub fn swap_starting_sides(&mut self) -> Result<(), &'static str> {
        if self.k != 0 || self.owner.is_some() || self.interactive || !self.bounded {
            return Err("Sides can only be swapped before an autonomous kick-off");
        }
        for role in 0..11 {
            self.p.swap(role, role + 11);
            self.identities.swap(role, role + 11);
        }
        Ok(())
    }

    /// Opt in before kickoff and before saving the initial checkpoint.
    /// Unmarked V2 reports keep their original arithmetic and digest.
    pub fn enable_portable_math(&mut self) {
        self.portable_math = true;
    }

    pub fn enable_version_two(&mut self) {
        self.bounded = true;
        self.identities = std::array::from_fn(|i| i);
    }

    fn simulate_tick(&mut self) {
        self.kickoff_frame = false;
        if self.mobile_rules && self.pause > 0 && self.k > 0 {
            let half = usize::from(!self.training && self.k > self.half_end());
            self.lost_ticks[half] += 1;
            match self.dead_spans.last_mut() {
                Some(span) if span[1] + 1 == self.k => span[1] = self.k,
                _ => self.dead_spans.push([self.k, self.k]),
            }
        }
        if self.central.is_some() {
            self.central_tick();
            return;
        }
        self.sub_tick_ms = 0;
        if self
            .handling
            .is_some_and(|(keeper, start)| self.owner == Some(keeper) && self.k - start > 40)
        {
            self.team = 1 - self.team;
            self.stop(Restart::Corner);
            return;
        }
        if self.k == 0 && self.training {
            self.start_training();
        } else if self.k == 0 && self.drill.is_some() {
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
        } else if self.k == 0 || (!self.training && self.k == self.half_end()) {
            if self.bounded {
                self.change_credit(None);
                self.resolve_kick(None);
                self.close_carry();
                if self.k > 0 {
                    // A foul from the previous half cannot revoke the new kickoff.
                    self.advantage = None;
                    self.record(0, 0, None, None, Incident::HalfTime);
                }
                self.record(0, usize::from(self.k > 0), None, None, Incident::KickOff);
            }
            self.kickoff(usize::from(self.k > 0));
            if self.k > 0 {
                self.note("Hiệp hai · Đổi sân", "half")
            }
        } else if self.pause > 0 {
            self.organize_corner();
            if self.bounded && !self.mobile_rules && !self.training && self.drill.is_none() {
                if self.k < self.regulation_half() && self.pause % self.clock_scale() == 0 {
                    self.lost_ticks[0] += 1;
                } else if self.k > self.half_end()
                    && self.k < self.half_end() + self.regulation_half()
                    && self.pause % self.clock_scale() == 0
                {
                    self.lost_ticks[1] += 1;
                }
            }
            self.pause -= 1;
            if self.pause == 0 {
                if let Some(kind) = self.restart.take() {
                    self.restart_play(kind)
                } else {
                    self.kickoff(1 - self.team)
                }
            }
        } else if !(self.wide && self.team == 1) {
            self.step();
            self.review_advantage();
        }
        if self.wide && (self.finished || self.team == 1 || self.pause > 0 || self.k >= 225) {
            self.finished = true;
            self.caption = format!("{} · Hết lượt · Tập lại ↻", self.caption);
        }
    }

    fn frame(&self) -> Frame {
        let mut controlled = self
            .totals
            .clone()
            .map(|team| team.controlled_ticks as usize);
        if let Some((team, start)) = self.control_interval {
            controlled[team] += self.k.saturating_sub(start);
        }
        let possession = if self.bounded {
            self.possession_units(controlled)
        } else {
            self.pos
        };
        Frame {
            tap_state: self.tap_state(),
            dismissed_mask: self.bounded.then(|| {
                self.dismissed
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (i, absent)| mask | (u32::from(*absent) << i))
            }),
            clock240: (!self.moment_spans.is_empty()).then(|| self.moment_clock(self.k)[1]),
            clock: (self.bounded || self.clock_scale.is_some() || self.mobile_rules)
                .then(|| self.display_clock(self.k)),
            height: self
                .shot_motion
                .map_or_else(|| self.flight.map_or(0., |f| f.height(self.b)), |m| m.z),
            head: std::array::from_fn(|i| self.head(i)),
            xy: self
                .p
                .iter()
                .map(|a| a.p)
                .chain([self.b])
                .flat_map(|p| [p.x as f32, p.y as f32])
                .collect(),
            score: self.score,
            shots: if self.bounded {
                self.totals.clone().map(|t| t.shots as usize)
            } else {
                self.shots
            },
            pct: (100. * possession[0] as f64 / (possession[0] + possession[1]).max(1) as f64)
                .round() as usize,
            caption: self.caption.clone(),
            owner: self.owner,
            goal: self.mobile_rules && self.pause > 0 && self.restart.is_none(),
            dead: if self.restart.is_some() {
                self.pause
            } else {
                0
            },
            reset: self.kickoff_frame
                || (self.pause == self.restart_pause_ticks() && self.restart.is_some()),
        }
    }

    fn finish_tick(&mut self, end: usize) {
        if self.bounded && !self.training && self.k == end {
            self.resolve_kick(None);
            self.close_carry();
            self.change_credit(None);
            self.record(0, 0, None, None, Incident::FullTime);
            self.finished = true;
        }
        if self.clock_scale.is_some() && self.k == end {
            self.finished = true;
        }
        self.pending = if self.finished || (!self.training && self.k == end) {
            None
        } else {
            self.decision()
        };
        if self.pending.is_none() {
            self.k += 1
        }
    }

    pub fn advance(&mut self, pick: Option<&Value>) -> Result<Batch, &'static str> {
        self.advance_limit(pick, if self.bounded { 50 } else { usize::MAX })
    }

    pub fn advance_limit(
        &mut self,
        pick: Option<&Value>,
        limit: usize,
    ) -> Result<Batch, &'static str> {
        self.advance_batch(pick, limit, false)
    }

    fn advance_batch(
        &mut self,
        pick: Option<&Value>,
        limit: usize,
        live: bool,
    ) -> Result<Batch, &'static str> {
        let _math = math::enter(self.portable_math);
        if limit == 0 {
            return Err("Empty batch limit");
        }
        if let Some(pick) = pick {
            self.apply(pick)?
        }

        // A decision can itself cause a restart before the next tick consumes its first pause.
        let decision_restart = pick.is_some() && self.opens_substitution_window();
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
        while !self.finished
            // Unity eases from the goal frame to the exact restart positions.
            // Include placement in that batch, never a subsequent live tick.
            && (frames.len() < limit || (live && self.pause > 0 && self.restart.is_none()))
            && self.pending.is_none()
            && (if self.training {
                frames.len() < 300
            } else {
                self.k <= self.end_tick()
            })
        {
            self.simulate_tick();
            if live {
                self.finish_live_order();
            }
            frames.push(self.frame());
            self.finish_tick(self.end_tick());
            if decision_restart || self.opens_substitution_window() {
                break;
            }
        }
        Ok(Batch {
            tap_accepted: None,
            end_tick: self.bounded.then(|| {
                if self.pending.is_some() {
                    self.k
                } else {
                    self.k.saturating_sub(1)
                }
            }),
            restart: self
                .restart
                .filter(|_| self.bounded)
                .map(|kind| (kind, self.team)),
            terminal: self.bounded.then(|| self.terminal()),
            restart_state: self
                .award
                .filter(|_| self.restart.is_some() && self.bounded),
            finished: self.finished,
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
    fn curved_pass_can_bypass_or_meet_a_marker_on_its_arc() {
        let simulate = |left: bool, skill: f64, marker_y: f64| {
            let mut m = Match::new(42, true, None);
            m.p[9].p = pt(20., 34.);
            m.p[8].p = pt(50., 34.);
            m.p[9].skills[AttrId::Curve as usize] = skill;
            m.p[12].p = pt(35., marker_y);
            m.take(9);
            m.curved_pass(8, m.p[8].p, left);
            let mut deviation: f64 = 0.;
            for _ in 0..80 {
                m.fly(11);
                if m.owner.is_some() {
                    break;
                }
                deviation = deviation.max((m.b.y - 34.).abs());
            }
            (m.owner, deviation)
        };
        let high = simulate(true, 1., 34.);
        assert_eq!(high.0, Some(8));
        assert!(high.1 > simulate(true, -1., 34.).1);
        assert_eq!(simulate(true, 1., 27.).0, Some(12));
        assert_eq!(simulate(false, 1., 27.).0, Some(8));
        assert_eq!(simulate(false, 1., 41.).0, Some(12));
    }

    #[test]
    fn defensive_attributes_shape_cover_against_the_same_runner() {
        let mut m = Match::new(42, true, None);
        m.b = pt(50., 34.);
        let slot = 2;
        for player in &mut m.p[11..] {
            player.p = pt(90., 60.);
        }
        let anchor = m.back_line_target(slot);
        m.p[20].p = pt(anchor.x, anchor.y + 2.);
        m.p[slot].skills[AttrId::Marking as usize] = -1.;
        let loose = m.back_line_target(slot);
        m.p[slot].skills[AttrId::Marking as usize] = 1.;
        assert!(m.back_line_target(slot).y > loose.y);
        m.p[20].dx = -4.;
        m.p[slot].skills[AttrId::Reactions as usize] = -1.;
        let late = m.back_line_target(slot);
        m.p[slot].skills[AttrId::Reactions as usize] = 1.;
        assert!(m.back_line_target(slot).x < late.x);
        m.p[20].p.y = anchor.y + 15.;
        m.p[slot].skills[AttrId::Interceptions as usize] = -1.;
        assert_eq!(m.back_line_target(slot).y, anchor.y);
        m.p[slot].skills[AttrId::Interceptions as usize] = 1.;
        assert_eq!(m.back_line_target(slot).y, anchor.y + 3.);
    }

    #[test]
    fn back_four_slide_to_the_wing_and_keep_central_cover() {
        for team in [0, 1] {
            let mut m = Match::new(42, true, None);
            m.team = 1 - team;
            m.b = pt(m.x(team, 25.), 60.);
            let targets: Vec<_> = (1..5)
                .map(|slot| m.back_line_target(team * 11 + slot))
                .collect();
            assert!(targets.iter().all(|p| m.x(team, p.x) < 25.));
            assert!(targets
                .windows(2)
                .all(|w| (w[1].y - w[0].y) * m.dir(team) > 3.));
            let center = (targets[1].y + targets[2].y) / 2.;
            assert!(center > 34. && center < 46.);
        }
    }

    #[test]
    fn loft_hits_turf_then_rebounds_lower() {
        let mut m = Match::new(1, true, None);
        m.take(9);
        m.kick(Some(8), pt(40., 0.), 14., true);
        let mut flight = m.flight.unwrap();
        flight.lofted = true;
        let height = |fraction| flight.height(pt(40. * fraction, 0.));
        assert!(height(0.36) > 2.);
        assert!(height(0.72) < 0.00001);
        assert!(height(0.82) > 0.1 && height(0.82) < height(0.36));
        assert!(height(1.) < 0.00001);
    }

    #[test]
    fn training_keeps_offering_decisions_past_ninety_minutes() {
        for slot in [2, 6, 9] {
            let mut m = Match::new(42, true, None);
            m.set_controlled_outfielder(slot).unwrap();
            m.enable_training();
            let mut batch = m.advance(None).unwrap();
            assert_eq!(batch.frames.len(), 1);
            assert_eq!(
                batch.decision.as_ref().unwrap()["kind"],
                if slot == 2 { "move" } else { "ball" }
            );
            let mut continuations = 0;
            while m.k <= 27000 || batch.decision.is_none() {
                assert!(m.k < 35000);
                assert!((1..=300).contains(&batch.frames.len()));
                let pick = batch.decision.as_ref().map(|d| &d["options"][0]);
                if pick.is_none() {
                    assert!(m.can_continue_training());
                    continuations += 1;
                }
                batch = m.advance(pick).unwrap();
            }
            assert!(continuations > 0);
            assert_eq!(m.dir(0), 1.);
        }
    }

    #[test]
    fn feint_requires_pressure_and_resolves_against_marker_skills() {
        for slot in [2, 6, 9] {
            let mut m = Match::new(42, true, None);
            m.set_controlled_outfielder(slot).unwrap();
            m.p[slot].p = pt(40., 34.);
            m.take(slot);
            m.pending = m.decision();
            assert!(m.apply(&json!("feint")).is_err());
            m.p[14].p = pt(42., 34.);
            m.pending = m.decision();
            for rating in [-1., 1.] {
                let mut trial = m.clone();
                trial.seed = 0;
                trial.p[slot].skills.fill(rating);
                trial.p[14].skills.fill(-rating);
                trial.apply(&json!("feint")).unwrap();
                if rating > 0. {
                    assert_eq!(trial.owner, Some(slot));
                    assert_eq!(trial.carry.unwrap().marker, Some(14));
                    let start = trial.p[slot].p;
                    trial.step();
                    assert!(dist(start, trial.p[slot].p) > 0.);
                } else {
                    assert_eq!(trial.owner, Some(14));
                    assert!(trial.carry.is_none());
                }
            }
        }
    }

    #[test]
    fn receiver_timing_and_mobile_ground_pass_use_acceleration() {
        let mut runner = Player::default();
        runner.p = pt(40., 34.);
        runner.v = 8.;
        runner.dx = 4.;
        runner.acceleration = Some(pt(5., 0.));
        let accelerating = runner.predict_stride(1.).x;
        runner.acceleration = Some(pt(-5., 0.));
        assert!(accelerating > 44. && runner.predict_stride(1.).x < 44.);
        let forward = runner.arrival_time(pt(50., 34.));
        runner.dx = 0.;
        let standing = runner.arrival_time(pt(50., 34.));
        runner.dx = -4.;
        assert!(forward < standing && standing < runner.arrival_time(pt(50., 34.)));
        for bounded in [false, true] {
            let mut m = Match::new(42, true, None);
            m.enable_mobile_rules();
            if bounded {
                m.enable_version_two();
            }
            for p in &mut m.p {
                p.p = pt(10., 60.);
            }
            m.p[9].p = pt(40., 34.);
            m.take(9);
            let mut strong = m.clone();
            strong.p[9].skills[AttrId::ShortPassing as usize] = 0.;
            strong.kick(Some(8), pt(60., 34.), 16., false);
            for _ in 0..5 {
                strong.k += 1;
                strong.fly(11);
            }
            assert!((dist(strong.p[9].p, strong.b) - 15.5).abs() < 0.001);
            assert!((strong.flight.unwrap().speed - 15.).abs() < 0.001);
            m.kick(Some(8), pt(60., 34.), 4., false);
            let launch = m.flight.unwrap().speed;
            m.fly(11);
            assert!((launch - m.flight.unwrap().speed - 0.2).abs() < 1e-6);
            for _ in 0..30 {
                m.k += 1;
                m.fly(11);
            }
            assert!(m.loose.is_some() && m.owner.is_none());
            let distance = dist(m.p[9].p, m.b);
            assert!((distance - launch * launch / (2. * TURF_DECELERATION)).abs() < 0.001);
        }
    }

    #[test]
    fn mobile_point_pass_rolls_past_late_receiver_and_can_be_lost() {
        for bounded in [false, true] {
            let mut m = Match::new(42, true, None);
            m.enable_mobile_rules();
            if bounded {
                m.enable_version_two();
            }
            for player in &mut m.p {
                player.p = pt(9., 60.);
            }
            m.p[9].p = pt(40., 34.);
            m.p[8].p = pt(54., 47.);
            m.take(9);
            m.pending = Some(json!({"kind":"ball","options":[],"targets":[{"i":8}]}));
            let pick = m
                .point_options(55., 34.)
                .into_iter()
                .find(|a| a["type"] == "groundToFeet")
                .unwrap();
            m.apply(&pick).unwrap();
            let dest = m.flight.unwrap().dest;
            m.p[14].p = pt(dest.x + 7., dest.y);
            for _ in 0..8 {
                m.k += 1;
                m.fly(11);
                if m.b.x > dest.x + 1. {
                    break;
                }
            }
            assert!(
                m.b.x > dest.x + 1.,
                "bounded={bounded}: ball {:?} target {:?}",
                m.b.x,
                dest.x
            );
            assert_eq!(m.owner, None);
            for _ in 0..5 {
                m.k += 1;
                m.fly(11);
                if m.owner.is_some() {
                    break;
                }
            }
            assert_eq!(m.owner, Some(14));
            if bounded {
                assert_eq!(m.totals[0].completions, 0);
            }
        }
    }

    #[test]
    fn receiver_pick_predicts_motion_and_space_pick_preserves_intent() {
        let mut m = Match::new(42, true, None);
        m.enable_version_two();
        m.enable_mobile_rules();
        m.p[9].p = pt(40., 34.);
        m.p[8].p = pt(54., 34.);
        m.p[8].dx = 4.;
        m.take(9);
        m.pending = Some(json!({"kind":"ball","options":["pass8","lead8"],"targets":[{"i":8}]}));
        let mut targets = Vec::new();
        for skill in [0., 1.] {
            let mut trial = m.clone();
            trial.p[9].skills[AttrId::ShortPassing as usize] = skill;
            trial.p[8].skills[AttrId::BallControl as usize] = skill;
            trial.apply(&json!("pass8")).unwrap();
            targets.push(
                trial
                    .records
                    .last()
                    .unwrap()
                    .execution
                    .as_ref()
                    .unwrap()
                    .intended[0],
            );
        }
        assert!(targets[1] > targets[0] && targets[0] > 54.);
        let mut through = m.clone();
        through.apply(&json!("lead8")).unwrap();
        let intended = through
            .records
            .last()
            .unwrap()
            .execution
            .as_ref()
            .unwrap()
            .intended;
        assert!(intended[0] >= 60.);
        let pick = m
            .point_options(56., 35.)
            .into_iter()
            .find(|a| a["type"] == "groundToFeet")
            .unwrap();
        m.apply(&pick).unwrap();
        assert_eq!(
            m.records
                .last()
                .unwrap()
                .execution
                .as_ref()
                .unwrap()
                .intended,
            [56., 35.]
        );
    }

    #[test]
    fn space_selects_receiver_and_loft_clears_midway_defender() {
        let mut m = Match::new(42, true, None);
        m.p[9].p = pt(20., 34.);
        m.p[8].p = pt(48., 34.);
        m.p[7].p = pt(40., 34.);
        m.take(9);
        m.pending = Some(json!({"kind":"ball","targets":[{"i":7},{"i":8}]}));
        let opts = m.point_options(52., 34.);
        for key in ["groundToFeet", "loftToFeet", "loftThrough"] {
            let action = opts.iter().find(|a| a["type"] == key).unwrap();
            assert_eq!(action["i"], 8);
            let mut trial = m.clone();
            trial.apply(action).unwrap();
            let flight = trial.flight.unwrap();
            assert_eq!(flight.dest.x, 52.);
            trial.b = pt(34., 34.);
            trial.p[12].p = pt(34.5, 34.);
            trial.fly(11);
            assert_eq!(
                trial.owner,
                if key == "groundToFeet" {
                    Some(12)
                } else {
                    None
                }
            );
        }
        assert!(m
            .point_options(47., 34.)
            .iter()
            .all(|a| a["type"] != "loftThrough"));
    }

    #[test]
    fn midfield_and_defence_play_through_both_halves() {
        for slot in [2, 6] {
            let mut game = Match::new(42, true, None);
            game.set_controlled_outfielder(slot).unwrap();
            let mut pick = None;
            let (mut tackles, mut slides) = (0, 0);
            let (mut touches, mut attacking_runs, mut defensive_runs) = (0, 0, 0);
            loop {
                let batch = game.advance(pick.as_ref()).unwrap();
                let Some(d) = batch.decision else { break };
                pick = Some(if d["kind"] == "ball" {
                    assert_eq!(game.owner, Some(slot));
                    touches += 1;
                    json!("auto")
                } else if game.team == 0 {
                    attacking_runs += 1;
                    json!(if attacking_runs % 2 == 0 {
                        "support"
                    } else {
                        "wide"
                    })
                } else {
                    defensive_runs += 1;
                    let offered = d["options"].as_array().unwrap();
                    json!(if tackles <= slides && offered.contains(&json!("tackle")) {
                        tackles += 1;
                        "tackle"
                    } else if offered.contains(&json!("slide")) {
                        slides += 1;
                        "slide"
                    } else if defensive_runs % 2 == 0 {
                        "press"
                    } else {
                        "cover"
                    })
                });
            }
            assert_eq!(game.k, 27001);
            if slot == 2 {
                assert!(tackles > 0 && slides > 0);
            }
            assert!(touches > 0 && attacking_runs > 0 && defensive_runs > 0);
        }
    }

    #[test]
    fn equal_geometry_rewards_higher_pace_passing_and_finishing() {
        let trial = |rating| {
            let mut m = Match::new(42, true, None);
            let mut player = PlayerView::zeroed("striker");
            player.current.fill(goat_fixed::Fixed::from_int(rating));
            m.set_player(9, &player);
            m.take(9);
            m.b = pt(90., 34.);
            m.p[8].p = pt(82., 27.);
            let mut pass = m.clone();
            pass.pass(8);
            m.shoot();
            (
                m.p[9].v,
                pass.flight.unwrap().speed,
                (m.flight.unwrap().dest.y - 34.).abs(),
            )
        };
        let low = trial(10);
        let high = trial(90);
        assert!(high.0 > low.0 && high.1 > low.1 && high.2 < low.2);
    }

    #[test]
    fn vision_opens_long_and_wide_passing_lanes() {
        let mut m = Match::new(42, true, None);
        let i = m.controlled;
        m.p[i].p = pt(48., 34.);
        m.take(i);
        for skill in [-1., 1.] {
            m.p[i].skills[AttrId::Vision as usize] = skill;
            let far = pt(88., 34.);
            let wide = pt(45., 52.);
            assert_eq!(m.sees(i, far), skill > 0.);
            assert_eq!(m.sees(i, wide), skill > 0.);
            assert!(m.sees(i, pt(42., 34.)));
            m.pending = Some(json!({"kind":"ball","targets":[{"i":8}]}));
            m.p[8].p = pt(83., 34.);
            assert_eq!(
                m.point_options(far.x, far.y)
                    .iter()
                    .any(|a| a["type"] == "loftThrough"),
                skill > 0.
            );
        }
    }
    #[test]
    fn lead_on_either_wing_direction() {
        let mut m = Match::new(42, true, None);
        for k in [0, 13500] {
            m.k = k;
            m.b = pt(m.x(0, 46.7), 31.6);
            m.p[m.controlled].p = m.b;
            m.owner = Some(m.controlled);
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
        assert_eq!(first.frames.len(), 177);
        assert!(m.advance(Some(&json!("pass9"))).is_err());
        assert!(m.point_options(f64::NAN, 10.).is_empty());
        assert_eq!(m.advance(None).unwrap().decision, first.decision);
        let receiver = first.decision.as_ref().unwrap()["targets"][0]["i"]
            .as_u64()
            .unwrap() as usize;
        let dest = m.p[receiver].p;
        let pick = m.point_options(dest.x, dest.y).remove(0);
        assert_eq!(pick["i"], receiver);
        assert!(!m.advance(Some(&pick)).unwrap().frames.is_empty());
    }
}

#[cfg(test)]
mod wide_training_tests {
    use super::*;

    #[test]
    fn match_reaches_full_time_and_wide_cross_reaches_a_result() {
        let mut full = Match::new(42, false, None);
        let full_batch = full.advance(None).unwrap();
        assert_eq!(full_batch.frames.len(), 27001);
        let mut wide = Match::new(42, true, None);
        wide.enable_wide_training(false, false);
        let opening = wide.advance(None).unwrap();
        assert!(opening.decision.unwrap()["options"]
            .as_array()
            .unwrap()
            .contains(&json!("cross9")));
        let mut batch = wide.advance(Some(&json!("cross9"))).unwrap();
        assert!(batch.frames.iter().any(|f| f.owner.is_none()));
        while !batch.finished {
            let pick = batch.decision.as_ref().map(|d| {
                if d["kind"] == "ball" {
                    json!("auto")
                } else {
                    d["options"][0].clone()
                }
            });
            batch = wide.advance(pick.as_ref()).unwrap();
        }
        assert!(!wide.can_continue_training());
    }

    #[test]
    fn same_opening_different_pressure_and_inside_lane() {
        let start = |defend, cover| {
            let mut m = Match::new(42, true, None);
            m.enable_wide_training(defend, cover);
            let batch = m.advance(None).unwrap();
            (m, batch)
        };
        let (mut defend, first) = start(true, false);
        let (mut attack, other) = start(false, false);
        assert_eq!(first.frames[0].xy, other.frames[0].xy);
        assert_eq!(defend.seed, attack.seed);
        assert_eq!(
            other.decision.unwrap()["targets"].as_array().unwrap().len(),
            2
        );
        let mut cover = defend.clone();
        let press_frames = defend.advance(Some(&json!("press"))).unwrap().frames;
        let cover_frames = cover.advance(Some(&json!("cover"))).unwrap().frames;
        let gap = |f: &Frame| (f.xy[28] - f.xy[44]).hypot(f.xy[29] - f.xy[45]);
        let n = press_frames.len().min(cover_frames.len()).min(6) - 1;
        assert!(gap(&press_frames[n]) + 1. < gap(&cover_frames[n]));
        assert!(cover_frames[n].xy[29] > press_frames[n].xy[29] + 1.);
        let mirrored = attack.advance(Some(&json!("auto"))).unwrap();
        assert_eq!(press_frames[n].xy, mirrored.frames[n].xy);
        let mirrored_cover = start(false, true).0.advance(Some(&json!("auto"))).unwrap();
        assert_eq!(cover_frames[n].xy, mirrored_cover.frames[n].xy);
    }
}

#[cfg(test)]
mod version_two_tests {
    use super::*;

    #[test]
    fn movement_reads_one_snapshot() {
        let mut a = Match::new(42, false, None);
        a.enable_version_two();
        a.headless_ticks(95).unwrap();
        let mut b = a.clone();
        a.move_in_order(14, 0..22);
        b.move_in_order(14, (0..22).rev());
        assert_eq!(
            serde_json::to_vec(&a).unwrap(),
            serde_json::to_vec(&b).unwrap()
        );
    }

    #[test]
    fn checkpoint_during_pass_discards_abandoned_resolution() {
        let mut game = Match::new(42, false, None);
        game.enable_version_two();
        game.kickoff(0);
        game.pass(8);
        let checkpoint = serde_json::to_vec(&game).unwrap();
        game.take(8);
        assert_eq!(game.totals[0].completions, 1);
        game = serde_json::from_slice(&checkpoint).unwrap();
        game.take(15);
        assert_eq!(game.totals[0].attempts, 1);
        assert_eq!(game.totals[0].completions, 0);
        assert_eq!(game.records.len(), 2);
        assert_eq!(game.records[1].controller, Some(15));
        assert_eq!(game.records[0].action, game.records[1].action);
    }
}

#[cfg(test)]
mod referee_tests {
    use super::*;

    #[test]
    fn a_second_caution_removes_player_and_counts_one_more_foul() {
        let mut game = Match::new(42, false, None);
        game.enable_version_two();
        game.confirm_foul(14, true);
        game.confirm_foul(14, true);
        assert!(!game.active(14));
        assert_eq!(
            (
                game.totals[1].fouls,
                game.totals[1].yellow,
                game.totals[1].red
            ),
            (2, 2, 1)
        );
    }

    #[test]
    fn credited_time_excludes_contested_and_dead_intervals() {
        let mut game = Match::new(42, false, None);
        game.enable_version_two();
        game.change_credit(Some(0));
        game.k = 60;
        game.change_credit(Some(1));
        game.k = 100;
        game.change_credit(None);
        game.k = 125;
        game.change_credit(None);
        game.k = 175;
        assert_eq!(
            (
                game.totals[0].controlled_ticks,
                game.totals[1].controlled_ticks
            ),
            (60, 40)
        );
    }

    #[test]
    fn release_snapshot_and_direct_restart_exemption() {
        let mut game = Match::new(42, false, None);
        game.enable_version_two();
        game.kickoff(0);
        game.p[8].p = pt(104.9, 33.);
        game.pass(8);
        assert_ne!(game.offside_candidates & (1 << 8), 0);
        for restart in [Restart::Throw, Restart::GoalKick, Restart::Corner] {
            game.take(9);
            game.restart_play(restart);
            assert_eq!(game.offside_candidates, 0);
            game.take(7);
            game.pass(8);
            assert_ne!(game.offside_candidates & (1 << 8), 0);
        }
    }
}

#[cfg(test)]
mod passage_tests {
    use super::*;

    fn central(seed: u32) -> Option<Match> {
        let mut m = Match::new(seed, true, None);
        m.enable_version_two();
        let (a, b, c, d) = (8, 9, 14, 18);
        for (i, p) in m.p.iter_mut().enumerate() {
            p.p = pt(if i < 11 { 5. } else { 99. }, 60.);
        }
        m.p[a].p = pt(40., 34.);
        m.p[b].p = pt(50., 34.);
        m.take(a);
        m.k = (23 * 60 + 14) * 5;
        m.pass(b);
        for _ in 0..10 {
            m.k += 1;
            m.fly(11);
            if m.owner.is_some() {
                break;
            }
        }
        assert_eq!(m.owner, Some(b));
        for _ in 0..10 {
            let before = m.p[b].p;
            m.p[b].p.x += 0.7;
            m.track_carry(Some(before));
            m.k += 1;
        }
        m.b = m.p[b].p;
        m.close_carry();
        m.p[c].p = pt(m.b.x + 0.5, m.b.y);
        m.k = (23 * 60 + 18) * 5;
        m.feint().unwrap();
        if m.records.last()?.incident != Incident::FeintFailed {
            return None;
        }
        assert_eq!(m.owner, Some(b));
        m.k = (23 * 60 + 20) * 5;
        m.pending = m.decision();
        m.apply(&json!("takeOn")).unwrap();
        if m.owner != Some(c) {
            return None;
        }
        m.k = (23 * 60 + 22) * 5;
        m.p[a].p = pt(m.b.x - 4., m.b.y);
        m.p[d].p = pt(m.b.x - 12., m.b.y);
        m.p[b].p.y += 5.;
        m.pass(d);
        for _ in 0..10 {
            m.k += 1;
            m.fly(0);
            if m.owner.is_some() {
                break;
            }
        }
        assert_eq!(m.owner, Some(a));
        Some(m)
    }

    #[test]
    fn replay_central_passage_against_independent_counts() {
        let m = central(3).expect("seed 3 must retain the failed feint and lose the take-on");
        let oracle: Value =
            serde_json::from_str(include_str!("../tests/fixtures/report_oracles.json")).unwrap();
        for (team, key) in [(0, "blue"), (1, "red")] {
            let expected = &oracle["central_sequence"][key];
            assert_eq!(expected["passes"], m.totals[team].attempts);
            assert_eq!(expected["completed"], m.totals[team].completions);
        }
        let get = |kind| m.records.iter().find(|r| r.incident == kind).unwrap();
        let distance = oracle["central_sequence"]["blue"]["carry_metres"]
            .as_u64()
            .unwrap() as u32;
        assert_eq!(
            get(Incident::CarryEnded {
                centimetres: distance * 100
            })
            .actor,
            Some(9)
        );
        assert_eq!(get(Incident::FeintFailed).controller, Some(9));
        let lost = get(Incident::TakeOnLost);
        assert_eq!(lost.controller, Some(14));
        assert_eq!(get(Incident::TackleWon).action, lost.action);
        let interception = get(Incident::Interception);
        assert_eq!(interception.actor, Some(8));
        assert_eq!(
            m.records
                .iter()
                .rfind(|r| r.incident == Incident::PassPlayed)
                .unwrap()
                .action,
            interception.action
        );
    }
}

#[cfg(test)]
mod transition_tests {
    use super::*;

    #[test]
    fn velocity_observation_age_and_workload_change_arrival() {
        let mut game = Match::new(42, false, None);
        game.enable_version_two();
        game.k = 200;
        let target = pt(60., 34.);
        game.p[13].p = pt(50., 34.);
        game.p[13].dx = 4.;
        game.p[13].observation = Some((200, target));
        game.p[14] = game.p[13];
        game.p[14].dx = -4.;
        assert!(game.arrival(13, target) < game.arrival(14, target));
        game.p[14] = game.p[13];
        game.p[14].observation = Some((182, target));
        assert!(game.arrival(13, target) < game.arrival(14, target));
        game.p[14] = game.p[13];
        game.p[14].fatigue = 1.;
        assert!(game.arrival(13, target) < game.arrival(14, target));
    }

    #[test]
    fn central_screen_opens_only_after_the_holding_player_runs_beyond() {
        for tick in [500, 14500] {
            let mut root = Match::new(42, true, None);
            root.enable_version_two();
            root.set_controlled_outfielder(6).unwrap();
            root.k = tick;
            for i in 0..22 {
                root.p[i].p = pt(root.x(0, if i < 11 { 25. } else { 85. }), 60.);
            }
            root.p[6].p = pt(root.x(0, 51.), 34.);
            root.p[7].p = pt(root.x(0, 57.), 34.);
            root.p[20].p = pt(root.x(0, 46.), 34.);
            root.take(7);
            root.pending = root.decision();
            let branch = |choice: &str| {
                let mut m = root.clone();
                m.apply(&json!(choice)).unwrap();
                for _ in 0..16 {
                    m.players(17);
                    m.k += 1;
                }
                // The identical heavy touch reaches the same opponent in both branches.
                m.p[17].p = pt(m.x(0, 57.), 34.);
                m.take(17);
                let outlet = pt(m.x(0, 46.), 34.);
                let clearance = m.clearance(m.b, outlet, 0.);
                (clearance, m.p[6].p, m.totals)
            };
            let (hold, h, totals) = branch("hold");
            let (run, r, other) = branch("runBeyond");
            assert!(hold < 0.3 && run > hold + 1., "tick {tick}: {hold} {run}");
            assert!((h.x - r.x).abs() > 7.);
            assert_eq!(totals, other);
        }
    }
}

#[cfg(test)]
mod mobile_regressions {
    use super::*;

    #[test]
    fn kickoff_is_a_ground_pass_into_own_half_before_carrier_ai_moves() {
        for (tick, team, restart) in [(0, 0, false), (450, 1, false), (80, 1, true), (600, 0, true)] {
            let mut game = Match::new(1, true, None);
            game.enable_version_two();
            game.enable_mobile_rules();
            game.enable_short_clock();
            game.enable_kickoff_pass(0);
            game.k = tick;
            if restart {
                game.team = 1 - team;
                game.pause = 1;
            }
            let kickoff = game.advance_limit(None, 1).unwrap();
            assert!(kickoff.frames[0].reset);
            assert_eq!(kickoff.frames[0].xy[44..], [52.5, 34.]);
            assert!(kickoff.decision.is_none());
            let f = game.flight.unwrap();
            let receiver = team * 11 + 7;
            assert_eq!((f.from, f.target), (team * 11 + 9, Some(receiver)));
            assert!(!f.lofted && !f.through);
            assert!(game.x(team, f.dest.x) < 52.5);
            let pass = game.records.last().unwrap();
            assert_eq!(pass.incident, Incident::PassPlayed);
            assert_eq!(pass.position, [52.5, 34.]);
            let action = pass.action;

            // A checkpoint immediately after placement must resume in flight.
            let mut resumed: Match = serde_json::from_value(serde_json::to_value(&game).unwrap()).unwrap();
            let mut previous = 52.5;
            for _ in 0..7 {
                let live = resumed.advance_limit(None, 1).unwrap();
                let next = resumed.x(team, live.frames[0].xy[44] as f64);
                assert!(next < previous && !live.frames[0].reset);
                previous = next;
                if resumed.owner.is_some() {
                    break;
                }
            }
            assert_eq!(resumed.owner, Some(receiver));
            assert!(resumed.records.iter().any(|e| e.action == action
                && e.incident == Incident::PassCompleted && e.controller == Some(receiver)));
        }
    }

    #[test]
    fn kickoff_replaces_dismissed_taker_and_midfielders() {
        let mut game = Match::new(2, true, None);
        game.enable_version_two();
        game.enable_kickoff_pass(0);
        for i in [9, 7, 6] {
            game.dismissed[i] = true;
        }
        game.kickoff(0);
        let f = game.flight.unwrap();
        let target = f.target.unwrap();
        assert!(game.active(f.from) && game.active(target));
        assert_ne!(f.from, target);
        assert_ne!(target, game.goalkeeper(0));
        assert_eq!((f.start.x, f.start.y), (52.5, 34.));
        assert!(f.dest.x < f.start.x);
    }

    #[test]
    fn kickoff_reset_only_marks_the_placement_tick() {
        for bounded in [false, true] {
            let mut game = Match::new(1, false, None);
            if bounded {
                game.enable_version_two();
            }
            game.enable_mobile_rules();
            game.enable_short_clock();
            let initial = game.advance_limit(None, 2).unwrap();
            assert!(initial.frames[0].reset);
            assert!(!initial.frames[1].reset);

            // Keep the kickoff and its follow-up in separate batches. The
            // caption survives the placement, but play must interpolate again.
            game.pause = game.goal_pause_ticks();
            let pause = game.advance_limit(None, game.pause).unwrap();
            let kickoff = pause.frames.last().unwrap();
            assert!(kickoff.reset);
            assert!(kickoff.caption.ends_with("Giao bóng"));
            let live = game.advance_limit(None, 2).unwrap();
            assert_eq!(live.frames[0].caption, kickoff.caption);
            assert!(live.frames.iter().all(|f| !f.reset));
            assert_ne!(live.frames[0].xy, kickoff.xy);
        }
    }

    #[test]
    fn clock_freezes_across_a_dead_ball_at_the_half_boundary() {
        for bounded in [false, true] {
            let mut m = Match::new(42, false, None);
            if bounded {
                m.enable_version_two();
            }
            m.enable_mobile_rules();
            m.enable_short_clock();
            m.kickoff(0);
            m.k = 448;
            m.stop(Restart::Throw);
            assert_eq!(m.pause, 4);
            assert!(m.frame().reset);
            for _ in 0..4 {
                m.k += 1;
                m.simulate_tick();
                assert_eq!(m.display_clock(m.k), [1, 448 * 30]);
            }
            assert_eq!(m.pause, 0);
            m.k += 1;
            m.simulate_tick();
            assert_eq!(m.display_clock(m.k), [1, 449 * 30]);
            m.k += 1;
            m.simulate_tick();
            assert_eq!(m.display_clock(m.k), [2, 0]);
        }
    }

    #[test]
    fn defensive_choice_steps_back_four_forward_and_goal_frame_expires() {
        for bounded in [true, false] {
            for k in [30, 14000] {
                let mut m = Match::new(42, false, None);
                if bounded {
                    m.enable_version_two();
                }
                m.enable_mobile_rules();
                m.controlled = 2;
                m.k = k;
                let d = m.dir(0);
                for i in 1..=4 {
                    m.p[i].p.x = m.x(0, 25.);
                    m.p[i].dx = 0.;
                }
                m.p[20].p = pt(m.x(0, 32.), m.p[2].p.y);
                m.take(20);
                m.interactive = true;
                m.pending = m.decision();
                m.apply(&json!("offsideTrap")).unwrap();
                let before = m.p[2].p.x;
                m.players(2);
                for i in 1..=4 {
                    assert!((m.p[i].p.x - before) * d > 0.);
                }
                m.pause = m.goal_pause_ticks();
                assert!(m.frame().goal);
                m.kickoff(0);
                assert!(!m.frame().goal);
                assert!(m.trap_line.is_none());
            }
        }
    }

    #[test]
    fn defender_recovers_toward_own_goal_even_as_assigned_presser() {
        for bounded in [false, true] {
            for k in [30, 14000] {
                let mut m = Match::new(42, true, None);
                if bounded {
                    m.enable_version_two();
                }
                m.enable_mobile_rules();
                m.k = k;
                m.controlled = 2;
                let d = m.dir(0);
                m.p[2].p = pt(52., 34.);
                m.p[2].dx = 4. * d;
                m.p[20].p = pt(52. + 12. * d, 34.);
                m.take(20);
                m.pending = Some(json!({"kind":"move","options":["press","cover"]}));
                m.apply(&json!("cover")).unwrap();
                for _ in 0..4 {
                    let before = m.p[2].p;
                    m.move_in_order(2, std::iter::once(2));
                    assert!((m.p[2].p.x - before.x) * d < 0.);
                    m.k += 1;
                }
            }
        }
    }

    #[test]
    fn ai_attempts_more_shots_in_short_games() {
        for bounded in [false, true] {
            let mut sums = [0usize; 2];
            for seed in 0..64 {
                for rules in [false, true] {
                    let mut m = Match::new(seed, false, None);
                    if bounded {
                        m.enable_version_two();
                    }
                    // Equal physical duration isolates the shooting choice from extra live ticks.
                    m.enable_short_clock();
                    m.mobile_rules = rules;
                    for _ in 0..900 {
                        m.simulate_tick();
                        m.finish_tick(m.end_tick());
                        if m.finished {
                            break;
                        }
                    }
                    sums[usize::from(rules)] += m.shots.iter().sum::<usize>();
                }
            }
            println!("64 seeds, v2={bounded}: shots {sums:?}");
            assert!(sums[1] > sums[0]);
        }
    }
}
