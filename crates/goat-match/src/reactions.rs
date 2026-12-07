//! In-memory clash and marker state. A reaction is identified by its
//! meaning, independent of presentation order.

use crate::{
    beats::DisciplineEvent,
    discipline::{resolve_card, FoulRisk, RefPersonality},
};
use goat_rng::RngSource;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reaction {
    Call,
    Approach,
    Shove,
    Restrain,
    Intervene,
}

impl Reaction {
    pub fn label(self) -> &'static str {
        match self {
            Self::Call => "Gọi đồng đội dừng lại, có thể không nghe",
            Self::Approach => "Chạy tới can ngăn, mất một nhịp",
            Self::Shove => "Đẩy đối thủ, có nguy cơ nhận thẻ",
            Self::Restrain => "Ghìm mình, mất một nhịp",
            Self::Intervene => "Kéo đồng đội ra trước khi anh ấy đẩy trả",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clash {
    pub near: bool,
    pub ticks_left: u8,
    pub hot: bool,
    pub protects: bool,
    pub frustration: u8,
    pub composure: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Continue(Clash),
    Prevented,
    PlayerShoved,
    TeammateShoved,
}

impl Clash {
    fn heated(self) -> bool {
        self.hot && self.frustration > self.composure
    }

    pub fn cue(&self) -> &'static str {
        if !self.near {
            "Đồng đội sắp đẩy trả. Bạn còn ở xa."
        } else if self.heated() {
            "Đồng đội sắp đẩy trả ngay cạnh bạn. Bạn quá nóng để can ngăn ngay."
        } else {
            "Đồng đội sắp đẩy trả ngay cạnh bạn. Bạn còn đủ bình tĩnh để kéo anh ấy ra."
        }
    }

    pub fn options(self) -> Vec<Reaction> {
        use Reaction::*;
        if self.ticks_left == 0 {
            vec![]
        } else if !self.near {
            vec![Call, Approach]
        } else if self.heated() {
            vec![Shove, Restrain]
        } else {
            vec![Intervene, Restrain]
        }
    }

    /// Called only while a clash is open.
    pub fn preferred(self) -> Reaction {
        if !self.near {
            if self.protects {
                Reaction::Approach
            } else {
                Reaction::Call
            }
        } else if self.heated() {
            Reaction::Shove
        } else {
            Reaction::Intervene
        }
    }

    pub fn act(mut self, action: Reaction, rng: &mut impl RngSource) -> Option<Outcome> {
        use Reaction::*;
        if !self.options().contains(&action) {
            return None;
        }
        Some(match action {
            Shove => Outcome::PlayerShoved,
            Approach | Restrain => {
                self.ticks_left -= 1;
                self.near = true;
                if action == Restrain {
                    self.hot = false;
                }
                if self.ticks_left == 0 {
                    Outcome::TeammateShoved
                } else {
                    Outcome::Continue(self)
                }
            }
            Call | Intervene => {
                let base = if action == Call { 20 } else { 50 };
                if rng.next_range_u8(0, 99) < base + self.composure.min(99) / 3 {
                    Outcome::Prevented
                } else {
                    Outcome::TeammateShoved
                }
            }
        })
    }
}

/// Use the live push risk and neutral reputation/aggression in this trial.
/// The caller supplies the actual offender's frustration and prior bookings.
pub fn shove_card(
    referee: RefPersonality,
    frustration: u8,
    yellows: u8,
    rng: &mut impl RngSource,
) -> Option<DisciplineEvent> {
    resolve_card(
        &FoulRisk {
            foul_chance: 85,
            serious: false,
        },
        50,
        frustration.into(),
        50,
        referee,
        yellows,
        rng,
    )
}

/// Sparse observations for one match, keyed by both actors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerMemory<Id>(Vec<(Id, Id)>);

impl<Id> Default for MarkerMemory<Id> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<Id: Copy + Eq> MarkerMemory<Id> {
    pub fn observe_cut(&mut self, marker: Id, dribbler: Id) {
        if !self.locks_inside(marker, dribbler) {
            self.0.push((marker, dribbler));
        }
    }

    pub fn locks_inside(&self, marker: Id, dribbler: Id) -> bool {
        self.0.contains(&(marker, dribbler))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Reaction::*;

    struct Roll(u64);
    impl RngSource for Roll {
        fn next_u64(&mut self) -> u64 {
            self.0
        }
    }

    fn heated() -> Clash {
        Clash {
            near: true,
            ticks_left: 2,
            hot: true,
            protects: false,
            frustration: 80,
            composure: 50,
        }
    }

    #[test]
    fn ac10_6_distance_precedes_temperament() {
        assert_eq!(heated().options(), [Shove, Restrain]);
        for calm in [
            Clash {
                hot: false,
                ..heated()
            },
            Clash {
                composure: 90,
                ..heated()
            },
        ] {
            assert!(calm.options().contains(&Intervene));
        }
        for hot in [true, false] {
            for protects in [true, false] {
                let far = Clash {
                    near: false,
                    hot,
                    protects,
                    ..heated()
                };
                assert_eq!(far.options(), [Call, Approach]);
                assert_eq!(far.preferred(), if protects { Approach } else { Call });
                assert_eq!(far.act(Intervene, &mut Roll(0)), None);
            }
        }
    }

    #[test]
    fn ac10_7_recheck_after_one_tick_and_attribute_shove_by_action() {
        for (clash, action) in [
            (heated(), Restrain),
            (
                Clash {
                    near: false,
                    hot: false,
                    ..heated()
                },
                Approach,
            ),
        ] {
            let mut rng = Roll(0);
            let Some(Outcome::Continue(next)) = clash.act(action, &mut rng) else {
                panic!()
            };
            assert_eq!(next.ticks_left, 1);
            assert_eq!(next.act(Intervene, &mut rng), Some(Outcome::Prevented));
            assert_eq!(
                next.act(Intervene, &mut Roll(99)),
                Some(Outcome::TeammateShoved)
            );
            let late = Clash {
                ticks_left: 1,
                ..clash
            };
            assert_eq!(late.act(action, &mut rng), Some(Outcome::TeammateShoved));
        }
        let mut buttons = heated().options();
        buttons.reverse();
        assert_eq!(
            heated().act(buttons[1], &mut Roll(99)),
            Some(Outcome::PlayerShoved)
        );
        assert_eq!(
            shove_card(RefPersonality::Balanced, 80, 0, &mut Roll(0)),
            Some(DisciplineEvent::YellowCard)
        );
        assert_eq!(
            shove_card(RefPersonality::Balanced, 80, 1, &mut Roll(0)),
            Some(DisciplineEvent::RedCard)
        );
    }

    #[test]
    fn ac10_8_memory_belongs_to_observer_and_target() {
        let mut memory = MarkerMemory::default();
        memory.observe_cut(1, 2);
        assert!(memory.locks_inside(1, 2));
        assert!(!memory.locks_inside(3, 2));
        assert!(!memory.locks_inside(1, 4));
        assert!(!MarkerMemory::default().locks_inside(1, 2));
    }
}
