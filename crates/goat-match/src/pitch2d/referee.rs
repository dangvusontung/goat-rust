//! Referee state survives paused decisions and rollback. Competition uses IFAB 2026/27.
use super::*;

#[derive(Copy, Clone, Serialize, Deserialize)]
pub(super) struct Advantage {
    foul: u64,
    offender: usize,
    victim: usize,
    spot: Point,
    expires: usize,
    restart: Restart,
}

impl Match {
    pub(super) fn handle_foul(&mut self, offender: usize, victim: usize, reckless: bool) {
        self.confirm_foul(offender, reckless);
        if self.finished {
            return;
        }
        let position = if !self.bounded && reckless {
            self.b
        } else {
            self.p[victim].p
        };
        let team = victim / 11;
        self.b = position;
        let area = self.x(team, position.x) >= 88.5 && (position.y - 34.).abs() <= 20.16;
        let restart = if area {
            Restart::Penalty
        } else {
            Restart::Free
        };
        let speed = self.p[victim].dx * self.dir(team);
        if self.bounded
            && !self.finished
            && self.advantage.is_none()
            && !area
            && speed > 2.
            && self.x(team, position.x) > 52.5
        {
            self.advantage = Some(Advantage {
                foul: self.next_action,
                offender,
                victim,
                spot: position,
                expires: self.k + 15,
                restart,
            });
            self.record(
                self.next_action,
                team,
                Some(victim),
                self.owner,
                Incident::AdvantagePlayed,
            );
        } else {
            self.stop(restart);
        }
    }

    pub(super) fn review_advantage(&mut self) {
        let Some(a) = self.advantage else {
            return;
        };
        let team = a.victim / 11;
        let progress = (self.b.x - a.spot.x) * self.dir(team);
        let shot = self.shot_motion.is_some() && self.team == team;
        let realised = shot || (self.team == team && self.owner.is_some() && progress >= 4.);
        let failed = self.team != team || self.pause > 0 || self.k >= a.expires;
        if realised {
            self.advantage = None;
            self.record(
                a.foul,
                team,
                Some(a.victim),
                self.owner,
                Incident::AdvantageRealised,
            );
        } else if failed {
            self.advantage = None;
            self.record(
                a.foul,
                team,
                Some(a.victim),
                self.owner,
                Incident::AdvantageRecalled,
            );
            self.resolve_kick(None);
            self.shot_motion = None;
            self.take(a.victim);
            self.b = a.spot;
            self.stop(a.restart);
        }
    }

    pub fn quick_free_kick(&mut self) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded
            || self.finished
            || self.pause == 0
            || !matches!(self.restart, Some(Restart::Free | Restart::Indirect))
        {
            return Err("No free kick available");
        }
        let kind = self.restart.take().unwrap();
        self.pause = 0;
        self.restart_play(kind);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn halftime_ends_advantage_before_second_half_kickoff() {
        for team in [0, 1] {
            let mut game = Match::new(42, false, None);
            game.enable_version_two();
            game.enable_mobile_rules();
            game.enable_short_clock();
            game.kickoff(team);
            game.k = game.half_end() - 1;
            let victim = team * 11 + 9;
            game.take(victim);
            game.p[victim].p = pt(game.x(team, 65.), 34.);
            game.p[victim].dx = 3. * game.dir(team);
            game.handle_foul((1 - team) * 11 + 3, victim, false);
            game.review_advantage();
            assert!(game.advantage.is_some());

            game.k += 1;
            game.simulate_tick();
            assert!(game.advantage.is_none());
            assert_eq!(game.team, 1);
            game.k += 1;
            game.simulate_tick();
            assert_eq!(game.team, 1);
            assert!(game.restart.is_none());
            assert!(!game.records().iter().any(|r| matches!(
                r.incident,
                Incident::AdvantageRecalled | Incident::AdvantageRealised
            )));
        }
    }

