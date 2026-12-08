//! Five substitutions in three opportunities per team. The same stoppage is one opportunity.
use super::*;

#[derive(Default, Clone, Serialize, Deserialize)]
pub(super) struct Bench {
    entries: Vec<Reserve>,
    used: [usize; 2],
    windows: [usize; 2],
    last_window: [Option<usize>; 2],
    stoppage: usize,
}

#[derive(Clone, Serialize, Deserialize)]
struct Reserve {
    team: usize,
    player: Player,
    entered: bool,
}

impl Match {
    pub fn register_reserve(
        &mut self,
        team: usize,
        view: &PlayerView,
    ) -> Result<usize, &'static str> {
        if !self.bounded
            || team > 1
            || self.k != 0
            || self.bench.entries.iter().filter(|r| r.team == team).count() >= 15
        {
            return Err("Invalid bench registration");
        }
        let mut player = Player::default();
        player.skills = view
            .current
            .map(|v| (v.to_int().clamp(1, 99) as f64 - 50.) / 49.);
        player.v = 6.1 + 1.6 * player.skills[AttrId::SprintSpeed as usize];
        let id = 22 + self.bench.entries.len();
        self.bench.entries.push(Reserve {
            team,
            player,
            entered: false,
        });
        Ok(id)
    }

    pub fn substitute(&mut self, slot: usize, reserve: usize) -> Result<(), &'static str> {
        if !self.bounded
            || self.training
            || self.finished
            || self.pause == 0
            || slot >= 22
            || !self.active(slot)
        {
            return Err("Substitution unavailable");
        }
        let team = slot / 11;
        let entry = reserve
            .checked_sub(22)
            .and_then(|i| self.bench.entries.get(i))
            .ok_or("Unknown substitute")?;
        if entry.team != team || entry.entered || self.bench.used[team] >= 5 {
            return Err("Ineligible substitute");
        }
        let new_window = self.bench.last_window[team] != Some(self.bench.stoppage);
        if new_window && self.bench.windows[team] >= 3 {
            return Err("No substitution window remaining");
        }
        let outgoing = self.identities[slot];
        let mut player = entry.player;
        player.p = self.p[slot].p;
        self.bench.entries[reserve - 22].entered = true;
        self.bench.used[team] += 1;
        if new_window {
            self.bench.windows[team] += 1;
            self.bench.last_window[team] = Some(self.bench.stoppage);
        }
        self.next_action += 1;
        self.record(
            self.next_action,
            team,
            Some(slot),
            None,
            Incident::Substitution {
                outgoing,
                incoming: reserve,
            },
        );
        self.identities[slot] = reserve;
        self.p[slot] = player;
        self.cautions[slot] = 0;
        self.press_assignment[team] = None;
        Ok(())
    }

    pub(super) fn begin_window(&mut self) {
        self.bench.stoppage += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserves_are_team_specific_and_windows_are_counted_once() {
        let mut m = Match::new(42, false, None);
        m.enable_version_two();
        for _ in 0..6 {
            m.register_reserve(0, &PlayerView::zeroed("Reserve"))
                .unwrap();
        }
        m.register_reserve(1, &PlayerView::zeroed("Opponent"))
            .unwrap();
        assert!(m.substitute(8, 22).is_err());
        m.kickoff(0);
        m.stop(Restart::Corner);
        assert!(m.substitute(8, 28).is_err());
        m.substitute(8, 22).unwrap();
        m.substitute(9, 23).unwrap();
        assert!(m.substitute(10, 23).is_err());
        m.stop(Restart::Corner);
        m.substitute(6, 24).unwrap();
        m.stop(Restart::Throw);
        m.substitute(7, 25).unwrap();
        m.stop(Restart::Throw);
        assert!(m.substitute(4, 26).is_err());
        assert_eq!(m.bench.windows, [3, 0]);
        assert!(m.records.iter().any(|r| r.incident
            == Incident::Substitution {
                outgoing: 8,
                incoming: 22
            }));
    }
}

impl Match {
    pub fn reserves_for(&self, team: usize) -> Vec<usize> {
        self.bench
            .entries
            .iter()
            .enumerate()
            .filter(|(_, r)| r.team == team && !r.entered)
            .map(|(i, _)| 22 + i)
            .collect()
    }
}
