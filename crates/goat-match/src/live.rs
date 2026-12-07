//! Coarse pitch simulation. Zone 0 is our box, 4 is theirs.
//! Only the current decision exists. Action identity survives menu filtering.
use super::*;
use crate::discipline::FoulRisk;
use goat_traits::TraitId;

#[derive(Debug, Default, Clone, Copy)]
pub struct Temperament {
    pub quick_temper: bool,
    pub protective: bool,
}
impl Temperament {
    /// Stable provisional profile without introducing career save fields.
    pub fn from_seed(seed: u64) -> Self {
        Self {
            quick_temper: seed & 1 != 0,
            protective: seed & 2 != 0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Pass,
    Wide,
    Carry,
    Shoot,
    Square,
    Run,
    Support,
    Press,
    Cover,
    Approach,
    Call,
    Push,
    Separate,
    Pull,
    Wait,
}
use Action::*;
impl Action {
    pub(super) fn social(self) -> bool {
        matches!(self, Approach | Call | Push | Separate | Pull | Wait)
    }
    pub(super) fn certain(self) -> bool {
        matches!(self, Wait | Push | Approach)
    }
    pub(super) fn risk(self, success: bool) -> Option<FoulRisk> {
        let foul_chance = match self {
            Push => 85,
            Press if !success => 32,
            _ => return None,
        };
        Some(FoulRisk {
            foul_chance,
            serious: false,
        })
    }
    fn choice(self, p: &Pitch) -> GeneratedChoice {
        use AttrId::*;
        let (text, primary, difficulty, good, bad) = match self {
            Pass => (
                "Recycle possession",
                ShortPassing,
                32,
                "A teammate takes over deeper.",
                "The pass is cut out.",
            ),
            Wide => (
                "Go outside",
                Acceleration,
                49,
                "You burst down the open flank.",
                "The cover arrives first.",
            ),
            Carry => (
                "Cut inside",
                CloseControl,
                if p.read_inside { 76 } else { 51 },
                "You beat the marker inside.",
                "The marker steals it.",
            ),
            Shoot => ("Shoot", Finishing, 72, "Goal!", "The keeper gathers."),
            Square => (
                "Slide it across goal",
                Vision,
                69,
                "Your teammate scores!",
                "The defence clears.",
            ),
            Run => (
                "Sprint beyond the marker",
                AttPositioning,
                54,
                "The pass finds you in space.",
                "The marker intercepts.",
            ),
            Support => (
                "Drop short for the ball",
                BallControl,
                36,
                "You receive deeper.",
                "The press wins the ball.",
            ),
            Press => (
                "Step up and tackle",
                StandingTackle,
                58,
                "You win the ball.",
                "You arrive late.",
            ),
            Cover => (
                "Track the runner",
                Marking,
                42,
                "They have to play backwards.",
                "The runner gets behind you.",
            ),
            Approach => ("Run over", Acceleration, 0, "You close the distance.", ""),
            Call => (
                "Call your teammate back",
                Composure,
                if p.trust { 29 } else { 58 },
                "He listens and walks away.",
                "He ignores the call and shoves back.",
            ),
            Push => (
                "Shove the opponent",
                Aggression,
                0,
                "You shove him. The referee steps in.",
                "",
            ),
            Separate => (
                "Step between them",
                Composure,
                42,
                "Both step back.",
                "Your teammate pushes past you and shoves back.",
            ),
            Pull => (
                "Pull your teammate away",
                Strength,
                40,
                "He follows you away.",
                "He breaks free and shoves back.",
            ),
            Wait => ("Hold back", Composure, 0, "You hold back for a breath.", ""),
        };
        let outcome = |ok| GeneratedOutcome {
            text: if ok { good } else { bad }.into(),
            output_delta: if self.social() {
                0
            } else if ok {
                if matches!(self, Shoot | Square) {
                    10
                } else {
                    3
                }
            } else {
                -3
            },
            headspace: HeadspaceDelta {
                confidence: if ok { 2 } else { -3 },
                frustration: if self == Wait {
                    -15
                } else if ok {
                    -3
                } else {
                    14
                },
                flow: if ok { 4 } else { -4 },
            },
            score_event: match (self, ok) {
                (Shoot, true) => Some(ScoreEvent::GoalFor),
                (Square, true) => Some(ScoreEvent::AssistFor),
                _ => None,
            },
            stamina_cost: if matches!(self, Run | Wide | Carry | Press | Approach) {
                3
            } else {
                0
            },
            momentum_delta: 0,
            possession_to: None,
            zone_to: None,
            chain: None,
        };
        GeneratedChoice {
            text: text.into(),
            primary,
            difficulty,
            foul_chance: 0,
            foul_serious: false,
            success_credit: None,
            failure_credit: None,
            success: outcome(true),
            failure: outcome(false),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct Pitch {
    pub minute: u32,
    pub actions: Vec<Action>,
    temperament: Temperament,
    pub(super) zone: i32,
    own: bool,
    read_inside: bool,
    trust: bool,
    near: bool,
    paused: bool,
    teammate_booked: bool,
    teammate_off: bool,
    retaliations: u32,
}
impl Pitch {
    pub fn new(temperament: Temperament) -> Self {
        Self {
            minute: 0,
            actions: vec![],
            temperament,
            zone: 2,
            own: true,
            read_inside: false,
            trust: false,
            near: false,
            paused: false,
            teammate_booked: false,
            teammate_off: false,
            retaliations: 0,
        }
    }
    pub fn pick(&self, ms: &ActiveMatchState, b: &GeneratedBeat) -> usize {
        self.actions
            .iter()
            .zip(&b.choices)
            .enumerate()
            .max_by_key(|(_, (a, c))| match **a {
                Push if ms.yellow_cards > 0 => -100,
                Push if self.temperament.quick_temper && ms.headspace.frustration >= 45 => 90,
                Pull | Approach if self.temperament.protective => 85,
                Call | Separate => 70,
                Wait => 40,
                Push | Approach => 0,
                _ => {
                    ms.setup.player_attrs[c.primary as usize].to_int() - i32::from(c.difficulty)
                        + match **a {
                            Shoot | Square => 48,
                            Run | Wide | Carry => 24,
                            Press if ms.yellow_cards > 0 => -30,
                            Press => 15,
                            _ => 0,
                        }
                }
            })
            .unwrap()
            .0
    }
    fn clash(&self, frustration: i32, composure: i32) -> Vec<Action> {
        if !self.near {
            return vec![Call, Approach];
        }
        let heated = self.temperament.quick_temper && !self.paused;
        let mut a = vec![];
        if heated {
            a.push(Push)
        }
        if !heated || frustration < composure {
            a.push(Separate)
        }
        if self.temperament.protective && (!heated || frustration < composure) {
            a.push(Pull)
        }
        a.push(Wait);
        a
    }
}

fn offer(ms: &mut ActiveMatchState, id: &str, cue: &str, actions: Vec<Action>) {
    let p = ms.live.as_mut().unwrap();
    let location = ["our box", "our half", "midfield", "their half", "their box"][p.zone as usize];
    ms.beats.push(GeneratedBeat {
        situation_id: id.into(),
        zone: match p.zone {
            0 | 1 => PitchZone::Defense,
            2 => PitchZone::Midfield,
            _ => PitchZone::AttackCentral,
        },
        side: if p.own {
            Possession::Own
        } else {
            Possession::Opp
        },
        danger_man: None,
        setup: format!("{location} · {cue}"),
        choices: actions.iter().map(|a| a.choice(p)).collect(),
    });
    p.actions = actions;
}
fn clash(ms: &mut ActiveMatchState) {
    let p = ms.live.as_ref().unwrap();
    let actions = p.clash(
        ms.headspace.frustration,
        ms.setup.player_attrs[AttrId::Composure as usize].to_int(),
    );
    let cue = if !p.near {
        if p.trust {
            "After a late challenge, your teammate squares up ten metres away. He looks to you again."
        } else {
            "After a late challenge, your teammate squares up ten metres away."
        }
    } else if !actions.contains(&Separate) {
        "Your teammate is about to shove back. You're furious and within reach."
    } else {
        "Your teammate is about to shove back. You're within reach."
    };
    offer(ms, "clash", cue, actions);
}
fn ball(ms: &mut ActiveMatchState, rng: &mut impl RngSource) {
    let p = ms.live.as_ref().unwrap();
    let mut actions = vec![Pass];
    let cue = if p.zone == 4 {
        actions.push(Shoot);
        if rng.next_range_u64(0, 1) == 1 {
            actions.push(Square);
            "A teammate arrives across goal."
        } else {
            "You face the keeper alone."
        }
    } else {
        actions.push(Carry);
        if p.read_inside {
            actions.push(Wide);
            "The marker guards your cut inside, leaving the flank open."
        } else {
            "The marker stands square. There's room inside."
        }
    };
    offer(ms, "ball", cue, actions);
}
fn chance(rng: &mut impl RngSource, p: i32) -> bool {
    (rng.next_range_u64(0, 99) as i32) < p
}

pub(super) fn resume(ms: &mut ActiveMatchState, rng: &mut impl RngSource) {
    let home = match ROLE_POSITION_FAMILY[ms.setup.player_role as usize] {
        PositionFamily::Defender => 1,
        PositionFamily::Midfielder => 2,
        PositionFamily::Forward => 3,
    };
    let edge =
        (i32::from(ms.setup.own_profile.midfield) - i32::from(ms.setup.opp_profile.midfield)) / 4
            - if ms.red_card { 10 } else { 0 };
    loop {
        let p = ms.live.as_mut().unwrap();
        if p.minute == 90 {
            ms.is_complete = true;
            ms.final_result = Some(build_result(ms));
            return;
        }
        p.minute += 1;
        if p.minute.is_multiple_of(6) {
            ms.headspace
                .tick(ms.setup.player_attrs[AttrId::Composure as usize]);
        }
        let distance = (home - p.zone).abs();
        let skill = if !p.own {
            TraitId::Reader
        } else if p.zone >= 3 {
            TraitId::Ghost
        } else {
            TraitId::Playmaker
        };
        let involvement = 20 - distance * 7
            + ms.setup.player_traits.current[skill as usize].as_u8() as i32 * 2
            + ms.headspace.contest_mod() / 6
            - (100 - ms.stamina.to_int()) / 16;
        if !ms.red_card && chance(rng, involvement.max(1)) {
            if !p.own {
                offer(
                    ms,
                    "defend",
                    "The carrier advances. A runner moves behind you.",
                    vec![Press, Cover],
                );
            } else if p.zone < 4 && chance(rng, 45) {
                offer(
                    ms,
                    "movement",
                    "Your teammate looks up. The marker steps forward.",
                    vec![Run, Support],
                );
            } else {
                ball(ms, rng)
            }
            return;
        }
        // Background play updates the score before subsequent decisions.
        let edge = edge - if p.teammate_off { 10 } else { 0 };
        let advantage = if p.own { edge } else { -edge };
        if chance(rng, 30 - advantage) {
            p.own = !p.own;
            if !p.teammate_off && !ms.red_card && distance <= 1 && chance(rng, 3) {
                p.near = distance == 0;
                p.paused = false;
                ms.headspace.frustration = (ms.headspace.frustration + 26).min(100);
                clash(ms);
                return;
            }
        } else if chance(rng, 60) {
            let next = p.zone + if p.own { 1 } else { -1 };
            if !(0..=4).contains(&next) {
                if chance(rng, 23 + advantage / 2) {
                    let event = if p.own {
                        ms.goals_for += 1;
                        ScoreEvent::GoalFor
                    } else {
                        ms.goals_against += 1;
                        ScoreEvent::GoalAgainst
                    };
                    ms.goal_credits.push(GoalCredit {
                        event,
                        scorer: GoalActor::Npc(None),
                        assist: None,
                    });
                    p.zone = 2;
                }
                p.own = !p.own;
            } else {
                p.zone = next
            }
        }
    }
}

pub(super) fn react(ms: &mut ActiveMatchState, a: Action, ok: bool, rng: &mut impl RngSource) {
    let p = ms.live.as_mut().unwrap();
    let prior = p.retaliations;
    match a {
        Approach | Wait => {
            if !p.paused && chance(rng, 55) {
                p.near = true;
                p.paused = a == Wait;
                clash(ms);
                return;
            }
            p.retaliations += 1;
            ms.moments
                .last_mut()
                .unwrap()
                .outcome_text
                .push_str(" Your teammate shoves back before anyone intervenes.");
        }
        Pull | Separate | Call => {
            p.trust = ok;
            if !ok {
                p.retaliations += 1;
            }
        }
        Push => p.trust = false,
        Shoot | Square => {
            p.own = false;
            if ok {
                p.zone = 2
            }
        }
        Cover => p.zone = (p.zone + if ok { 1 } else { -1 }).clamp(0, 4),
        Press => {
            p.own = ok;
            if !ok {
                p.zone = (p.zone - 1).max(0)
            }
        }
        Run | Support | Wide | Carry | Pass => {
            if matches!(a, Carry | Wide) {
                p.read_inside = a == Carry
            }
            p.own = ok;
            if ok {
                p.zone = (p.zone
                    + if matches!(a, Run | Wide | Carry) {
                        1
                    } else {
                        -1
                    })
                .clamp(0, 4);
                if matches!(a, Run | Support) || (matches!(a, Carry | Wide) && p.zone == 4) {
                    ball(ms, rng);
                    return;
                }
            }
        }
    }
    if p.retaliations > prior {
        let risk = FoulRisk {
            foul_chance: 85,
            serious: false,
        };
        let text = &mut ms.moments.last_mut().unwrap().outcome_text;
        match resolve_card(
            &risk,
            50,
            70,
            50,
            ms.setup.ref_personality,
            u8::from(p.teammate_booked),
            rng,
        ) {
            Some(DisciplineEvent::YellowCard) => {
                p.teammate_booked = true;
                text.push_str(" Your teammate is booked.");
            }
            Some(DisciplineEvent::RedCard) => {
                p.teammate_off = true;
                text.push_str(" Your teammate is sent off.");
            }
            None => {}
        }
    }
    resume(ms, rng);
}

#[cfg(test)]
mod tests {
    use super::*;
    use goat_rng::GoatRng;
    fn setup() -> MatchSetup {
        MatchSetup {
            player_role: RoleId::Trequartista,
            player_attrs: [Fixed::from_int(55); NUM_ATTRS],
            player_familiarity: [FamiliarityTier::Competent; NUM_ROLES],
            own_profile: TacticalProfile::derive(50, 0, 0),
            opp_profile: TacticalProfile::derive(50, 0, 0),
            opp_name: "Visitors",
            staff_mods: goat_core::staff::StaffMods::NEUTRAL,
            own_squad: SquadSheet::stub(50, 1, (4, 3, 3)),
            opp_squad: SquadSheet::stub(50, 2, (4, 3, 3)),
            sub_context: None,
            form: Fixed::from_int(50),
            player_aggression: 50,
            ref_personality: RefPersonality::Balanced,
            dirty_rep: 50,
            player_traits: PlayerTraits::default(),
        }
    }
    #[test]
    fn temperament_changes_only_feasible_reactions() {
        let mut p = Pitch::new(Temperament::from_seed(3));
        assert_eq!(p.clash(80, 50), [Call, Approach]);
        p.near = true;
        assert_eq!(p.clash(80, 50), [Push, Wait]);
        p.temperament.quick_temper = false;
        assert_eq!(p.clash(80, 50), [Separate, Pull, Wait]);
        p.temperament.quick_temper = true;
        p.paused = true;
        assert_eq!(p.clash(80, 50), [Separate, Pull, Wait]);
    }
    #[test]
    fn intervention_prevents_retaliation() {
        let lib = BeatLibrary::live(Temperament::from_seed(2));
        let mut seen = [false; 2];
        for seed in 0..40 {
            let mut rng = GoatRng::new(seed);
            let mut ms = start_match(&lib, setup(), &mut rng);
            ms.beats.clear();
            let p = ms.live.as_mut().unwrap();
            p.minute = 90;
            p.near = true;
            clash(&mut ms);
            let ms = advance_beat(ms, 1, &lib, &mut rng);
            let ok = ms.moments[0].success;
            seen[ok as usize] = true;
            let p = ms.live.unwrap();
            assert_eq!(p.retaliations, u32::from(!ok));
            assert_eq!(p.trust, ok);
            if ok {
                assert!(!p.teammate_off && !p.teammate_booked);
            }
            assert_eq!(ms.yellow_cards, 0);
        }
        assert_eq!(seen, [true, true]);
    }
    // Characterization of the current rules, not the target design in docs/MATCH.md.
    #[test]
    fn vision_passing_probe() {
        let lib = BeatLibrary::live(Temperament::default());
        let mut totals = [[0usize; 3]; 3];
        for seed in 0..1000 {
            let mut baseline = None;
            for (i, (vision, short)) in [(30, 30), (90, 30), (30, 90)].into_iter().enumerate() {
                let mut rng = GoatRng::new(seed);
                let mut ms = start_match(&lib, setup(), &mut rng);
                ms.setup.player_attrs[AttrId::Vision as usize] = Fixed::from_int(vision);
                ms.setup.player_attrs[AttrId::ShortPassing as usize] = Fixed::from_int(short);
                ms.beats.clear();
                let p = ms.live.as_mut().unwrap();
                p.zone = 4;
                p.own = true;
                ball(&mut ms, &mut rng);
                let actions = ms.live.as_ref().unwrap().actions.clone();
                let play = |action| {
                    actions.iter().position(|a| *a == action).map(|idx| {
                        advance_beat(ms.clone(), idx, &lib, &mut rng.clone()).moments[0].success
                    })
                };
                let square = play(Square);
                let pass = play(Pass).unwrap();
                let cue = ms.current_beat().unwrap().setup.clone();
                totals[i][0] += usize::from(square.is_some());
                totals[i][1] += usize::from(square == Some(true));
                totals[i][2] += usize::from(pass);
                if let Some((a, c, s, r)) = &baseline {
                    assert_eq!(&actions, a);
                    assert_eq!(&cue, c);
                    if i == 1 {
                        assert_eq!(&pass, r);
                    } else {
                        assert_eq!(&square, s);
                    }
                } else {
                    baseline = Some((actions, cue, square, pass));
                }
            }
        }
        println!("Square offered, Square successes, Pass successes: {totals:?}");
        assert!(totals[1][1] > totals[0][1]);
        assert!(totals[2][2] > totals[0][2]);
    }

    #[test]
    fn marker_opens_flank_after_observing_cut() {
        let lib = BeatLibrary::live(Temperament::default());
        let mut rng = GoatRng::new(7);
        let mut ms = start_match(&lib, setup(), &mut rng);
        ms.beats.clear();
        ms.live.as_mut().unwrap().zone = 2;
        ball(&mut ms, &mut rng);
        assert_eq!(ms.live.as_ref().unwrap().actions, [Pass, Carry]);
        ms = advance_beat(ms, 1, &lib, &mut rng);
        ms.live.as_mut().unwrap().zone = 2;
        ball(&mut ms, &mut rng);
        assert_eq!(ms.live.as_ref().unwrap().actions, [Pass, Carry, Wide]);
    }
    #[test]
    fn deterministic_variable_decisions() {
        let lib = BeatLibrary::live(Temperament::from_seed(3));
        let mut counts = std::collections::BTreeSet::new();
        let mut same_minute = false;
        for seed in 0..32 {
            let run = || {
                let mut rng = GoatRng::new(seed);
                let mut ms = start_match(&lib, setup(), &mut rng);
                while !ms.is_complete {
                    assert_eq!(ms.beats.len(), ms.beat_idx + 1);
                    let b = ms.current_beat().unwrap();
                    assert!(b.choices.len() >= 2);
                    let idx = ms.live.as_ref().unwrap().pick(&ms, b);
                    ms = advance_beat(ms, idx, &lib, &mut rng);
                }
                assert_eq!(ms.current_minute(), 90);
                let result = ms.final_result.as_ref().unwrap();
                assert_eq!(
                    result.goal_credits.len() as u32,
                    result.goals_for + result.goals_against
                );
                if !result.red_card {
                    assert_eq!(result.minutes_played, 90);
                }
                ms
            };
            let ms = run();
            assert_eq!(format!("{ms:?}"), format!("{:?}", run()));
            counts.insert(ms.moments.len());
            same_minute |= ms.moments.windows(2).any(|m| m[0].minute == m[1].minute);
            if seed == 0 {
                assert_eq!(
                    (
                        ms.goals_for,
                        ms.goals_against,
                        ms.player_output,
                        ms.moments.len()
                    ),
                    (1, 1, 38, 14)
                );
            }
        }
        assert!(counts.len() > 1 && same_minute);
    }
}
