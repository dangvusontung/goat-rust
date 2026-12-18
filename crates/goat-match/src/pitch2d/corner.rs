use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct CornerPlan {
    taker: usize,
    support: usize,
    near: usize,
    far: usize,
    second: usize,
    cover: usize,
    near_marker: usize,
    far_marker: usize,
    outlet: usize,
}

impl Match {
    pub(super) fn corner_plan(&self, taker: usize) -> CornerPlan {
        let t = taker / 11;
        let mut available: Vec<_> = (t * 11 + 1..t * 11 + 11)
            .filter(|&i| self.active(i) && i != taker)
            .collect();
        let mut choose = |p: Point| {
            available.sort_by(|&i, &j| dist(self.p[j].p, p).total_cmp(&dist(self.p[i].p, p)));
            available.pop().unwrap()
        };
        let from = self.p[taker].p;
        let near_y = if from.y < 34. { 30. } else { 38. };
        let support = choose(pt(self.x(t, 97.), from.y + (34. - from.y).signum() * 6.));
        let near = choose(pt(self.x(t, 99.), near_y));
        let far = choose(pt(self.x(t, 99.), 68. - near_y));
        let second = choose(pt(self.x(t, 84.), 34.));
        let cover = choose(pt(self.x(t, 61.), 34.));
        let d = (1 - t) * 11;
        let mut defenders: Vec<_> = (d + 1..d + 11).filter(|&i| self.active(i)).collect();
        defenders.sort_by(|&i, &j| {
            self.x(t, self.p[i].p.x)
                .total_cmp(&self.x(t, self.p[j].p.x))
        });
        let outlet = defenders[0];
        CornerPlan {
            taker,
            support,
            near,
            far,
            second,
            cover,
            near_marker: defenders.pop().unwrap(),
            far_marker: defenders.pop().unwrap(),
            outlet,
        }
    }

    pub(super) fn organize_corner(&mut self) {
        let Some(p) = self.corner_plan else {
            return;
        };
        let t = p.taker / 11;
        let from = self.p[p.taker].p;
        let side = if from.y < 34. { 1. } else { -1. };
        let near = 34. - side * 4.;
        let far = 34. + side * 4.;
        let outlet_y = 34. + side * 16.;
        for (slot, x, y) in [
            (p.support, 97., from.y + side * 6.),
            (p.near, 99., near),
            (p.far, 99., far),
            (p.second, 84., 34.),
            (p.cover, 60., 34. + side * 6.),
            (p.near_marker, 100., near),
            (p.far_marker, 100., far),
            (p.outlet, 55., outlet_y),
        ] {
            let target = pt(self.x(t, x), y);
            let a = &mut self.p[slot];
            let length = dist(a.p, target).max(0.01);
            let speed = length.min(3.6);
            a.dx = (target.x - a.p.x) / length * speed;
            a.dy = (target.y - a.p.y) / length * speed;
            a.p = pt(a.p.x + a.dx * 0.2, a.p.y + a.dy * 0.2);
        }
    }

    pub fn play_short_corner(&mut self) -> Result<(), &'static str> {
        let _math = math::enter(self.portable_math);
        let p = self.corner_plan.ok_or("No short corner available")?;
        if self.finished || self.restart != Some(Restart::Corner) {
            return Err("No corner pending");
        }
        self.restart = None;
        self.pause = 0;
        self.restarted_by = Some((Restart::Corner, p.taker));
        self.exempt_delivery = true;
        self.pass(p.support);
        self.corner_plan = None;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn short_delivery_leaves_second_ball_cover_and_opposing_outlet() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        m.kickoff(0);
        m.b = pt(105., 0.);
        m.stop(Restart::Corner);
        let r = m.corner_plan.unwrap();
        for _ in 0..40 {
            m.organize_corner();
        }
        let outlet = m.p[r.outlet].p;
        assert!(m.x(0, outlet.x) < m.x(0, m.p[r.near_marker].p.x));
        assert!(m.x(0, m.p[r.cover].p.x) < m.x(0, m.p[r.second].p.x));
        m.play_short_corner().unwrap();
        assert_eq!(m.flight.unwrap().target, Some(r.support));
        assert_eq!(m.totals[0].corners, 1);
    }
}
