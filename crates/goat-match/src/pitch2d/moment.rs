//! A short, externally played passage inside a guarded mobile exhibition.
//! Only the accepted command is replayed. Prediction never advances the live AI.
use super::*;

const HALF: usize = 45 * 60 * 240;
const STEP: usize = 48;
const MAX_STEPS: usize = 10 * 240;
const NORMAL: usize = 30 * STEP;
const RADIUS: f64 = 0.11;

#[derive(Deserialize)]
struct Pose {
    slot: usize,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ball {
    x: f64,
    y: f64,
    z: f64,
    vx: f64,
    vy: f64,
    last_touch: usize,
    #[serde(default)]
    vz: f64,
}

#[derive(Deserialize)]
struct ResultData {
    steps: usize,
    outcome: String,
    players: [Pose; 3],
    ball: Ball,
    shot: bool,
}

impl Match {
    /// Inclusive sequence-tick range, and its actual duration in 1/240 s.
    pub fn moment_spans(&self) -> &[[usize; 3]] {
        &self.moment_spans
    }

    // Replace compressed ticks with live time. A partial last compressed tick
    // is clamped at the whistle; the next half starts with zero residual debt.
    pub(super) fn moment_extension(&self, half: usize) -> usize {
        let mut debt = [0usize; 2];
        let base = self.regulation_half() + self.lost_ticks[0];
        for &[first, last, steps] in &self.moment_spans {
            let period = usize::from(first > base + debt[0].div_ceil(NORMAL));
            debt[period] += (last + 1 - first) * NORMAL - steps;
        }
        debt[half].div_ceil(NORMAL)
    }

    // The possession ledger counts sequence ticks. A delegated passage
    // credits the striker's team until its single terminal event.
    pub(super) fn possession_units(&self, ticks: [usize; 2]) -> [usize; 2] {
        if self.moment_spans.is_empty() {
            return ticks;
        }
        let mut units = ticks.map(|t| t * NORMAL);
        let team = self.controlled / 11;
        for &[first, last, steps] in &self.moment_spans {
            units[team] = units[team].saturating_sub((last + 1 - first) * NORMAL - steps);
        }
        units
    }

    pub(super) fn near_whistle(&self, ticks: usize) -> bool {
        if self.moment_spans.is_empty() {
            return self.k % self.regulation_half() >= self.regulation_half() - ticks;
        }
        self.moment_clock(self.k)[1] + ticks * NORMAL >= HALF
    }

    pub(super) fn moment_clock(&self, tick: usize) -> [usize; 2] {
        let second = tick >= self.half_end();
        let base = if second { self.half_end() } else { 0 };
        let dead: usize = self
            .dead_spans
            .iter()
            .map(|&[a, b]| (b.min(tick) + 1).saturating_sub(a.max(base + 1)))
            .sum();
        let mut units = (tick - base - dead) * NORMAL;
        for &[first, last, steps] in &self.moment_spans {
            if first <= base || first > tick {
                continue;
            }
            let count = last.min(tick) + 1 - first;
            units -= count * NORMAL - steps.min(count * STEP);
        }
        [1 + usize::from(second), units.min(HALF)]
    }

    fn moment_slots(&self) -> Result<[usize; 3], &'static str> {
        if !self.bounded
            || !self.mobile_rules
            || self.clock_scale() != 30
            || self.training
            || self.drill.is_some()
            || self.finished
            || self.pause != 0
            || self.owner != Some(self.controlled)
            || self.pending.as_ref().is_none_or(|d| d["kind"] != "ball")
            || self.moment_clock(self.k)[1] + MAX_STEPS >= HALF
        {
            return Err("No live attacking decision");
        }
        let goal = self.goal();
        if dist(self.b, goal) > 30.0 {
            return Err("Too far from goal");
        }
        let opponent = 1 - self.team;
        let keeper = self.goalkeeper(opponent);
        let defender = (opponent * 11..opponent * 11 + 11)
            .filter(|&i| {
                let p = self.p[i].p;
                self.active(i)
                    && i != keeper
                    && dist(self.b, p) <= 8.
                    && (goal.x - self.b.x) * (p.x - self.b.x)
                        + (goal.y - self.b.y) * (p.y - self.b.y)
                        > 0.
            })
            .min_by(|&a, &b| dist(self.b, self.p[a].p).total_cmp(&dist(self.b, self.p[b].p)))
            .ok_or("No nearby defender")?;
        Ok([self.controlled, defender, keeper])
    }