    #[test]
    fn advantage_can_be_played_or_recalled_for_the_original_foul() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.p[9].p = pt(65., 34.);
        m.p[9].dx = 3.;
        m.handle_foul(14, 9, false);
        assert!(m.advantage.is_some());
        let mut failed = m.clone();
        m.b.x += 5.;
        m.review_advantage();
        assert!(m.advantage.is_none() && m.restart.is_none());
        failed.take(14);
        failed.review_advantage();
        assert!(failed.restart == Some(Restart::Free));
        assert_eq!(failed.totals[1].fouls, 1);
        assert_eq!(failed.b.x, 65.);
        failed.quick_free_kick().unwrap();
        assert_eq!(failed.pause, 0);
        assert!(failed.flight.is_some());
    }
}

impl Match {
    pub fn restart_after_external_interference(&mut self) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded || self.finished || self.pause > 0 {
            return Err("Ball is not in play");
        }
        self.stop(Restart::DropBall);
        Ok(())
    }

    pub fn correct_throw(
        &mut self,
        incorrect_technique: bool,
        enters_field: bool,
    ) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded || self.restart != Some(Restart::Throw) || self.pause == 0 {
            return Err("No throw-in pending");
        }
        if incorrect_technique {
            self.team = 1 - self.team;
            self.stop(Restart::Throw);
        } else if enters_field {
            self.restart = None;
            self.pause = 0;
            self.restart_play(Restart::Throw);
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct Award {
    pub(super) id: u64,
    pub(super) kind: Restart,
    pub(super) team: usize,
    pub(super) spot: Point,
    pub(super) taker: usize,
    pub(super) tick: usize,
}

impl Match {
    pub fn retake_restart(&mut self) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        let award = self.award.ok_or("No restart award")?;
        if self.finished || (self.restart.is_none() && self.restarted_by.is_none()) {
            return Err("Restart already completed");
        }
        self.team = if award.kind == Restart::GoalKick {
            1 - award.team
        } else {
            award.team
        };
        self.b = award.spot;
        self.record(
            award.id,
            award.team,
            Some(award.taker),
            None,
            Incident::RestartRetaken,
        );
        self.retaking = true;
        self.stop(award.kind);
        self.retaking = false;
        Ok(())
    }

    /// Correct a goal before the next kick-off when the officials identify attacking interference.
    pub fn disallow_for_offside(
        &mut self,
        attacker: usize,
        x: f64,
        y: f64,
    ) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded
            || self.pause == 0
            || self.restart.is_some()
            || self.finished
            || attacker >= 22
            || !x.is_finite()
            || !y.is_finite()
        {
            return Err("Goal cannot be reviewed");
        }
        let goal = self
            .records
            .iter()
            .rev()
            .find(|r| matches!(r.incident, Incident::GoalAwarded | Incident::GoalOverturned))
            .ok_or("No goal to correct")?;
        if goal.incident != Incident::GoalAwarded || goal.team != attacker / 11 {
            return Err("No goal for the attacking team");
        }
        let (id, team) = (goal.action, goal.team);
        self.score[team] -= 1;
        self.record(id, team, Some(attacker), None, Incident::GoalOverturned);
        for (original, correction) in [
            (Incident::ShotTaken, Incident::ShotCancelled),
            (Incident::ShotOnTarget, Incident::TargetCancelled),
        ] {
            if self
                .records
                .iter()
                .any(|r| r.action == id && r.incident == original)
            {
                self.record(id, team, Some(attacker), None, correction);
            }
        }
        self.b = pt(x, y);
        self.record(id, team, Some(attacker), None, Incident::OffsideOffence);
        self.team = 1 - team;
        self.stop(Restart::Indirect);
        Ok(())
    }
}

