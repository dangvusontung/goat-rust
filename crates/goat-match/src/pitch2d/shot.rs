//! Swept shot contacts within a simulation tick. Heights refer to the ball centre.
use super::*;

const RADIUS: f64 = 0.11;
const FRAME_RADIUS: f64 = RADIUS + 0.06;

#[derive(Copy, Clone, Serialize, Deserialize)]
pub(super) struct Motion {
    vx: f64,
    vy: f64,
    pub(super) z: f64,
    vz: f64,
    last: usize,
    shooter: usize,
    on_target: bool,
    rebounds: bool,
}

impl Motion {
    pub(super) fn launch(from: Point, dest: Point, speed: f64, shooter: usize, vz: f64) -> Self {
        let length = dist(from, dest).max(0.001);
        Self {
            vx: speed * (dest.x - from.x) / length,
            vy: speed * (dest.y - from.y) / length,
            z: RADIUS,
            vz,
            last: shooter,
            shooter,
            on_target: false,
            rebounds: false,
        }
    }
}

#[derive(Copy, Clone)]
enum Hit {
    End,
    Side,
    Keeper,
    Defender(usize),
    Rebound(usize),
    Post(Point),
    Bar,
    Ground,
}

pub(super) fn swept_circle(x: f64, y: f64, vx: f64, vy: f64, radius: f64) -> Option<f64> {
    let speed2 = vx * vx + vy * vy;
    let along = x * vx + y * vy;
    let disc = along * along - speed2 * (x * x + y * y - radius * radius);
    if along >= 0. || speed2 == 0. || disc < 0. {
        return None;
    }
    Some(((-along - disc.sqrt()) / speed2).max(0.))
}

