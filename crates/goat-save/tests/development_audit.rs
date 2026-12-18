use goat_core::{
    attrs::AttrId,
    generation::CreationChoices,
    positions::PrimaryPosition,
    roles::{RoleId, NUM_ROLES},
    state::{reduce, Intent, WorldState},
    week::{advance_rest_week, Intensity, Routine},
};
use goat_fixed::Fixed;
use goat_rng::GoatRng;
use goat_save::save::{from_bytes, from_world_state, to_bytes, to_world_state};
use goat_world::world::WorldGenesis;

fn career(seed: u64, primary_position: PrimaryPosition) -> WorldState {
    let choices = CreationChoices {
        name: "Audit".into(),
        primary_position,
        primary_role: Some(RoleId::Winger),
        nationality: "English".into(),
        club: "Audit".into(),
    };
    let mut s = reduce(
        WorldState::new(),
        Intent::CreatePlayer { seed, choices },
        &mut GoatRng::new(seed),
    );
    s.world_seed = seed;
    s
}

fn bytes(s: &WorldState) -> Vec<u8> {
    to_bytes(&from_world_state(s, &s.players.snapshot(0)))
}

#[test]
fn retired_player_ignores_late_development() {
    let world = WorldGenesis::generate(42);
    let mut rng = GoatRng::new(42);
    let s = reduce(career(42, PrimaryPosition::ST), Intent::Retire, &mut rng);
    let s = to_world_state(&from_bytes(&bytes(&s)).unwrap(), &world);
    assert!(s.pc_retired);
    let before = s.players.snapshot(0);
    let frozen = bytes(&s);
    let s = reduce(
        s,
        Intent::ApplyAttrDelta {
            player_id: 0,
            attr: AttrId::Finishing,
            delta: Fixed::ONE,
        },
        &mut rng,
    );
    let s = reduce(
        s,
        Intent::ApplyMatchResult {
            familiarity_xp: [Fixed::ONE; NUM_ROLES],
            energy_cost: Fixed::ONE,
            injury_weeks: Some(3),
        },
        &mut rng,
    );
    let s = reduce(s, Intent::AdvanceWeeks { n: 4 }, &mut rng);
    let after = s.players.snapshot(0);
    assert_eq!(
        (
            after.current[2],
            after.energy,
            after.injury_weeks,
            after.familiarity_xp[0]
        ),
        (
            before.current[2],
            before.energy,
            before.injury_weeks,
            before.familiarity_xp[0]
        )
    );
    assert!(bytes(&s) == frozen);
}

#[test]
fn recovery_and_training_survive_reload() {
    let mut rolls = std::collections::BTreeSet::new();
    let mut growth = 0;
    let mut injuries = 0;
    for seed in [1, 17, 42, 999] {
        let world = WorldGenesis::generate(seed);
        for pos in PrimaryPosition::ALL {
            for age in [16, 28, 35] {
                for intensity in [Intensity::Low, Intensity::Medium, Intensity::High] {
                    let mut s = career(seed, pos);
                    s = reduce(
                        s,
                        Intent::InitWorld {
                            world_seed: seed,
                            pc_club_idx: 0,
                            pc_div_idx: world.club_league(0) as u8,
                            facilities_mult: world.clubs[0].facilities_mult(),
                            staff_mods: goat_world::staff::club_staff_mods(world.clubs[0].strength),
                            initial_table: Box::new([0; 100]),
                        },
                        &mut GoatRng::new(0),
                    );
                    s.pc_routine = Routine {
                        focus_attrs: vec![AttrId::Acceleration, AttrId::Finishing],
                        intensity,
                    };
                    s.players.set_age_weeks(0, age * 52);
                    s.players.set_energy(0, Fixed::from_int(40));
                    s.players.set_injury_weeks(0, 2);
                    let initial = s.players.snapshot(0);
                    rolls.insert(initial.durability_x10);
                    let mut s = reduce(s, Intent::AdvanceWeek, &mut GoatRng::new(seed));
                    let mut loaded = to_world_state(&from_bytes(&bytes(&s)).unwrap(), &world);
                    for branch in [&mut s, &mut loaded] {
                        let mid = branch.players.snapshot(0);
                        assert_eq!(mid.primary_position, pos);
                        assert_eq!(mid.durability_x10, initial.durability_x10);
                        assert_eq!(mid.potential, initial.potential);
                        assert_eq!(mid.injury_weeks, 1);
                        assert_eq!(mid.energy, Fixed::from_int(58));
                        advance_rest_week(&mut branch.players, 0, branch.pc_lifestyle);
                        let fit = branch.players.snapshot(0);
                        assert_eq!(fit.injury_weeks, 0);
                        assert_eq!(fit.energy, Fixed::from_int(76));
                        assert_eq!(fit.age_weeks, age * 52 + 2);
                        assert_eq!(fit.current, initial.current);
                        assert_eq!(fit.familiarity, initial.familiarity);
                        assert_eq!(fit.familiarity_xp, initial.familiarity_xp);
                        branch.pc_week_training_done = false;
                    }
                    let train = |s| {
                        reduce(
                            s,
                            Intent::AdvanceWeek,
                            &mut GoatRng::new(seed + age as u64 + pos as u64),
                        )
                    };
                    let live = train(s).players.snapshot(0);
                    let replay = train(loaded).players.snapshot(0);
                    assert_eq!(live.age_weeks, age * 52 + 3);
                    assert_eq!(live.current, replay.current);
                    assert_eq!(live.familiarity_xp, replay.familiarity_xp);
                    assert_eq!(live.familiarity, replay.familiarity);
                    assert_eq!(live.energy, replay.energy);
                    assert_eq!(live.injury_weeks, replay.injury_weeks);
                    assert!(live
                        .current
                        .iter()
                        .zip(initial.potential)
                        .all(|(&v, cap)| v >= Fixed::MIN_ATTR && v <= cap));
                    growth += usize::from(live.current[0] > initial.current[0]);
                    if live.injury_weeks > 0 {
                        injuries += 1;
                        assert_eq!(live.current, initial.current);
                        assert_eq!(live.familiarity_xp, initial.familiarity_xp);
                    }
                }
            }
        }
    }
    eprintln!("rolls={} growth={growth} injuries={injuries}", rolls.len());
    assert!(rolls.len() > 1 && growth > 0 && injuries > 0);
}