#[cfg(test)]
mod incident_tests {
    use super::*;
    #[test]
    fn retake_keeps_the_original_corner_award() {
        let mut m = Match::new(3, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.stop(Restart::Corner);
        let award = m.award.unwrap();
        m.retake_restart().unwrap();
        assert_eq!(m.totals[0].corners, 1);
        assert_eq!(m.award.unwrap().id, award.id);
        assert_eq!(m.owner, Some(award.taker));
    }

    #[test]
    fn correcting_a_goal_changes_live_and_rebuilt_score_once() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.p[9].p = pt(100., 34.);
        m.take(9);
        for i in 11..22 {
            m.p[i].p = pt(90., 20.);
        }
        m.shoot_with_sample(Some(0.5));
        while m.shot_motion.is_some() {
            m.fly(11);
        }
        assert_eq!(m.score, [1, 0]);
        m.disallow_for_offside(8, 104., 34.).unwrap();
        assert!(m.disallow_for_offside(8, 104., 34.).is_err());
        assert_eq!(m.score, [0, 0]);
        assert_eq!((m.totals[0].shots, m.totals[0].on_target), (0, 0));
        let mut rebuilt = Totals::default();
        for r in &m.records {
            if r.team == 0 {
                rebuilt.count(r.incident);
            }
        }
        assert_eq!(rebuilt, m.totals[0]);
    }

    #[test]
    fn handling_and_incorrect_throw_change_the_restart_team() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.take(0);
        m.handling = Some((0, 10));
        m.k = 51;
        m.simulate_tick();
        assert!(m.restart == Some(Restart::Corner) && m.team == 1);
        m.stop(Restart::Throw);
        let before = m.b;
        m.correct_throw(true, true).unwrap();
        assert_eq!(m.team, 0);
        assert_eq!(dist(before, m.b), 0.);
        m.correct_throw(false, false).unwrap();
        assert!(m.restart == Some(Restart::Throw));
        m.correct_throw(false, true).unwrap();
        assert!(m.restart.is_none() && m.flight.is_some());
    }
}

#[derive(Clone, Copy)]
pub enum OpponentContact {
    Deflection,
    DeliberatePlay,
    Save,
}

impl Match {
    /// An opponent's deliberate play starts a new offside phase, except for a deliberate save.
    pub fn classify_opponent_touch(&mut self, kind: OpponentContact) {
        let _math = math::enter(self.portable_math);
        if matches!(kind, OpponentContact::DeliberatePlay) {
            self.offside_candidates = 0;
        }
    }

    /// The contact solver supplies the player and position of actual involvement.
    pub fn interfering_attacker(&mut self, attacker: usize, x: f64, y: f64) -> bool {
        let _math = math::enter(self.portable_math);
        if !self.bounded
            || self.pause > 0
            || attacker >= 22
            || self.offside_candidates & (1 << attacker) == 0
        {
            return false;
        }
        self.b = pt(x, y);
        self.record(
            self.pending_kick.unwrap_or(self.next_action),
            attacker / 11,
            Some(attacker),
            None,
            Incident::OffsideOffence,
        );
        self.team = 1 - attacker / 11;
        self.stop(Restart::Indirect);
        true
    }

    /// A continuing hold is located where it ends, including continuation across the area line.
    pub fn holding_released(
        &mut self,
        offender: usize,
        victim: usize,
        end: [f64; 2],
    ) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.bounded
            || self.pause > 0
            || self.finished
            || offender >= 22
            || victim >= 22
            || offender / 11 == victim / 11
            || !end.iter().all(|v| v.is_finite())
            || !self.active(offender)
            || !self.active(victim)
        {
            return Err("Invalid holding incident");
        }
        self.team = victim / 11;
        self.b = pt(end[0], end[1]);
        self.confirm_foul(offender, false);
        let area = self.x(self.team, end[0]) >= 88.5 && (end[1] - 34.).abs() <= 20.16;
        // The victim takes the provisional spot for a direct free kick.
        self.owner = Some(victim);
        self.stop(if area {
            Restart::Penalty
        } else {
            Restart::Free
        });
        Ok(())
    }
}