impl Match {
    pub(super) fn fly_shot(&mut self, keeper: usize) {
        let mut m = self.shot_motion.take().unwrap();
        // A release-time candidate close to the keeper must actually screen an approaching ball.
        if self.offside_candidates != 0 && !m.rebounds {
            let eye = self.p[keeper].p;
            let ray = pt(self.b.x - eye.x, self.b.y - eye.y);
            let length = math::hypot(ray.x, ray.y);
            let approaching = -(ray.x * m.vx + ray.y * m.vy);
            if length > 0.1 && length <= 10. && approaching > 0. && m.z < 2.3 {
                let base = 11 * (m.shooter / 11);
                if let Some(slot) = (base..base + 11).find(|&slot| {
                    if slot == m.shooter
                        || self.offside_candidates & (1 << slot) == 0
                        || !self.active(slot)
                    {
                        return false;
                    }
                    let p = self.p[slot].p;
                    let along = ((p.x - eye.x) * ray.x + (p.y - eye.y) * ray.y) / length;
                    let across = ((p.x - eye.x) * ray.y - (p.y - eye.y) * ray.x).abs() / length;
                    along > 0. && along < length && along <= 1.5 && across < 0.35
                }) {
                    let p = self.p[slot].p;
                    let id = self.pending_kick.unwrap();
                    self.record(
                        id,
                        m.shooter / 11,
                        Some(m.shooter),
                        None,
                        Incident::ShotCancelled,
                    );
                    self.interfering_attacker(slot, p.x, p.y);
                    return;
                }
            }
        }
        for sub in 0..5 {
            let mut left = 0.04;
            m.vz -= 9.81 * left;
            if m.z <= RADIUS && m.vz < 0. {
                m.vz = 0.;
            }
            while left > 1e-8 {
                let end = if m.vx > 0. { 105. } else { 0. };
                let mut time = left;
                let mut hit = None;
                {
                    let mut accept = |t: f64, h| {
                        if t >= 0. && t <= time {
                            time = t;
                            hit = Some(h);
                        }
                    };
                    accept((end + RADIUS * m.vx.signum() - self.b.x) / m.vx, Hit::End);
                    let side = if m.vy > 0. { 68. + RADIUS } else { -RADIUS };
                    accept((side - self.b.y) / m.vy, Hit::Side);
                    if m.vz < 0. {
                        accept((RADIUS - m.z) / m.vz, Hit::Ground);
                    }
                    for y in [34. - 3.66, 34. + 3.66] {
                        if let Some(t) =
                            swept_circle(self.b.x - end, self.b.y - y, m.vx, m.vy, FRAME_RADIUS)
                        {
                            if m.z + m.vz * t <= 2.44 {
                                accept(t, Hit::Post(pt(end, y)));
                            }
                        }
                    }
                    if let Some(t) =
                        swept_circle(self.b.x - end, m.z - 2.44, m.vx, m.vz, FRAME_RADIUS)
                    {
                        if (self.b.y + m.vy * t - 34.).abs() <= 3.66 {
                            accept(t, Hit::Bar);
                        }
                    }
                    let defending = 11 * (keeper / 11);
                    for slot in defending..defending + 11 {
                        if slot == keeper || !self.active(slot) {
                            continue;
                        }
                        let p = self.p[slot].p;
                        if let Some(t) =
                            swept_circle(self.b.x - p.x, self.b.y - p.y, m.vx, m.vy, 0.65)
                        {
                            if m.z + m.vz * t <= 1.85 {
                                accept(t, Hit::Defender(slot));
                            }
                        }
                    }
                    if m.rebounds {
                        let base = (1 - keeper / 11) * 11;
                        for slot in base..base + 11 {
                            if !self.active(slot) {
                                continue;
                            }
                            let p = self.p[slot].p;
                            if let Some(t) =
                                swept_circle(self.b.x - p.x, self.b.y - p.y, m.vx, m.vy, 0.85)
                            {
                                if m.z + m.vz * t <= 1.8 {
                                    accept(t, Hit::Rebound(slot));
                                }
                            }
                        }
                    }
                    let k = self.p[keeper];
                    if m.last != keeper {
                        if let Some(t) = swept_circle(
                            self.b.x - k.p.x,
                            self.b.y - k.p.y,
                            m.vx,
                            m.vy,
                            1.2 + 0.35 * k.skills[AttrId::Reactions as usize],
                        ) {
                            if m.z + m.vz * t <= 2.3 {
                                accept(t, Hit::Keeper);
                            }
                        }
                    }
                }
                self.b.x += m.vx * time;
                self.b.y += m.vy * time;
                m.z += m.vz * time;
                left -= time;
                self.sub_tick_ms = sub * 40 + ((0.04 - left) * 1000.).round() as u16;
                match hit {
                    None => break,
                    Some(Hit::Ground) => {
                        m.z = RADIUS;
                        m.vz *= -0.3;
                    }
                    Some(Hit::Rebound(slot)) => {
                        if self.rule_penalty(false, Some(slot)) {
                            return;
                        }
                        if !self.interfering_attacker(slot, self.b.x, self.b.y) {
                            self.take(slot);
                        }
                        return;
                    }
                    Some(Hit::Post(post)) => {
                        m.rebounds = true;
                        self.record(
                            self.pending_kick.unwrap(),
                            m.shooter / 11,
                            Some(m.shooter),
                            None,
                            Incident::Woodwork,
                        );
                        let nx = (self.b.x - post.x) / FRAME_RADIUS;
                        let ny = (self.b.y - post.y) / FRAME_RADIUS;
                        let along = m.vx * nx + m.vy * ny;
                        m.vx = (m.vx - 2. * along * nx) * 0.68;
                        m.vy = (m.vy - 2. * along * ny) * 0.68;
                    }
                    Some(Hit::Bar) => {
                        m.rebounds = true;
                        self.record(
                            self.pending_kick.unwrap(),
                            m.shooter / 11,
                            Some(m.shooter),
                            None,
                            Incident::Woodwork,
                        );
                        m.vx *= -0.65;
                        m.vz *= -0.65;
                    }
                    Some(Hit::Defender(slot)) => {
                        self.touch(slot, TouchKind::Block);
                        if self.rule_penalty(false, Some(slot)) {
                            return;
                        }
                        let line_time = (end - self.b.x) / m.vx;
                        let goal_bound = (self.b.y + m.vy * line_time - 34.).abs() < 3.66 - RADIUS
                            && m.z + m.vz * line_time - 4.905 * line_time * line_time
                                < 2.44 - RADIUS;
                        if !m.on_target && goal_bound && (end - self.p[slot].p.x).abs() <= 0.65 {
                            self.record(
                                self.pending_kick.unwrap(),
                                m.shooter / 11,
                                Some(m.shooter),
                                Some(slot),
                                Incident::ShotOnTarget,
                            );
                        }
                        self.record(
                            self.pending_kick.unwrap(),
                            slot / 11,
                            Some(slot),
                            Some(slot),
                            Incident::Block,
                        );
                        self.take(slot);
                        return;
                    }
                    Some(Hit::Keeper) => {
                        self.classify_opponent_touch(OpponentContact::Save);
                        let to_line = (end - self.b.x) / m.vx;
                        let goal_bound = to_line >= 0.
                            && (self.b.y + m.vy * to_line - 34.).abs() < 3.66 - RADIUS
                            && (m.z + m.vz * to_line - 4.905 * to_line * to_line).max(RADIUS)
                                < 2.44 - RADIUS;
                        if goal_bound {
                            self.record(
                                self.pending_kick.unwrap(),
                                m.shooter / 11,
                                Some(m.shooter),
                                None,
                                Incident::ShotOnTarget,
                            );
                            m.on_target = true;
                        }
                        if (self.b.y - self.p[keeper].p.y).abs() < 0.55 {
                            self.record(
                                self.pending_kick.unwrap(),
                                keeper / 11,
                                Some(keeper),
                                Some(keeper),
                                Incident::KeeperClaim,
                            );
                            if self.rule_penalty(false, Some(keeper)) {
                                return;
                            }
                            self.take(keeper);
                            self.handling = Some((keeper, self.k));
                            return;
                        }
                        self.record(
                            self.pending_kick.unwrap(),
                            keeper / 11,
                            Some(keeper),
                            None,
                            Incident::KeeperParry,
                        );
                        m.rebounds = true;
                        self.touch(keeper, TouchKind::Parry);
                        m.vy = 12. * (self.b.y - self.p[keeper].p.y).signum();
                        m.vx *= 0.32;
                        m.last = keeper;
                    }
                    Some(Hit::Side) => {
                        if self.rule_penalty(false, None) {
                            return;
                        }
                        self.team = 1 - m.last / 11;
                        self.stop(Restart::Throw);
                        return;
                    }
                    Some(Hit::End) => {
                        let scoring = (self.b.y - 34.).abs() < 3.66 - RADIUS && m.z < 2.44 - RADIUS;
                        if self.rule_penalty(scoring, None) {
                            return;
                        }
                        let attack_end = (self.goal().x - end).abs() < 0.01;
                        if (self.b.y - 34.).abs() < 3.66 - RADIUS && m.z < 2.44 - RADIUS {
                            let team = if attack_end { self.team } else { 1 - self.team };
                            if let Some((kind, kicker)) = self.restarted_by {
                                if kicker / 11 != team
                                    || matches!(
                                        kind,
                                        Restart::Indirect | Restart::Throw | Restart::DropBall
                                    )
                                {
                                    self.team = team;
                                    self.stop(if kicker / 11 != team {
                                        Restart::Corner
                                    } else {
                                        Restart::GoalKick
                                    });
                                    return;
                                }
                            }
                            let id = self.pending_kick.unwrap();
                            if !m.on_target && attack_end {
                                self.record(
                                    id,
                                    team,
                                    Some(m.shooter),
                                    None,
                                    Incident::ShotOnTarget,
                                );
                            }
                            self.record(id, team, Some(m.shooter), None, Incident::GoalAwarded);
                            self.resolve_kick(None);
                            self.flight = None;
                            self.score[team] += 1;
                            self.team = team;
                            self.note("VÀO!", "goal");
                            self.pause = self.goal_pause_ticks();
                        } else {
                            let attacking = if attack_end { self.team } else { 1 - self.team };
                            self.team = attacking;
                            self.stop(if m.last / 11 == attacking {
                                Restart::GoalKick
                            } else {
                                Restart::Corner
                            });
                        }
                        return;
                    }
                }
            }
        }
        self.shot_motion = Some(m);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(start: Point, y: f64, keeper: Point, speed: f64) -> Match {
        let mut game = Match::new(42, false, None);
        game.enable_version_two();
        game.kickoff(0);
        game.b = start;
        game.p[11].p = keeper;
        game.kick(None, pt(105., y), speed, false);
        game.shot_motion.as_mut().unwrap().vz = 0.;
        game
    }

    #[test]
    fn fast_shot_cannot_skip_keeper_or_goal() {
        let mut saved = shot(pt(90., 34.), 34., pt(100., 34.), 200.);
        saved.enable_mobile_rules();
        saved.fly(11);
        assert!(!saved.frame().goal);
        assert_eq!(saved.owner, Some(11));
        assert_eq!(saved.totals[0].on_target, 1);
        let mut goal = shot(pt(90., 34.), 34., pt(100., 25.), 200.);
        goal.enable_mobile_rules();
        goal.fly(11);
        assert!(goal.frame().goal);
        assert_eq!(goal.score, [1, 0]);
        assert_eq!(goal.totals[0].goals, 1);
    }

    #[test]
    fn overlapping_line_bar_height_and_post() {
        let mut live = shot(pt(104.99, 34.), 34., pt(90., 20.), 0.5);
        live.fly(11);
        assert!(live.b.x > 105. && live.b.x < 105. + RADIUS);
        assert_eq!(live.score, [0, 0]);
        live.fly(11);
        assert_eq!(live.score, [1, 0]);
        let mut high = shot(pt(103., 34.), 34., pt(90., 20.), 30.);
        high.shot_motion.as_mut().unwrap().z = 3.;
        high.fly(11);
        assert!(high.restart == Some(Restart::GoalKick));
        let mut post = shot(pt(102., 37.66), 37.66, pt(90., 20.), 30.);
        post.fly(11);
        assert!(post.shot_motion.unwrap().vx < 0.);
        assert_eq!(post.totals[0].on_target, 0);
    }

    #[test]
    fn keeper_parry_changes_wide_shot_restart() {
        for (keeper_y, corner) in [(38.3, true), (30., false)] {
            let mut game = shot(pt(100., 39.), 39., pt(104., keeper_y), 30.);
            for _ in 0..30 {
                game.fly(11);
                if game.restart.is_some() {
                    break;
                }
            }
            assert_eq!(game.restart == Some(Restart::Corner), corner);
            assert_eq!(game.totals[0].corners, u32::from(corner));
        }
    }
}

#[cfg(test)]
mod report_tests {
    use super::*;

