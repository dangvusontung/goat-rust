//! Resolve drill responsibilities from positions. Slot numbers only identify the starting lineup.
use super::*;

#[derive(Clone, Copy, Serialize, Deserialize)]
pub(super) struct WideRoles {
    pub(super) carrier: usize,
    pub(super) support: usize,
    pub(super) runner: usize,
    pub(super) press: usize,
    pub(super) cover: usize,
}

impl Match {
    pub(super) fn wide_roles(&self) -> WideRoles {
        self.wide_roles.unwrap_or(WideRoles {
            carrier: 8,
            support: 6,
            runner: 9,
            press: 14,
            cover: 13,
        })
    }
    pub(super) fn assign_wide_roles(
        &mut self,
        carrier: usize,
        attackers: [usize; 2],
        defenders: [usize; 2],
    ) {
        let from = self.p[carrier].p;
        let mut attack = attackers;
        attack.sort_by(|&a, &b| dist(self.p[a].p, from).total_cmp(&dist(self.p[b].p, from)));
        let mut defence = defenders;
        defence.sort_by(|&a, &b| self.arrival(a, from).total_cmp(&self.arrival(b, from)));
        self.wide_roles = Some(WideRoles {
            carrier,
            support: attack[0],
            runner: attack[1],
            press: defence[0],
            cover: defence[1],
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn assignments_follow_geometry_under_slot_permutation_and_rotation() {
        let mut m = Match::new(42, true, None);
        m.enable_version_two();
        m.enable_wide_training(false, false);
        m.start_training();
        let original = m.wide_roles();
        let mut other = m.clone();
        other.p.swap(13, 14);
        other.p.swap(6, 9);
        for p in &mut other.p {
            p.p = pt(105. - p.p.x, 68. - p.p.y);
            p.dx = -p.dx;
            p.dy = -p.dy;
        }
        other.assign_wide_roles(8, [6, 9], [13, 14]);
        let changed = other.wide_roles();
        assert_ne!(original.press, changed.press);
        assert_ne!(original.support, changed.support);
        assert_ne!(original.cover, changed.cover);
    }
}