#[cfg(test)]
mod involvement_tests {
    use super::*;
    fn release() -> Match {
        let mut m = Match::new(7, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.p[8].p = pt(104., 30.);
        m.pass(8);
        m
    }
    #[test]
    fn release_position_survives_deflection_and_save_but_not_deliberate_play() {
        for (kind, offside) in [
            (OpponentContact::Deflection, true),
            (OpponentContact::Save, true),
            (OpponentContact::DeliberatePlay, false),
        ] {
            let mut m = release();
            m.p[8].p = pt(60., 30.);
            assert_eq!(m.totals[0].offsides, 0);
            m.classify_opponent_touch(kind);
            assert_eq!(m.interfering_attacker(8, 60., 30.), offside);
            assert_eq!(m.totals[0].offsides, u32::from(offside));
        }
        let mut m = release();
        assert!(!m.interfering_attacker(7, 104.5, 30.));
    }

    #[test]
    fn holding_continued_into_the_area_is_a_penalty() {
        let mut m = release();
        m.take(8);
        m.p[8].p = pt(87., 33.);
        m.holding_released(13, 8, [89., 33.]).unwrap();
        assert!(m.restart == Some(Restart::Penalty));
        assert_eq!(m.totals[1].fouls, 1);
    }
}

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct PenaltySnapshot {
    team: usize,
    encroaching: u32,
    attack_impact: bool,
    defence_impact: bool,
}
impl Match {
    pub(super) fn penalty_snapshot(&self, kicker: usize) -> PenaltySnapshot {
        let team = kicker / 11;
        let keeper = self.goalkeeper(1 - team);
        let spot = self.b;
        let mut snap = PenaltySnapshot {
            team,
            encroaching: 0,
            attack_impact: false,
            defence_impact: false,
        };
        for i in 0..22 {
            if i == kicker || i == keeper || !self.active(i) {
                continue;
            }
            let at = self.p[i].p;
            let x = self.x(team, at.x);
            if (x >= 88.5 && (at.y - 34.).abs() <= 20.16)
                || x >= self.x(team, spot.x)
                || dist(at, spot) < 9.15
            {
                snap.encroaching |= 1 << i;
                if i / 11 == team {
                    snap.attack_impact |= dist(at, self.p[keeper].p) < 1.;
                } else {
                    snap.defence_impact |= dist(at, spot) < 1.;
                }
            }
        }
        snap
    }

    // Called at the scoring/claiming contact, before applying the provisional result.
    pub(super) fn rule_penalty(&mut self, goal: bool, contact: Option<usize>) -> bool {
        let Some(snapshot) = self.penalty_snapshot.take() else {
            return false;
        };
        let involved = contact.filter(|&i| snapshot.encroaching & (1 << i) != 0);
        let attack = snapshot.attack_impact || involved.is_some_and(|i| i / 11 == snapshot.team);
        let defence = snapshot.defence_impact || involved.is_some_and(|i| i / 11 != snapshot.team);
        if !attack && (!defence || goal) {
            return false;
        }
        if let Some(id) = self.pending_kick {
            self.record(id, snapshot.team, None, None, Incident::ShotCancelled);
            self.shots[snapshot.team] = self.shots[snapshot.team].saturating_sub(1);
            if self
                .records
                .iter()
                .rev()
                .take_while(|r| r.action == id)
                .any(|r| r.incident == Incident::ShotOnTarget)
            {
                self.record(id, snapshot.team, None, None, Incident::TargetCancelled);
            }
        }
        if (attack && goal) || defence {
            // The original penalty award remains on the timeline.
            self.retake_restart().expect("live penalty has an award");
        } else {
            self.team = 1 - snapshot.team;
            if let Some(i) = involved {
                self.b = self.p[i].p;
            }
            self.stop(Restart::Indirect);
        }
        true
    }
}

#[cfg(test)]
mod penalty_tests {
    use super::*;
    #[test]
    fn encroachment_requires_impact_and_a_retake_keeps_one_award() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.stop(Restart::Penalty);
        m.p[13].p = pt(94., 34.7);
        m.restart_play(Restart::Penalty);
        let mut goal = m.clone();
        assert!(!goal.rule_penalty(true, None));
        assert!(m.rule_penalty(false, None));
        assert!(m.restart == Some(Restart::Penalty));
        assert_eq!(m.totals[0].shots, 0);
        assert_eq!(
            m.records
                .iter()
                .filter(|r| r.incident == Incident::PenaltyAwarded)
                .count(),
            1
        );
    }
}