    #[test]
    fn completed_cross_first_time_shot_parry_and_corner() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        for (i, p) in m.p.iter_mut().enumerate() {
            p.p = pt(if i < 11 { 5. } else { 104. }, 60.);
        }
        m.p[8].p = pt(94., 25.);
        m.p[9].p = pt(98., 35.8);
        m.p[11].p = pt(103., 35.1);
        m.take(8);
        m.cross(9, m.p[9].p);
        for _ in 0..10 {
            m.k += 1;
            m.fly(11);
            if m.owner.is_some() {
                break;
            }
        }
        assert_eq!(m.owner, Some(9));
        m.kick(None, pt(105., 35.8), 30., false);
        for _ in 0..50 {
            m.k += 1;
            m.fly(11);
            if m.shot_motion.is_none() {
                break;
            }
        }
        let oracle: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/report_oracles.json")).unwrap();
        let expected = &oracle["cross_shot_parry_corner"]["blue"];
        let t = &m.totals[0];
        assert_eq!(
            json!({"passes":t.attempts,"completed":t.completions,"shots":t.shots,
            "on_target":t.on_target,"goals":t.goals,"corners":t.corners}),
            *expected
        );
    }

    #[test]
    fn ordinary_block_and_goal_line_clearance_have_distinct_credit() {
        for x in [98., 104.8] {
            let mut m = Match::new(42, false, None);
            m.enable_version_two();
            m.kickoff(0);
            m.b = pt(94., 34.);
            m.p[11].p = pt(100., 20.);
            m.p[13].p = pt(x, 34.);
            m.kick(None, pt(105., 34.), 100., false);
            m.fly(11);
            assert_eq!(m.owner, Some(13));
            assert_eq!(m.totals[0].on_target, u32::from(x > 104.));
        }
    }
}