    fn forecast(&self, slot: usize, sample: usize) -> Point {
        let a = self.p[slot];
        if sample == 0 || !self.active(slot) {
            return a.p;
        }
        // Continue the visible stride, then coast to a stop over two seconds.
        let seconds = (sample as f64 / 5.).min(2.);
        let p = a.predict_stride(seconds * (1. - seconds / 4.));
        pt(round(p.x), round(p.y))
    }

    pub fn begin_moment(&self) -> Result<Value, &'static str> {
        let _math = math::enter(self.portable_math);
        let slots = self.moment_slots()?;
        let [attacker, defender, keeper] = slots;
        let [half, clock] = self.moment_clock(self.k);
        let mut players = Vec::new();
        let mut background = Vec::new();
        for (slot, a) in self.p.iter().enumerate() {
            let skill = |id: AttrId| (a.skills[id as usize] * 49. + 50.).round() as i32;
            let yaw = if math::hypot(a.dx, a.dy) > 0.3 {
                math::atan2(a.dy, a.dx).to_degrees()
            } else {
                self.head(slot) as f64
            };
            players.push(json!({"slot":slot,"id":self.identities[slot],"active":self.active(slot),
                "x":a.p.x,"y":a.p.y,"vx":a.dx,"vy":a.dy,"yaw":yaw,
                "ratings":{"sprintSpeed":skill(AttrId::SprintSpeed),"acceleration":skill(AttrId::Acceleration),
                "agility":skill(AttrId::Agility),"balance":skill(AttrId::Balance),
                "closeControl":skill(AttrId::CloseControl),"ballControl":skill(AttrId::BallControl),
                "finishing":skill(AttrId::Finishing),"curve":skill(AttrId::Curve),
                "longShots":skill(AttrId::LongShots),"shotPower":skill(AttrId::ShotPower)}}));
            if !slots.contains(&slot) && self.active(slot) {
                let mut xy = Vec::with_capacity(102);
                for sample in 0..=MAX_STEPS / STEP {
                    let p = self.forecast(slot, sample);
                    xy.extend([p.x, p.y]);
                }
                background.push(json!({"slot":slot,"xy":xy}));
            }
        }
        let a = self.p[attacker];
        Ok(
            json!({"tick":self.k,"half":half,"direction":self.dir(self.team) as i32,"clock240":clock,
            "attacker":attacker,"defender":defender,"keeper":keeper,"players":players,"background":background,
            "score":self.score,"ball":{"x":self.b.x,"y":self.b.y,"z":RADIUS,"vx":a.dx,"vy":a.dy,"vz":0,
            "owner":attacker,"lastTouch":attacker,"spin":[0,0,0]}}),
        )
    }

    pub fn resolve_moment(&mut self, result: &Value) -> Result<Value, &'static str> {
        let _math = math::enter(self.portable_math);
        let slots = self.moment_slots()?;
        let data: ResultData =
            serde_json::from_value(result.clone()).map_err(|_| "Invalid moment fields")?;
        let mut next = self.clone();
        let ack = next.commit_moment(slots, data)?;
        *self = next;
        Ok(ack)
    }

    fn commit_moment(
        &mut self,
        slots: [usize; 3],
        data: ResultData,
    ) -> Result<Value, &'static str> {
        let [attacker, defender, keeper] = slots;
        let ResultData {
            steps,
            outcome,
            players,
            ball,
            shot,
        } = data;
        if !(1..=MAX_STEPS).contains(&steps)
            || (!shot && steps > 1440)
            || !slots.contains(&ball.last_touch)
            || !(-3.0..=108.).contains(&ball.x)
            || !(-3.0..=71.).contains(&ball.y)
            || !(0.0..=30.).contains(&ball.z)
            || math::hypot(ball.vx, ball.vy) > 65.
            || ball.vz.abs() > 65.
            || dist(self.b, pt(ball.x, ball.y)) > 3. + 65. * steps as f64 / 240.
        {
            return Err("Invalid moment duration or ball");
        }
        let start = self.k;
        let ticks = steps.div_ceil(STEP);
        self.moment_spans.push([start + 1, start + ticks, steps]);
        self.pending = None;
        self.change_credit(Some(self.team));
        self.k += ticks;
        self.sub_tick_ms = (((steps - 1) % STEP + 1) * 1000 / 240) as u16;
        self.movement = None;
        self.carry = None;
        let before = self.p[attacker].p;
        for slot in 0..22 {
            if !self.active(slot) {
                continue;
            }
            let previous = self.p[slot];
            let (position, vx, vy) = if slots.contains(&slot) {
                let pose = players
                    .iter()
                    .find(|p| p.slot == slot)
                    .ok_or("Missing moment actor")?;
                let position = pt(pose.x, pose.y);
                if !(-3.0..=108.).contains(&pose.x)
                    || !(-3.0..=71.).contains(&pose.y)
                    || math::hypot(pose.vx, pose.vy) > 20.
                    || dist(position, previous.p) > steps as f64 / 20. + 3.
                {
                    return Err("Invalid moment pose");
                }
                (position, pose.vx, pose.vy)
            } else {
                let index = ticks - 1;
                let a = self.forecast(slot, index);
                let b = self.forecast(slot, index + 1);
                let u = (steps - index * STEP) as f64 / STEP as f64;
                (
                    pt(a.x + (b.x - a.x) * u, a.y + (b.y - a.y) * u),
                    (b.x - a.x) * 5.,
                    (b.y - a.y) * 5.,
                )
            };
            let p = &mut self.p[slot];
            p.p = position;
            p.dx = vx;
            p.dy = vy;
            p.acceleration = None;
            let delta = if dist(previous.p, position) > 0.82 * previous.v * steps as f64 / 240. {
                0.00038 * (1. - 0.4 * p.skills[AttrId::Stamina as usize])
            } else {
                -0.00018
            };
            p.fatigue = (p.fatigue + delta * steps as f64 / STEP as f64).clamp(0., 1.);
        }
        self.b = self.p[attacker].p;
        self.track_carry(Some(before));
        self.close_carry();
        let at_contact = pt(ball.x, ball.y);
        self.b = at_contact;
        let mut contact = self.frame();
        contact.height = ball.z;
        let side = ball.y <= -RADIUS + 0.00001 || ball.y >= 68. + RADIUS - 0.00001;
        let end = self.x(self.team, ball.x) >= 105. + RADIUS - 0.00001;
        let goal = end && (ball.y - 34.).abs() < 3.66 - RADIUS && ball.z < 2.44 - RADIUS;
        let last = ball.last_touch;
        let team = self.team;
        if (side || end || self.x(team, ball.x) <= -RADIUS)
            && !matches!(outcome.as_str(), "goal" | "out")
        {
            return Err("Ball crossed line");
        }
        if shot {
            self.change_credit(None);
            self.shots[team] += 1;
            self.next_action += 1;
            // Unity freezes the shooter on release. Use that pose as the
            // best available origin instead of recording a shot from the net.
            self.b = self.p[attacker].p;
            self.record(
                self.next_action,
                team,
                Some(attacker),
                None,
                Incident::ShotTaken,
            );
            self.touch(attacker, TouchKind::Kick);
            self.b = at_contact;
            if last == defender {
                self.touch(last, TouchKind::Block);
                self.record(
                    self.next_action,
                    1 - team,
                    Some(last),
                    None,
                    Incident::Block,
                );
            } else if last == keeper {
                self.touch(last, TouchKind::Parry);
                if outcome != "keeper" {
                    self.record(
                        self.next_action,
                        1 - team,
                        Some(last),
                        None,
                        Incident::KeeperParry,
                    );
                }
            }
            if goal || last == keeper {
                self.record(
                    self.next_action,
                    team,
                    Some(attacker),
                    None,
                    Incident::ShotOnTarget,
                );
            }
        }
        let action = self.next_action;
        if !shot && matches!(outcome.as_str(), "goal" | "out") {
            self.touch(last, TouchKind::Control);
        }
        match outcome.as_str() {
            "goal" if goal => {
                self.change_credit(None);
                self.owner = None;
                self.record(action, team, Some(attacker), None, Incident::GoalAwarded);
                self.score[team] += 1;
                self.note("VÀO!", "goal");
                self.pause = self.goal_pause_ticks();
            }
            "out" if !goal && (side || end) => {
                if shot && last == attacker {
                    self.record(action, team, Some(attacker), None, Incident::Miss);
                }
                if side {
                    self.team = 1 - last / 11;
                    self.b.x = self.b.x.clamp(0., 105.);
                    self.stop(Restart::Throw);
                } else {
                    self.stop(if last == attacker {
                        Restart::GoalKick
                    } else {
                        Restart::Corner
                    });
                }
            }
            "keeper" | "tackle" => {
                let receiver = if outcome == "keeper" {
                    keeper
                } else {
                    defender
                };
                if receiver != last || dist(self.p[receiver].p, self.b) > 3.5 {
                    return Err("Invalid defending touch");
                }
                if !shot {
                    self.next_action += 1;
                }
                if receiver == keeper || !shot {
                    self.record(
                        self.next_action,
                        1 - team,
                        Some(receiver),
                        Some(receiver),
                        if receiver == keeper {
                            Incident::KeeperClaim
                        } else {
                            Incident::TackleWon
                        },
                    );
                }
                self.take(receiver);
                self.b = pt(ball.x, ball.y);
                if receiver == keeper {
                    self.handling = Some((receiver, self.k));
                }
                self.note(
                    if receiver == keeper {
                        "Thủ môn bắt bóng"
                    } else {
                        "Trung vệ cắt bóng"
                    },
                    "",
                );
            }
            "carry" | "shoot"
                if !shot && last == attacker && dist(self.p[attacker].p, self.b) < 2. =>
            {
                if outcome == "shoot" {
                    self.shoot()
                } else {
                    self.touch(attacker, TouchKind::Control);
                }
            }
            "loose" => self.spill_control(last, pt(ball.vx, ball.vy)),
            _ => return Err("Invalid moment outcome"),
        }
        if shot {
            self.record(
                action,
                team,
                Some(attacker),
                self.owner,
                Incident::ActionEnded,
            );
        }
        self.review_advantage();
        let mut ack = self.cursor_state(self.k).ok_or("Invalid match")?;
        ack["contactFrame"] = json!(contact);
        ack["clock240"] = json!(self.moment_clock(self.k)[1]);
        ack["score"] = json!(self.score);
        ack["events"] = json!(std::mem::take(&mut self.events));
        self.k += 1;
        ack["digest"] = json!(self.state_digest().map_err(|_| "Invalid state")?);
        Ok(ack)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup(tick: usize) -> Match {
        let mut game = Match::new(2, true, None);
        game.enable_version_two();
        game.enable_mobile_rules();
        game.enable_short_clock();
        game.enable_portable_math();
        game.k = tick;
        let x = game.x(0, 86.);
        game.p[9].p = pt(x, 34.);
        game.p[13].p = pt(game.x(0, 90.), 34.);
        game.p[11].p = pt(game.x(0, 104.), 34.);
        game.take(9);
        game.pending = Some(json!({"kind":"ball","options":["shoot","auto"]}));
        game
    }

    fn handoff(game: &Match, steps: usize) -> Value {
        let snapshot = game.begin_moment().unwrap();
        let players: Vec<_> = [9, 13, 11]
            .into_iter()
            .map(|i: usize| snapshot["players"][i].clone())
            .collect();
        json!({"players":players,"ball":snapshot["ball"],"steps":steps,"outcome":"carry","shot":false})
    }

    #[test]
    fn timeline_uses_physics_steps_once_in_each_half() {
        for start in [377, 755] {
            for steps in [1, 48, 49, 1200, 1440, 2400] {
                let mut game = setup(start);
                let before = game.begin_moment().unwrap();
                assert_eq!(before["background"].as_array().unwrap().len(), 19);
                let mut cmd = handoff(&game, steps);
                if steps > 1440 {
                    cmd["outcome"] = json!("keeper");
                    cmd["shot"] = json!(true);
                    cmd["ball"]["x"] = cmd["players"][2]["x"].clone();
                    cmd["ball"]["lastTouch"] = json!(11);
                }
                let original = game.state_digest().unwrap();
                let mut replay: Match = serde_json::from_value(json!(game)).unwrap();
                assert_eq!(original, replay.state_digest().unwrap());
                let ack = game.resolve_moment(&cmd).unwrap();
                let end = start + steps.div_ceil(STEP);
                assert_eq!(ack["endTick"], end);
                assert_eq!(
                    game.possession_units([end - start + 1, 1]),
                    [NORMAL + steps, NORMAL]
                );
                assert_eq!(
                    ack["clock240"],
                    before["clock240"].as_u64().unwrap() + steps as u64
                );
                assert_eq!(ack["frames"][0]["clock240"], ack["clock240"]);
                assert_eq!(ack, replay.resolve_moment(&cmd).unwrap());
                assert!(game.resolve_moment(&cmd).is_err());
                assert_eq!(ack["digest"], game.state_digest().unwrap());
                let batch = game.advance(None).unwrap();
                assert_eq!(
                    batch.frames[0].clock240,
                    Some(ack["clock240"].as_u64().unwrap() as usize + NORMAL)
                );
                replay.headless_batch(None).unwrap();
                assert_eq!(game.state_digest().unwrap(), replay.state_digest().unwrap());
            }
        }
    }

    #[test]
    fn background_uses_only_elapsed_samples_without_changing_live_state() {
        let mut game = setup(377);
        game.p[0].p = pt(45., 20.);
        game.p[0].dx = 4.;
        game.p[0].dy = -2.;
        let digest = game.state_digest().unwrap();
        let begin = game.begin_moment().unwrap();
        assert_eq!(begin, game.begin_moment().unwrap());
        assert_eq!(digest, game.state_digest().unwrap());
        let xy = &begin["background"][0]["xy"];
        assert_eq!(xy.as_array().unwrap().len(), 102);
        let ack = game.resolve_moment(&handoff(&game, 49)).unwrap();
        for i in 0..2 {
            let a = xy[2 + i].as_f64().unwrap();
            let b = xy[4 + i].as_f64().unwrap();
            let expected = a + (b - a) / 48.;
            assert!((ack["frames"][0]["xy"][i].as_f64().unwrap() - expected).abs() < 0.00001);
        }
    }

    #[test]
    fn invalid_command_cannot_modify_match_or_consume_choice() {
        let mut game = setup(377);
        let before = game.state_digest().unwrap();
        let cmd = handoff(&game, 1);
        for (path, value) in [
            ("/steps", json!(0)),
            ("/steps", json!(1441)),
            ("/steps", json!(2401)),
            ("/ball/x", json!(105.11)),
            ("/ball/lastTouch", json!(17)),
            ("/ball/vz", json!(90)),
            ("/players/2/slot", json!(9)),
            ("/players/1/x", json!(77.)),
            ("/outcome", json!("goal")),
        ] {
            let mut bad = cmd.clone();
            *bad.pointer_mut(path).unwrap() = value;
            assert!(game.resolve_moment(&bad).is_err());
            assert_eq!(before, game.state_digest().unwrap());
        }
        game.resolve_moment(&cmd).unwrap();
    }

    #[test]
    fn partial_final_tick_and_dead_ball_do_not_extend_live_time() {
        let mut game = setup(447);
        let mut cmd = handoff(&game, 1200);
        cmd["outcome"] = json!("goal");
        cmd["shot"] = json!(true);
        cmd["ball"]["x"] = json!(105.11);
        let ack = game.resolve_moment(&cmd).unwrap();
        assert_eq!(ack["clock240"], 2687 * 240);
        let batch = game.advance_limit(None, 11).unwrap();
        assert_eq!(batch.frames[7].clock240, Some(2687 * 240));
        assert_eq!(batch.frames[8].clock240, Some(2693 * 240));
        assert_eq!(batch.frames[9].clock240, Some(2699 * 240));
        assert_eq!(batch.frames[10].clock, Some([2, 0]));
        assert_eq!(game.half_end(), 483);
        assert_eq!(game.score, [1, 0]);
        assert_eq!(game.totals[0].goals, 1);
        assert_eq!(game.totals[0].on_target, 1);
        assert_eq!(game.totals[0].shots, 1);
        assert!(setup(449).begin_moment().is_err());
    }

    #[test]
    fn validated_contact_or_restart_and_failed_commands_are_atomic() {
        let base = setup(755);
        for (outcome, last, x, y, owner, restart) in [
            ("goal", 9, -0.11, 34., None, None),
            ("out", 9, -0.11, 40., Some(11), Some(Restart::GoalKick)),
            ("out", 11, -0.11, 40., None, Some(Restart::Corner)),
            ("out", 9, 19., 68.12, None, Some(Restart::Throw)),
            ("tackle", 13, 15., 34., Some(13), None),
            ("keeper", 11, 1., 34., Some(11), None),
            ("loose", 9, 19., 33., None, None),
            ("shoot", 9, 19., 34., None, None),
        ] {
            let mut game = base.clone();
            let mut cmd = handoff(&game, 1200);
            cmd["outcome"] = json!(outcome);
            cmd["shot"] = json!(matches!(outcome, "keeper" | "goal") || x < 0.);
            cmd["ball"]["x"] = json!(x);
            cmd["ball"]["y"] = json!(y);
            cmd["ball"]["lastTouch"] = json!(last);
            let ack = game.resolve_moment(&cmd).unwrap();
            assert!(game.restart == restart);
            assert_eq!(ack["contactFrame"]["height"], cmd["ball"]["z"]);
            if restart.is_none() || owner.is_some() {
                assert_eq!(game.owner, owner);
            }
            assert_eq!(ack["clock240"], (755 - 450) * NORMAL + 1200);
            assert!(game.can_continue());
            game.advance(None).unwrap();
        }
        let mut game = base.clone();
        let mut cmd = handoff(&game, 100);
        cmd["outcome"] = json!("goal");
        cmd["shot"] = json!(true);
        cmd["ball"]["x"] = json!(-0.09);
        assert!(game.resolve_moment(&cmd).is_err());
        assert_eq!(game.state_digest().unwrap(), base.state_digest().unwrap());
    }
}
