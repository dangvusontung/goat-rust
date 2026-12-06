use super::*;

impl Trial {
    pub(super) fn step(&mut self) {
        if self.phase == Phase::Build {
            self.build();
        }
        match self.phase {
            Phase::Movement => {
                let pressured = self.input.pressure >= 50;
                let cue = match (self.input.high_line, pressured) {
                    (true, true) => "Hàng thủ dâng cao. Người chuyền bị áp sát.",
                    (true, false) => "Hàng thủ dâng cao. Đồng đội ngẩng đầu tìm người chạy.",
                    (false, true) => "Hàng thủ lùi sâu. Người chuyền cần lối thoát.",
                    (false, false) => "Hàng thủ lùi sâu. Trước mặt đồng đội còn khoảng trống.",
                };
                let preferred = if self.input.high_line && self.stamina >= 25 {
                    Action::Run
                } else {
                    Action::Support
                };
                self.offer(cue, vec![Action::Run, Action::Support], preferred);
            }
            Phase::Defend => self.offer(
                "Người cầm bóng ở gần bạn. Một đối thủ khác đang chạy sau lưng.",
                vec![Action::Press, Action::Cover],
                if self.stamina >= 40 {
                    Action::Press
                } else {
                    Action::Cover
                },
            ),
            Phase::Ball(gap) => self.ball(gap),
            Phase::AwaitPass(gap, deep) => self.partner_pass(gap, deep),
            Phase::Clash(c) => self.offer(
                c.cue(),
                c.options().into_iter().map(Action::React).collect(),
                Action::React(c.preferred()),
            ),
            Phase::Build => {}
        }
    }

    /// Zone 0 is our box, 4 theirs. Line strength and numbers affect retention.
    /// Late in the segment, a trailing or outnumbered side plays more directly.
    fn build(&mut self) {
        let side = usize::from(!self.home);
        let opp = 1 - side;
        let progress = if self.home { self.zone } else { 4 - self.zone };
        let line = match progress {
            0..=1 => 0,
            2 => 1,
            _ => 2,
        };
        let late = self.input.minutes - self.minute() < 5;
        let direct = if late && self.score[side] != self.score[opp] {
            self.score[side] < self.score[opp]
        } else {
            self.men[side] < self.men[opp] || (self.home && self.input.style == Style::Direct)
        };
        let edge = i32::from(self.input.strengths[side][line])
            - i32::from(self.input.strengths[opp][2 - line])
            + 12 * (i32::from(self.men[side]) - i32::from(self.men[opp]));
        let roll = self.rng.next_range_u8(0, 99);
        if self.active == [true, true] && roll < 2 {
            self.phase = Phase::Clash(Clash {
                near: self.zone >= 3,
                ticks_left: self.rng.next_range_u8(1, 3),
                hot: self.input.hot,
                protects: self.input.protects,
                frustration: self.mind.frustration as u8,
                composure: self.input.composure,
            });
        } else if self.active[0] && self.zone >= 2 && roll < 14 + self.zone * 2 {
            self.phase = if !self.home {
                Phase::Defend
            } else if self.active[1] && self.zone < 4 {
                Phase::Movement
            } else {
                Phase::Ball(None)
            };
        } else if roll >= 65 {
            self.log(
                None,
                if self.home {
                    "Đội nhà luân chuyển bóng."
                } else {
                    "Đối phương luân chuyển bóng."
                },
            );
        } else if progress == 4 {
            let goal = i32::from(self.rng.next_range_u8(0, 99)) < (9 + edge / 4).clamp(3, 30);
            self.end_shot(None, goal);
        } else {
            self.log(
                None,
                match (self.home, direct) {
                    (true, true) => "Đội nhà lên bóng dài.",
                    (true, false) => "Đội nhà phối hợp ngắn.",
                    (false, true) => "Đối phương lên bóng dài.",
                    (false, false) => "Đối phương phối hợp ngắn.",
                },
            );
            let retention = (68 + edge / 2 - if direct { 14 } else { 0 }).clamp(15, 92);
            if i32::from(self.rng.next_range_u8(0, 99)) >= retention {
                self.turnover();
            } else {
                let distance = if direct { 2 } else { 1 };
                self.zone = if self.home {
                    (self.zone + distance).min(4)
                } else {
                    self.zone.saturating_sub(distance)
                };
                self.log(None, "Bóng qua tuyến.");
            }
        }
    }

    fn turnover(&mut self) {
        self.home = !self.home;
        self.phase = Phase::Build;
        self.possession += 1;
        self.log(
            None,
            if self.home {
                "Đội nhà giành bóng."
            } else {
                "Đối phương giành bóng."
            },
        );
    }

    fn locked(&self) -> bool {
        self.memory
            .locks_inside(self.input.marker.id, self.input.player.id)
    }