#[cfg(test)]
mod execution_tests {
    use super::*;
    #[test]
    fn vary_only_the_shot_sample_from_one_checkpoint() {
        let mut root = Match::new(42, false, None);
        root.enable_version_two();
        root.kickoff(0);
        for i in 11..22 {
            root.p[i].p = pt(95., 16.);
        }
        root.p[9].p = pt(91., 34.);
        root.take(9);
        let checkpoint = serde_json::to_vec(&root).unwrap();
        let run = |error| {
            let mut m: Match = serde_json::from_slice(&checkpoint).unwrap();
            assert_eq!(serde_json::to_vec(&m).unwrap(), checkpoint);
            m.shoot_with_sample(Some(error));
            while m.shot_motion.is_some() {
                m.fly(11);
                m.k += 1;
            }
            (m.score, m.restart)
        };
        assert_eq!(run(0.5).0, [1, 0]);
        assert!(run(0.99).1 == Some(Restart::GoalKick));
    }
}

#[cfg(test)]
mod rebound_tests {
    use super::*;
    #[test]
    fn deliberate_follow_up_after_post_opens_a_second_shot() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        for i in 0..22 {
            m.p[i].p = pt(50., 60.);
        }
        m.p[9].p = pt(98., 37.66);
        m.take(9);
        m.kick(None, pt(105., 37.66), 30., false);
        m.shot_motion.as_mut().unwrap().vz = 0.;
        for _ in 0..20 {
            m.fly(11);
            if m.owner.is_some() {
                break;
            }
        }
        assert_eq!(m.owner, Some(9));
        assert_eq!(m.totals[0].shots, 1);
        assert_eq!(m.totals[0].on_target, 0);
        m.shoot_with_sample(Some(0.5));
        assert_eq!(m.totals[0].shots, 2);
        let ids: Vec<_> = m
            .records
            .iter()
            .filter(|r| r.incident == Incident::ShotTaken)
            .map(|r| r.action)
            .collect();
        assert_ne!(ids[0], ids[1]);
    }
}

#[cfg(test)]
mod interference_tests {
    use super::*;
    #[test]
    fn release_flag_requires_actual_screen_of_the_approaching_ball() {
        for (offset, offence) in [(0., true), (2., false)] {
            let mut m = Match::new(42, false, None);
            m.enable_version_two();
            for a in &mut m.p {
                a.p = pt(65., 12.);
            }
            m.p[9].p = pt(95., 34.);
            m.p[8].p = pt(101.9, 34. + offset);
            m.p[11].p = pt(103., 34.);
            m.take(9);
            m.shoot_with_sample(Some(0.5));
            m.fly(11);
            assert_eq!(m.restart == Some(Restart::Indirect), offence);
            assert_eq!(m.totals[0].shots, u32::from(!offence));
        }
    }
}
