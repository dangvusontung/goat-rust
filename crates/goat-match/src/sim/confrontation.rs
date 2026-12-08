use super::*;

const ID: &str = "teammate_confrontation";
const CALL: usize = 0;
const SEPARATE: usize = 1;
const SHOVE: usize = 2;
const WAIT: usize = 3;

#[derive(Debug, Clone, Default)]
pub(super) struct Confrontation {
    pub(super) teammate: Option<usize>,
    trusted: Option<String>,
    cautioned: std::collections::BTreeSet<String>,
}

fn choice(
    text: &str,
    primary: AttrId,
    difficulty: u8,
    success: &str,
    failure: &str,
) -> GeneratedChoice {
    let outcome = |text: &str| GeneratedOutcome {
        text: text.into(),
        output_delta: 0,
        headspace: Default::default(),
        score_event: None,
        stamina_cost: 0,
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
        success: outcome(success),
        failure: outcome(failure),
        success_credit: None,
        failure_credit: None,
    }
}

pub(super) fn offer(ms: &mut ActiveMatchState) -> bool {
    let Some((slot, teammate)) = ms
        .setup
        .own_squad
        .players
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.is_pc)
        .max_by_key(|(_, p)| p.attrs[AttrId::Aggression as usize])
    else {
        return false;
    };
    ms.confrontation.teammate = Some(slot);
    ms.current = Some(GeneratedBeat {
        situation_id: ID.into(),
        setup: format!(
            "After the challenge, {} squares up to the opponent. How do you react?",
            teammate.name
        ),
        zone: ms.zone,
        side: ms.possession,
        danger_man: None,
        choices: vec![
            choice(
                "Call your teammate back",
                AttrId::Composure,
                if ms.confrontation.trusted.as_ref() == Some(&teammate.name) {
                    29
                } else {
                    58
                },
                "Your teammate listens and backs away.",
                "Your teammate ignores the call.",
            ),
            choice(
                "Step between them",
                AttrId::Composure,
                42,
                "You separate the players.",
                "Your teammate pushes past you.",
            ),
            choice(
                "Shove the opponent",
                AttrId::Aggression,
                0,
                "You shove the opponent in front of the referee.",
                "",
            ),
            choice(
                "Hold back",
                AttrId::Composure,
                0,
                "You stay out of the confrontation.",
                "",
            ),
        ],
    });
    true
}

pub(super) fn auto_choice(ms: &ActiveMatchState) -> Option<usize> {
    let teammate = &ms.setup.own_squad.players[ms.confrontation.teammate?];
    let composure = ms.setup.player_attrs[AttrId::Composure as usize].to_int();
    Some(
        if ms.confrontation.trusted.as_ref() == Some(&teammate.name) {
            CALL
        } else if ms.setup.player_aggression > 75
            && ms.headspace.frustration > composure
            && ms.yellow_cards == 0
        {
            SHOVE
        } else if composure >= 50 {
            SEPARATE
        } else {
            WAIT
        },
    )
}

pub(super) fn resolve(
    ms: &mut ActiveMatchState,
    beat: GeneratedBeat,
    idx: usize,
    rng: &mut impl RngSource,
) {
    let slot = ms
        .confrontation
        .teammate
        .take()
        .expect("pending confrontation");
    let c = &beat.choices[idx];
    let ok = idx == WAIT
        || idx == SHOVE
        || resolve_contest(
            ms.setup.player_attrs[c.primary as usize],
            c.difficulty,
            &ms.headspace,
            ms.stamina,
            0,
            rng,
        );
    let mut text = if ok {
        c.success.text.clone()
    } else {
        c.failure.text.clone()
    };
    if idx == SHOVE {
        ms.confrontation.trusted = None;
        if let Some(card) = resolve_card(
            &FoulRisk {
                foul_chance: 85,
                serious: true,
            },
            ms.setup.player_aggression,
            ms.headspace.frustration,
            ms.setup.dirty_rep,
            ms.setup.ref_personality,
            ms.yellow_cards,
            rng,
        ) {
            apply_card(ms, card);
            text.push_str(if ms.red_card {
                " You are sent off."
            } else {
                " You are booked."
            });
        }
    } else if idx == WAIT || !ok {
        ms.confrontation.trusted = None;
        text.push_str(" Your teammate retaliates.");
        let teammate = &ms.setup.own_squad.players[slot];
        let cautions = ms
            .realistic
            .as_ref()
            .and_then(|live| teammate.id.map(|id| live.teams[0].cautions(id)))
            .unwrap_or_else(|| u8::from(ms.confrontation.cautioned.contains(&teammate.name)));
        let card = resolve_card(
            &FoulRisk {
                foul_chance: 85,
                serious: false,
            },
            teammate.attrs[AttrId::Aggression as usize]
                .to_int()
                .clamp(0, 100) as u8,
            70,
            50,
            ms.setup.ref_personality,
            cautions,
            rng,
        );
        if let (Some(card), Some(id), Some(live)) = (card, teammate.id, ms.realistic.as_mut()) {
            if card == DisciplineEvent::YellowCard {
                live.teams[0].caution(id);
            }
            live.cards.push(goat_core::discipline::NpcCardEvent {
                season: live.fixture.season,
                competition_id: live.fixture.competition,
                pop_idx: id,
                fixture_id: live.fixture.workload_id,
                epoch_day: live.fixture.day,
                minute: ms.minute as u8,
                kind: if card == DisciplineEvent::YellowCard {
                    0
                } else {
                    1
                },
            });
        }
        if card == Some(DisciplineEvent::YellowCard) {
            ms.confrontation.cautioned.insert(teammate.name.clone());
            text.push_str(" Your teammate is booked.");
        } else if card == Some(DisciplineEvent::RedCard) {
            let player = ms.setup.own_squad.players.remove(slot);
            if let Some(id) = player.id {
                if let Some((start, total)) = ms.npc_stints.get_mut(&id) {
                    if let Some(on) = start.take() {
                        *total += ms.minute.saturating_sub(on);
                    }
                }
                if let Some(live) = &mut ms.realistic {
                    live.teams[0].dismiss(id, ms.minute as u8);
                }
            }
            ms.shared_context.own_players = ms.shared_context.own_players.saturating_sub(1);
            text.push_str(" Your teammate is sent off.");
        }
    } else {
        ms.confrontation.trusted = Some(ms.setup.own_squad.players[slot].name.clone());
    }
    ms.moments.push(MomentSummary {
        beat_id: ID.into(),
        minute: ms.minute,
        choice_idx: idx,
        success: ok,
        setup_text: beat.setup,
        outcome_text: text,
        goal_event: None,
        is_action: true,
        goals_for_before: ms.goals_for,
        goals_against_before: ms.goals_against,
        success_event: None,
        failure_event: None,
    });
}