    fn ball(&mut self, previous: Option<Gap>) {
        let gap = previous.or_else(|| {
            self.active[1].then(|| {
                Gap::open(
                    self.now,
                    self.input.high_line,
                    true,
                    self.input.pressure,
                    self.input.player.vision,
                    &mut self.rng,
                )
            })
        });
        self.phase = Phase::Ball(gap);
        let mut choices = vec![Action::Cut, Action::Reset];
        let mut preferred = Action::Cut;
        let flank = self.locked() && self.lane == Side::Centre;
        if flank {
            choices.push(Action::Flank);
            preferred = Action::Flank;
        }
        if self.active[1] {
            choices.push(Action::Hold);
        }
        let seen = gap.is_some_and(|g| g.can_pass(self.now));
        if seen {
            choices.push(Action::Through);
            preferred = Action::Through;
        }
        if self.zone == 4 {
            choices.push(Action::Shoot);
            preferred = Action::Shoot;
        }
        let cue = match (flank, seen) {
            (true, true) => "Người kèm khóa trong, biên trống. Bạn thấy khe chuyền cho đồng đội.",
            (true, false) => "Người kèm khóa trong, biên trống.",
            (false, true) => "Bạn có bóng trước người kèm và thấy khe chuyền cho đồng đội.",
            (false, false) => "Bạn có bóng. Người kèm chắn đường tới cầu môn.",
        };
        self.offer(cue, choices, preferred);
    }

    fn contest(&mut self, skill: u8, modifier: i32) -> bool {
        let won = resolve_contest(
            Fixed::from_int(skill.into()),
            self.input.marker.defence,
            &self.mind,
            Fixed::from_int(self.stamina.into()),
            modifier,
            &mut self.rng,
        );
        let sign = if won { 1 } else { -1 };
        self.mind.apply(
            &HeadspaceDelta {
                confidence: sign,
                flow: sign,
                frustration: -3 * sign,
            },
            Fixed::from_int(self.input.composure.into()),
        );
        won
    }

    pub(super) fn resolve(&mut self, action: Action) {
        use Action::*;
        let player = self.input.player;
        let cost = match action {
            Run | Press => 5,
            Cut | Flank | React(Reaction::Approach) => 3,
            Reset => 0,
            _ => 1,
        };
        self.stamina = self.stamina.saturating_sub(cost);
        self.log(Some(player.id), action.label());
        self.events.last_mut().unwrap().action = Some(action);
        let old = self.phase;
        self.phase = Phase::Build;
        match action {
            Run | Support => {
                let deep = action == Run;
                let gap = Gap::open(
                    self.now,
                    self.input.high_line,
                    deep,
                    self.input.pressure,
                    self.input.partner.vision,
                    &mut self.rng,
                );
                self.phase = Phase::AwaitPass(gap, deep);
                self.log(
                    Some(self.input.marker.id),
                    if deep == self.input.high_line {
                        "Người kèm bị kéo khỏi vị trí."
                    } else {
                        "Người kèm theo sát."
                    },
                );
                self.partner_pass(gap, deep);
            }
            Press | Cover => {
                let press = action == Press;
                if self.contest(player.defence, if press { -5 } else { 10 }) {
                    self.turnover();
                    if press {
                        self.phase = Phase::Ball(None);
                    } else {
                        self.zone = self.zone.saturating_sub(1);
                    }
                    self.log(
                        Some(player.id),
                        if press {
                            "Bạn đoạt bóng trên cao."
                        } else {
                            "Bạn chặn đường bóng rồi nhả về."
                        },
                    );
                } else {
                    self.zone = self.zone.saturating_sub(if press { 2 } else { 1 });
                    self.log(Some(player.id), "Đối thủ vượt qua tuyến áp sát.");
                }
            }
            Cut | Flank | Hold => {
                let bonus = match action {
                    Cut if self.locked() => -15,
                    Flank => 16,
                    Hold => 24,
                    _ => 0,
                };
                if action == Cut {
                    self.memory.observe_cut(self.input.marker.id, player.id);
                }
                if self.contest(player.control, bonus) {
                    if action == Hold {
                        self.phase = old;
                        self.log(
                            Some(player.id),
                            "Bạn che được bóng, thêm một nhịp trôi qua.",
                        );
                    } else {
                        self.zone = (self.zone + 1).min(4);
                        self.lane = if action == Cut {
                            Side::Centre
                        } else if self.possession.is_multiple_of(2) {
                            Side::Left
                        } else {
                            Side::Right
                        };
                        self.phase = Phase::Ball(None);
                        self.log(Some(player.id), "Bạn vượt qua người kèm.");
                    }
                } else {
                    self.turnover();
                }
            }
            Shoot => {
                let goal = self.contest(
                    player.finishing,
                    if self.lane == Side::Centre { -18 } else { -35 },
                );
                self.end_shot(Some(player.id), goal);
            }
            Reset => {
                self.zone = self.zone.saturating_sub(1);
                self.lane = Side::Centre;
                self.log(Some(player.id), "Bóng trở về tuyến sau.");
            }
            Through => {
                let Phase::Ball(Some(gap)) = old else {
                    unreachable!()
                };
                self.deliver(gap, false, true);
            }
            React(r) => {
                let Phase::Clash(c) = old else { unreachable!() };
                self.react(c, r);
            }
        }
    }

