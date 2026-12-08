//! Repeatable decision exercise. The heavy touch is fixed across the two branches.
use super::*;

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(super) enum Phase {
    Opening,
    Feed,
    Link,
    Choice,
    Movement(usize),
    Loose,
    Outlet,
}

impl Match {
    pub fn enable_central_training(&mut self) -> usize {
        self.enable_version_two();
        self.training = true;
        self.controlled = 6;
        self.central = Some(Phase::Opening);
        6
    }

    pub(super) fn central_tick(&mut self) {
        self.sub_tick_ms = 0;
        match self.central.unwrap() {
            Phase::Opening => {
                for (i, a) in self.p.iter_mut().enumerate() {
                    let (x, y) = FORM[i % 11];
                    a.p = if i < 11 {
                        pt(x * 0.58, y)
                    } else {
                        pt(105. - x * 0.45, 68. - y)
                    };
                }
                for (i, x, y) in [
                    (2, 47., 38.),
                    (6, 51., 34.),
                    (7, 57., 34.),
                    (17, 57., 35.45),
                    (18, 60., 44.),
                    (20, 46., 34.),
                ] {
                    self.p[i].p = pt(x, y);
                }
                self.take(2);
                self.pass(6);
                self.central = Some(Phase::Feed);
            }
            phase @ (Phase::Feed | Phase::Link) => {
                self.fly(11);
                if self.owner == Some(if phase == Phase::Feed { 6 } else { 7 }) {
                    if phase == Phase::Feed {
                        self.pass(7);
                        self.central = Some(Phase::Link);
                    } else {
                        self.central = Some(Phase::Choice);
                        self.note("Số 6 · Giữ vị trí hay chạy vượt bóng?", "");
                    }
                } else if self.owner.is_some() || self.pause > 0 || self.k > 40 {
                    self.finished = true;
                }
            }
            Phase::Choice => {
                self.central = Some(Phase::Movement(self.k));
            }
            Phase::Movement(start) => {
                self.move_in_order(17, std::iter::once(6));
                if self.k - start >= 16 {
                    self.spill_control(7, pt(0., 5.));
                    self.central = Some(Phase::Loose);
                }
            }
            Phase::Loose => {
                self.loose_step();
                if self.owner == Some(17) {
                    self.coordinate_cover(7);
                    let receiver = if self.clearance(self.b, self.p[20].p, 0.12) > 1.4 {
                        20
                    } else {
                        18
                    };
                    self.pass(receiver);
                    self.central = Some(Phase::Outlet);
                } else if self.owner.is_some() || self.pause > 0 {
                    self.finished = true;
                }
            }
            Phase::Outlet => {
                self.move_in_order(7, [2, 7].into_iter());
                self.fly(0);
                if self.owner.is_some() || self.pause > 0 || self.k > 100 {
                    self.finished = true;
                    self.note("Hết lượt · Xem lại đường chuyền", "");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fatigue_changes_ground_covered_before_the_same_heavy_touch() {
        let mut opening = Match::new(42, true, None);
        opening.enable_central_training();
        opening.advance(None).unwrap();
        let run = |fatigue| {
            let mut branch = opening.clone();
            branch.p[6].fatigue = fatigue;
            branch.advance_limit(Some(&json!("runBeyond")), 10).unwrap();
            (branch.p[6].p.x, branch.owner, branch.totals)
        };
        let (fresh, owner, totals) = run(0.);
        let (tired, other, tired_totals) = run(1.);
        assert!(fresh > tired + 0.5);
        assert_eq!((owner, totals), (other, tired_totals));
    }
    #[test]
    fn same_heavy_touch_produces_different_outlets() {
        let mut opening = Match::new(42, true, None);
        opening.enable_central_training();
        let prefix = opening.advance(None).unwrap();
        assert!(prefix.decision.is_some());
        let mut outlets = Vec::new();
        let mut covers = Vec::new();
        for choice in ["hold", "runBeyond"] {
            let mut branch = opening.clone();
            let mut batch = branch.advance(Some(&json!(choice))).unwrap();
            while !batch.finished {
                batch = branch.advance(None).unwrap();
            }
            assert_eq!(
                &opening.records[..],
                &branch.records[..opening.records.len()]
            );
            let heavy = branch
                .records
                .iter()
                .find(|r| r.incident == Incident::HeavyTouch)
                .unwrap();
            let regain = branch
                .records
                .iter()
                .find(|r| r.action == heavy.action && r.incident == Incident::Interception)
                .unwrap();
            assert_eq!(regain.actor, Some(17));
            let outlet = branch
                .records
                .iter()
                .rev()
                .find(|r| r.incident == Incident::PassPlayed)
                .unwrap();
            let receiver = outlet.execution.as_ref().unwrap().receiver.unwrap();
            assert_eq!(branch.owner, Some(receiver));
            outlets.push(receiver);
            covers.push(branch.cover[0].unwrap().defender);
        }
        assert_eq!(outlets, [18, 20]);
        assert_eq!(covers, [6, 2]);
    }
}
