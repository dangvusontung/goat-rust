//! Opt-in, off-ball input for the Unity touchline view. Run still owns the
//! destination and the existing movement, contact and referee rules apply.
use super::*;

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
enum Input {
    RunTo { x: f64, y: f64 },
    Press { id: usize },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
enum Order {
    Run,
    // Both IDs are match-local actor identities, not lineup slots.
    Press {
        target: usize,
        partner: Option<usize>,
    },
}

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct LiveTap {
    active: Option<Order>,
    #[serde(skip)]
    ended: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TapState {
    status: &'static str,
    team: usize,
    owner_id: Option<usize>,
    target: Option<usize>,
    partner: Option<usize>,
    x: Option<f64>,
    y: Option<f64>,
}

impl Match {
    pub fn enable_live_tap(&mut self) {
        self.live_tap.get_or_insert_with(LiveTap::default);
    }

    pub fn is_live_tap(&self) -> bool {
        self.live_tap.is_some()
    }

    fn live_order(&self) -> Option<Order> {
        self.live_tap.as_ref()?.active
    }

    pub(super) fn has_live_order(&self) -> bool {
        self.live_order().is_some()
    }

    fn owner_id(&self) -> Option<usize> {
        self.owner.map(|i| self.identities[i])
    }

    fn can_run(&self) -> bool {
        self.pause == 0
            && self.owner != Some(self.controlled)
            && self.active(self.controlled)
            && self.goalkeeper(self.controlled / 11) != self.controlled
    }

    fn can_press(&self, target: usize) -> bool {
        self.team != self.controlled / 11 && self.owner_id() == Some(target)
    }

    /// One live sample per cursor, or the complete frozen goal-to-kickoff span.
    /// Reject malformed input before mutation. A stale touch just misses this
    /// frame and has no effect on the replay journal or previous valid order.
    pub fn advance_live_tap(&mut self, tap: Option<&Value>) -> Result<Batch, &'static str> {
        let _math = math::enter(self.portable_math);
        if !self.is_live_tap()
            || !self.bounded
            || !self.mobile_rules
            || self.training
            || self.drill.is_some()
            || self.finished
        {
            return Err("Live tap unavailable");
        }
        let input = tap
            .map(Input::deserialize)
            .transpose()
            .map_err(|_| "Invalid live tap")?;
        let next = self.k + usize::from(self.pending.is_some());
        let available = next > 0 && next != self.half_end() && self.can_run();
        let order = match input {
            Some(Input::RunTo { x, y }) => {
                if !(0. ..=105.).contains(&x) || !(0. ..=68.).contains(&y) {
                    return Err("Invalid live tap");
                }
                let point = pt(round(x.clamp(0.5, 104.5)), round(y.clamp(1., 67.)));
                available.then_some((Order::Run, point))
            }
            Some(Input::Press { id }) if available && self.can_press(id) => Some((
                Order::Press {
                    target: id,
                    partner: None,
                },
                self.b,
            )),
            _ => None,
        };

        // Match Unity's existing auto / first-option policy, including the
        // off-ball choice already pending at the last visible cursor.
        if let Some(d) = &self.pending {
            let options = d["options"].as_array().ok_or("Missing auto decision")?;
            let choice = options
                .iter()
                .find(|v| *v == "auto")
                .or_else(|| options.first())
                .ok_or("Empty auto decision")?
                .clone();
            self.apply(&choice)?;
        }
        if let Some((active, dest)) = order {
            self.live_tap.as_mut().unwrap().active = Some(active);
            self.move_team = self.team;
            self.movement = Some(Run {
                dest,
                until: self.end_tick(),
                marker: None,
            });
        }
        let mut batch = self.advance_batch(None, 1, true)?;
        batch.tap_accepted = tap.map(|_| order.is_some());
        if batch.tap_accepted == Some(false) {
            if let Some(state) = batch.frames.first_mut().and_then(|f| f.tap_state.as_mut()) {
                if state.status == "idle" {
                    state.status = "cancelled";
                }
            }
        }
        Ok(batch)
    }

    pub(super) fn available_for_press(&self, slot: usize) -> bool {
        if slot != self.controlled {
            return true;
        }
        match self.live_order() {
            None => true,
            Some(Order::Run) => false,
            Some(Order::Press { .. }) => {
                self.k >= self.recovering_until
                    && !self
                        .carry
                        .is_some_and(|run| run.marker == Some(slot) && self.k + 4 < run.until)
            }
        }
    }

    pub(super) fn live_presser(&self, chosen: usize, target: Point) -> usize {
        // A user press wins a close ETA, but never steals the assignment from
        // a teammate who can clearly arrive first. Still only one challenge.
        if matches!(self.live_order(), Some(Order::Press { target, .. }) if self.can_press(target))
            && self.available_for_press(self.controlled)
            && self.arrival(self.controlled, target) <= self.arrival(chosen, target) + 0.45
        {
            self.controlled
        } else {
            chosen
        }
    }

    pub(super) fn track_live_press(&mut self, press: usize) {
        let Some(Order::Press { target, .. }) = self.live_order() else {
            return;
        };
        let Some(owner) = self.owner.filter(|_| self.can_press(target)) else {
            return;
        };
        let partner = (press != self.controlled).then_some(self.identities[press]);
        let dest = if partner.is_none() {
            // Intercept the carrier's stride instead of following the last ball
            // observation. Turning, fatigue and top speed stay in move_in_order.
            let horizon = self.p[self.controlled].arrival_time(self.b).clamp(0.2, 0.6);
            self.p[owner].predict_stride(horizon)
        } else {
            self.cover_outlet()
        };
        self.live_tap.as_mut().unwrap().active = Some(Order::Press { target, partner });
        if let Some(run) = self.movement.as_mut() {
            run.dest = dest;
        }
    }

    fn cover_outlet(&self) -> Point {
        let cover = self.cover[self.controlled / 11];
        if let Some(role) = cover.filter(|role| role.defender == self.controlled) {
            return role.point;
        }
        // The main cover defender keeps their runner. Screen a different
        // passing lane that the controlled player can reach instead of swarming.
        let me = self.p[self.controlled];
        let base = self.team * 11;
        (base + 1..base + 11)
            .filter(|&i| {
                self.active(i) && Some(i) != self.owner && !cover.is_some_and(|r| r.receiver == i)
            })
            .map(|i| {
                let to = self.p[i].predict_stride(0.4);
                pt(0.4 * self.b.x + 0.6 * to.x, 0.4 * self.b.y + 0.6 * to.y)
            })
            .min_by(|a, b| me.arrival_time(*a).total_cmp(&me.arrival_time(*b)))
            .unwrap_or(me.p)
    }

    pub(super) fn finish_live_order(&mut self) {
        let ended = self.live_order().and_then(|order| {
            let Some(run) = self.movement else {
                return Some("cancelled");
            };
            if !self.can_run()
                || self.team != self.move_team
                || self.kickoff_frame
                || self.finished
                || self.k >= self.end_tick()
            {
                return Some("cancelled");
            }
            match order {
                Order::Press { target, .. } if !self.can_press(target) => Some("cancelled"),
                Order::Run if dist(self.p[self.controlled].p, run.dest) <= 1. => Some("arrived"),
                _ => None,
            }
        });
        let live = self.live_tap.as_mut().unwrap();
        live.ended = ended;
        if ended.is_some() {
            self.movement = None;
            live.active = None;
        }
    }

    pub(super) fn tap_state(&self) -> Option<TapState> {
        let live = self.live_tap.as_ref()?;
        let (status, target, partner) = match live.active {
            Some(Order::Run) => ("run", None, None),
            Some(Order::Press { target, partner }) => (
                if partner.is_some() { "cover" } else { "press" },
                Some(target),
                partner,
            ),
            None => (live.ended.unwrap_or("idle"), None, None),
        };
        let point = live.active.and(self.movement).map(|run| run.dest);
        Some(TapState {
            status,
            team: self.team,
            owner_id: self.owner_id(),
            target,
            partner,
            x: point.map(|p| round(p.x)),
            y: point.map(|p| round(p.y)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn friendly(seed: u32) -> Match {
        let mut game = Match::new(seed, true, None);
        game.enable_version_two();
        game.enable_mobile_rules();
        game.enable_short_clock();
        game.enable_portable_math();
        game.enable_kickoff_pass(0);
        game
    }

    fn live() -> Match {
        let mut game = friendly(42);
        game.enable_live_tap();
        let opening = game.advance_live_tap(None).unwrap();
        assert_eq!(opening.end_tick, Some(0));
        assert!(opening.frames[0].reset && game.flight.is_some());
        game
    }

    fn state(batch: &Batch) -> &TapState {
        batch.frames[0].tap_state.as_ref().unwrap()
    }

    fn run(x: f64, y: f64) -> Value {
        json!({"type":"runTo","x":x,"y":y})
    }

    #[test]
    fn no_input_preserves_legacy_frames_decisions_and_checkpoint() {
        for seed in [1, 42] {
            let mut old = friendly(seed);
            assert!(old.advance_live_tap(None).is_err());
            assert!(!serde_json::to_value(&old)
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key("live_tap"));
            let mut game = old.clone();
            game.enable_live_tap();
            let mut tick = 0;
            while !game.finished {
                let mut batch = game.advance_live_tap(None).unwrap();
                let n = batch.frames.len();
                assert!(n > 0);
                if n > 1 {
                    assert_eq!(n, 1 + game.goal_pause_ticks());
                    assert!(batch.frames[..n - 1].iter().all(|f| f.goal));
                    assert!(batch.frames[n - 1].reset);
                    assert!(game.flight.is_some());
                }
                tick += n;
                assert_eq!(batch.end_tick, Some(tick - 1));
                for frame in &mut batch.frames {
                    assert_eq!(frame.tap_state.take().unwrap().status, "idle");
                }
                let choice = old.pending.as_ref().map(|d| {
                    if d["options"].as_array().unwrap().contains(&json!("auto")) {
                        json!("auto")
                    } else {
                        d["options"][0].clone()
                    }
                });
                let baseline = old.advance_limit(choice.as_ref(), n).unwrap();
                assert_eq!(
                    serde_json::to_value(batch).unwrap(),
                    serde_json::to_value(baseline).unwrap()
                );
            }
            assert!(game.advance_live_tap(None).is_err());
            game.live_tap = None;
            assert_eq!(game.state_digest().unwrap(), old.state_digest().unwrap());
        }
    }

    #[test]
    fn run_in_flight_redirects_without_resetting_velocity_and_restores() {
        let mut game = live();
        let start = game.p[9].p;
        for tick in 1..=3 {
            let b = game
                .advance_live_tap((tick == 1).then_some(&run(105., 34.)))
                .unwrap();
            assert_eq!(b.tap_accepted, (tick == 1).then_some(true));
            assert_eq!(b.end_tick, Some(tick));
            assert_eq!(state(&b).status, "run");
            assert_eq!(state(&b).x, Some(104.5));
            assert_eq!(state(&b).owner_id, None);
        }
        assert!(game.p[9].p.x > start.x);
        let speed = game.p[9].dx;
        let b = game.advance_live_tap(Some(&run(10., 34.))).unwrap();
        assert_eq!(state(&b).x, Some(10.));
        assert_eq!(game.p[9].dx, speed - 1.);
        assert!(game.p[9].dx > 0.);
        let mut restored: Match =
            serde_json::from_slice(&serde_json::to_vec(&game).unwrap()).unwrap();
        assert!(restored.is_live_tap());
        for _ in 0..20 {
            let a = game.advance_live_tap(None).unwrap();
            let b = restored.advance_live_tap(None).unwrap();
            assert_eq!(
                serde_json::to_value(a).unwrap(),
                serde_json::to_value(b).unwrap()
            );
        }
        assert_eq!(
            game.state_digest().unwrap(),
            restored.state_digest().unwrap()
        );
    }

    fn duel() -> Match {
        let mut game = live();
        game.p[9].p = pt(45., 34.);
        game.p[16].p = pt(52., 34.);
        game.p[16].dy = 3.;
        game.p[17].p = pt(47., 30.);
        game.identities[16] = 25;
        game.take(16);
        game.caption.clear();
        game.delay = 15;
        game
    }

    #[test]
    fn press_locks_actor_anticipates_stride_and_expires_on_release() {
        let mut game = duel();
        let mut other = game.clone();
        let b = game
            .advance_live_tap(Some(&json!({"type":"press","id":25})))
            .unwrap();
        assert_eq!(b.tap_accepted, Some(true));
        assert_eq!(state(&b).status, "press");
        assert_eq!(state(&b).target, Some(25));
        assert_eq!(state(&b).owner_id, Some(25));
        assert_eq!(state(&b).partner, None);
        assert_eq!(game.press_assignment[0], Some(9));
        other.advance_live_tap(None).unwrap();
        assert!(game.p[9].dy > other.p[9].dy);
        game.delay = 1;
        let b = game.advance_live_tap(None).unwrap();
        assert!(game.flight.is_some());
        assert_eq!(state(&b).status, "cancelled");
        assert_eq!(state(&b).target, None);
        assert!(game.movement.is_none());
        for _ in 0..15 {
            assert_eq!(state(&game.advance_live_tap(None).unwrap()).status, "idle");
        }
    }

    #[test]
    fn pressing_can_win_the_ball_with_only_the_existing_challenge_roll() {
        let mut wins = 0;
        for seed in 0..64 {
            let mut game = duel();
            game.seed = seed;
            game.p[9].p = pt(51., 34.);
            game.p[16].dy = 0.;
            // The same players meet inside 1.45 m either way. Compare the
            // incident stream, including fouls, against an ordinary challenge.
            let mut baseline = game.clone();
            baseline.live_tap = None;
            baseline.advance_limit(None, 1).unwrap();
            let batch = game
                .advance_live_tap(Some(&json!({"type":"press","id":25})))
                .unwrap();
            assert_eq!(batch.tap_accepted, Some(true));
            let tackles = game
                .records
                .iter()
                .filter(|r| r.incident == Incident::TackleWon && r.actor == Some(9))
                .count();
            assert_eq!(game.records, baseline.records);
            assert!(tackles <= 1);
            if tackles == 1 {
                wins += 1;
                assert_eq!(state(&batch).owner_id, Some(9));
                assert_eq!(state(&batch).status, "cancelled");
                assert!(!game.has_live_order());
            }
        }
        assert!(wins > 0 && wins < 64);
    }

    #[test]
    fn close_eta_gives_control_to_the_tap_but_not_during_recovery() {
        let mut game = duel();
        game.p[5].p = pt(46.5, 34.);
        assert!(game.arrival(5, game.b) < game.arrival(9, game.b));
        let mut recovering = game.clone();
        recovering.recovering_until = game.k + 4;
        let press = json!({"type":"press","id":25});
        let b = game.advance_live_tap(Some(&press)).unwrap();
        assert_eq!(state(&b).status, "press");
        assert_eq!(game.press_assignment[0], Some(9));
        let b = recovering.advance_live_tap(Some(&press)).unwrap();
        assert_eq!(state(&b).status, "cover");
        assert_eq!(state(&b).partner, Some(5));
    }

    #[test]
    fn teammate_clearly_earlier_covers_instead_of_sending_two_pressers() {
        let mut game = duel();
        game.p[5].p = pt(48.5, 34.);
        game.identities[5] = 22;
        let b = game
            .advance_live_tap(Some(&json!({"type":"press","id":25})))
            .unwrap();
        assert_eq!(state(&b).status, "cover");
        assert_eq!(state(&b).partner, Some(22));
        assert_eq!(game.press_assignment[0], Some(5));
        assert!(dist(game.movement.unwrap().dest, game.b) > 1.);
        let b = game.advance_live_tap(Some(&run(20., 4.))).unwrap();
        assert_eq!(state(&b).team, 1);
        assert_eq!(state(&b).status, "run");
        assert_eq!(state(&b).target, None);
        assert_eq!(state(&b).partner, None);
        assert_eq!(game.press_assignment[0], Some(5));
    }

    #[test]
    fn bad_taps_never_poison_or_desync_the_journal() {
        let mut game = duel();
        let before = game.state_digest().unwrap();
        for bad in [
            run(106., 34.),
            run(1., -1.),
            json!({"type":"press","id":-1}),
            json!({"type":"runTo","x":3,"y":4,"extra":true}),
            json!({"type":"shoot"}),
        ] {
            assert!(game.advance_live_tap(Some(&bad)).is_err());
            assert_eq!(game.state_digest().unwrap(), before);
        }
        let mut baseline = game.clone();
        // Actor 25 currently occupies slot 16. A tap on outgoing actor 16 is stale.
        let b = game
            .advance_live_tap(Some(&json!({"type":"press","id":16})))
            .unwrap();
        assert_eq!(b.tap_accepted, Some(false));
        assert_eq!(state(&b).status, "cancelled");
        baseline.advance_live_tap(None).unwrap();
        assert_eq!(
            game.state_digest().unwrap(),
            baseline.state_digest().unwrap()
        );

        game.take(9);
        game.pending = game.decision();
        assert!(game.pending.is_some());
        let b = game.advance_live_tap(Some(&run(80., 35.))).unwrap();
        assert_eq!(b.tap_accepted, Some(false));
        assert_eq!(b.frames.len(), 1);
        assert!(!game.has_live_order());
    }

    #[test]
    fn arrival_turnover_half_time_and_stoppage_end_the_order() {
        let mut game = live();
        let p = game.p[9].p;
        let b = game.advance_live_tap(Some(&run(p.x + 1.1, p.y))).unwrap();
        assert_eq!(state(&b).status, "arrived");
        assert!(!game.has_live_order());
        assert_eq!(state(&game.advance_live_tap(None).unwrap()).status, "idle");

        let mut game = duel();
        game.advance_live_tap(Some(&run(20., 4.))).unwrap();
        game.take(6);
        let b = game.advance_live_tap(None).unwrap();
        assert_eq!(state(&b).status, "cancelled");
        assert!(!game.has_live_order());
        assert!(game.movement.is_none());

        let mut game = live();
        game.k = game.half_end() - 1;
        game.advance_live_tap(Some(&run(90., 43.))).unwrap();
        let b = game.advance_live_tap(Some(&run(23., 50.))).unwrap();
        assert_eq!(b.tap_accepted, Some(false));
        assert!(b.frames[0].reset);
        assert_eq!(state(&b).status, "cancelled");
        assert_eq!(state(&b).team, 1);
        assert!(game.flight.is_some_and(|f| f.dest.x < 52.5));
        assert!(!game.has_live_order());

        let mut game = live();
        game.advance_live_tap(Some(&run(93., 34.))).unwrap();
        game.stop(Restart::Throw);
        let b = game.advance_live_tap(Some(&run(12., 33.))).unwrap();
        assert_eq!(b.tap_accepted, Some(false));
        assert!(b.frames[0].dead > 0);
        assert_eq!(state(&b).status, "cancelled");
        assert!(!game.has_live_order());
    }
}