    fn partner_pass(&mut self, gap: Gap, deep: bool) {
        let partner = self.input.partner;
        if gap.teammate_passes(self.now, self.input.pressure, partner.passing) {
            self.deliver(gap, true, deep);
        } else if gap.can_pass(self.now) || self.now >= gap.closes {
            self.phase = Phase::Build;
            self.zone = self.zone.saturating_sub(1);
            self.log(
                Some(partner.id),
                if gap.can_pass(self.now) {
                    "Đồng đội bị ép trả về."
                } else {
                    "Đồng đội không thấy đường chuyền kịp và trả bóng về."
                },
            );
        } else {
            self.log(Some(partner.id), "Đồng đội vẫn giữ bóng.");
        }
    }

    fn deliver(&mut self, gap: Gap, to_player: bool, deep: bool) {
        let (from, to) = if to_player {
            (self.input.partner, self.input.player)
        } else {
            (self.input.player, self.input.partner)
        };
        self.log(Some(from.id), "Đường chuyền rời chân.");
        let result = gap
            .release(
                self.now,
                from.passing,
                self.input.marker.defence,
                to.control,
                &mut self.rng,
            )
            .expect("visible open gap");
        self.phase = Phase::Build;
        match result {
            Delivery::Received => {
                self.zone = if deep { (self.zone + 1).min(4) } else { 2 };
                self.lane = Side::Centre;
                if to_player {
                    self.phase = Phase::Ball(None);
                }
                self.log(
                    Some(to.id),
                    if to_player {
                        "Bạn nhận bóng."
                    } else {
                        "Đồng đội nhận bóng."
                    },
                );
                if !to_player && self.zone == 4 {
                    // Separate first-time shot, never equate delivery with a goal.
                    let goal = crate::passing::shoot(
                        to.finishing,
                        self.input.strengths[1][0],
                        &mut self.rng,
                    );
                    self.end_shot(Some(to.id), goal);
                }
            }
            failure => {
                let (id, reason) = match failure {
                    Delivery::Wide => (from.id, "Chuyền lệch đích."),
                    Delivery::Intercepted => (self.input.marker.id, "Hậu vệ cắt bóng."),
                    _ => (to.id, "Khống chế lỗi."),
                };
                self.log(Some(id), reason);
                self.turnover();
            }
        }
    }

    fn end_shot(&mut self, actor: Option<ActorId>, goal: bool) {
        if goal {
            self.score[usize::from(!self.home)] += 1;
            self.log(
                actor,
                if self.home {
                    "Đội nhà ghi bàn!"
                } else {
                    "Đối phương ghi bàn!"
                },
            );
            self.zone = 2;
            self.lane = Side::Centre;
        } else {
            self.log(actor, "Cú sút không thành bàn.");
        }
        self.turnover();
    }

    fn react(&mut self, c: Clash, r: Reaction) {
        let index = match c.act(r, &mut self.rng).expect("validated reaction") {
            Outcome::Continue(next) => {
                self.phase = Phase::Clash(next);
                self.log(Some(self.input.player.id), "Vẫn còn kịp can thiệp.");
                return;
            }
            Outcome::Prevented => {
                self.log(Some(self.input.player.id), "Đã ngăn được cú đẩy.");
                return;
            }
            Outcome::PlayerShoved => 0,
            Outcome::TeammateShoved => 1,
        };
        let actor = Some(if index == 0 {
            self.input.player.id
        } else {
            self.input.partner.id
        });
        self.log(
            actor,
            if index == 0 {
                "Bạn đã đẩy đối thủ."
            } else {
                "Đồng đội đã đẩy trả."
            },
        );
        let frustration = if index == 0 { c.frustration } else { 80 };
        match reactions::shove_card(
            self.input.referee,
            frustration,
            self.yellows[index],
            &mut self.rng,
        ) {
            Some(DisciplineEvent::YellowCard) => {
                self.yellows[index] += 1;
                self.log(actor, "Thẻ vàng vì đẩy người.");
            }
            Some(DisciplineEvent::RedCard) => {
                self.active[index] = false;
                self.men[0] -= 1;
                self.log(
                    actor,
                    if index == 0 {
                        "Bạn nhận thẻ đỏ và rời sân."
                    } else {
                        "Đồng đội nhận thẻ đỏ và rời sân."
                    },
                );
            }
            None => {}
        }
    }
}