#[derive(Clone, Copy)]
pub(super) enum TimedDecision {
    Foul {
        offender: usize,
        victim: usize,
        reckless: bool,
    },
    PassExit {
        side: bool,
        flight: Flight,
    },
}
impl Match {
    pub(super) fn officiate(&mut self, contacts: &mut [(u16, Point, TimedDecision)]) {
        contacts.sort_by_key(|c| c.0);
        for &(time, spot, decision) in contacts.iter() {
            self.sub_tick_ms = time;
            if self.pause > 0 || self.finished {
                continue;
            }
            self.b = spot;
            match decision {
                TimedDecision::Foul {
                    offender,
                    victim,
                    reckless,
                } => self.handle_foul(offender, victim, reckless),
                TimedDecision::PassExit { side, flight } => self.pass_exit(side, flight),
            }
        }
    }
}

#[cfg(test)]
mod order_tests {
    use super::*;
    #[test]
    fn first_stoppage_survives_later_incident_in_the_same_tick() {
        for foul_first in [true, false] {
            let mut m = Match::new(42, false, None);
            m.enable_version_two();
            m.kickoff(0);
            m.pass(8);
            let f = m.flight.unwrap();
            // A challenge at the edge of the field and a whole-ball touchline crossing.
            m.owner = Some(9);
            m.p[9].p = pt(56., 0.5);
            let fouled = m.p[9].p;
            m.officiate(&mut [
                (
                    if foul_first { 145 } else { 85 },
                    pt(56., -0.11),
                    TimedDecision::PassExit {
                        side: true,
                        flight: f,
                    },
                ),
                (
                    if foul_first { 85 } else { 145 },
                    fouled,
                    TimedDecision::Foul {
                        offender: 14,
                        victim: 9,
                        reckless: false,
                    },
                ),
            ]);
            assert!(
                m.restart
                    == Some(if foul_first {
                        Restart::Free
                    } else {
                        Restart::Throw
                    })
            );
            assert_eq!(m.totals[1].fouls, u32::from(foul_first));
        }
    }
}

#[cfg(test)]
mod slide_tests {
    use super::*;

    #[test]
    fn slide_penalty_exposes_a_single_substitution_window_live_and_in_replay() {
        let mut m = Match::new(42, true, None);
        m.enable_version_two();
        m.enable_mobile_rules();
        m.set_controlled_outfielder(2).unwrap();
        let reserve = m
            .register_reserve(0, &PlayerView::zeroed("Reserve"))
            .unwrap();
        m.k = 12;
        m.p[2].p = pt(10., 34.);
        m.p[2].dx = 6.;
        m.p[20].p = pt(11., 34.);
        m.p[20].dx = -5.;
        m.take(20);
        m.pending = m.decision();
        let mut replay = m.clone();
        let pick = json!("slide");
        let batch = m.advance(Some(&pick)).unwrap();
        assert!(matches!(batch.restart, Some((Restart::Penalty, 1))));
        assert_eq!(batch.end_tick, Some(13));
        assert_eq!(replay.headless_batch(Some(&pick)).unwrap(), (13, false));
        for game in [&mut m, &mut replay] {
            assert!(game.dismissed[2]);
            game.substitute(8, reserve).unwrap();
        }
        let continued = m.advance(None).unwrap();
        assert!(continued.frames.len() > 1);
        assert_eq!(
            continued.end_tick,
            Some(replay.headless_batch(None).unwrap().0)
        );
    }

    #[test]
    fn high_speed_slide_can_dismiss_without_a_prior_caution() {
        let mut m = Match::new(42, true, None);
        m.enable_version_two();
        m.set_controlled_outfielder(2).unwrap();
        m.p[2].p = pt(30., 34.);
        m.p[2].dx = 6.;
        m.p[20].p = pt(31., 34.);
        m.p[20].dx = -5.;
        m.take(20);
        m.pending = m.decision();
        m.apply(&json!("slide")).unwrap();
        assert!(m.dismissed[2]);
        assert_eq!(
            (m.totals[0].yellow, m.totals[0].red, m.totals[0].fouls),
            (0, 1, 1)
        );
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;

    #[test]
    fn seven_players_can_continue_but_six_cannot() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        for i in 1..=4 {
            m.confirm_foul(i, true);
            m.confirm_foul(i, true);
        }
        assert!(!m.finished);
        m.confirm_foul(5, true);
        m.confirm_foul(5, true);
        assert!(m.finished && m.abandoned && !m.is_report_ready());
    }

    #[test]
    fn dropped_ball_uses_keeper_and_four_metre_clearance() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.b = pt(9., 30.);
        m.p[3].p = pt(9., 30.);
        m.p[20].p = pt(9., 30.);
        m.restart_after_external_interference().unwrap();
        assert_eq!(m.owner, Some(0));
        for i in 1..22 {
            assert!(dist(m.p[i].p, m.b) >= 4.);
        }
        m.restart_play(Restart::DropBall);
        assert!(m.flight.is_none());
    }

    #[test]
    fn retouch_before_any_other_player_awards_indirect() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.stop(Restart::Throw);
        let taker = m.owner.unwrap();
        m.restart_play(Restart::Throw);
        m.take(taker);
        assert!(m.restart == Some(Restart::Indirect));
        assert_eq!(m.team, 1 - taker / 11);
    }

    #[test]
    fn open_play_back_pass_over_own_line_is_a_goal_without_a_shot() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        for player in &mut m.p {
            player.p = pt(50., 10.);
        }
        m.p[13].p = pt(102., 34.);
        m.take(13);
        m.kick(Some(11), pt(108., 34.), 22., false);
        for _ in 0..8 {
            if m.pause != 0 {
                break;
            }
            m.fly(0);
            m.k += 1;
        }
        assert_eq!(m.score, [1, 0]);
        assert_eq!((m.totals[0].shots, m.totals[0].on_target), (0, 0));
        assert!(m
            .records
            .iter()
            .any(|r| r.incident == Incident::GoalAwarded && r.actor == Some(13)));
    }
}

#[cfg(test)]
mod eligibility_tests {
    use super::*;
    #[test]
    fn dismissed_slots_cannot_screen_or_take_a_restart() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        for i in 11..22 {
            m.p[i].p = pt(60., 60.);
        }
        m.p[13].p = pt(55., 34.);
        assert_eq!(m.clearance(pt(50., 34.), pt(60., 34.), 0.), 0.);
        m.dismiss(13, 1);
        assert!(m.clearance(pt(50., 34.), pt(60., 34.), 0.) > 20.);
        m.dismiss(9, 2);
        m.kickoff(0);
        assert_ne!(m.owner, Some(9));
        m.stop(Restart::Penalty);
        assert_ne!(m.owner, Some(9));
        m.dismiss(11, 3);
        m.team = 0;
        m.stop(Restart::GoalKick);
        assert_eq!(m.owner, Some(12));
        m.team = 0;
        assert_ne!(m.assign_press(1, pt(60., 60.)), 12);
    }
}
