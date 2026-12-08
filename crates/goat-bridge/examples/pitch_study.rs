//! Each output row is one complete match. Adjacent rows share an evaluation seed.
use goat_bridge::pitch_fixture::{frozen_roster, set_strength};
use goat_match::pitch2d::{report::Incident, Match};
use std::{
    env,
    io::{self, Write},
    sync::atomic::{AtomicUsize, Ordering},
};

#[derive(Default)]
struct Metrics {
    regains: u32,
    escapes: u32,
    behind: u32,
    counter_goals: u32,
    distance: f64,
    pressure: f64,
}
fn metrics(game: &Match) -> [Metrics; 2] {
    use std::collections::HashMap;
    let mut teams = [Metrics::default(), Metrics::default()];
    let mut starts = HashMap::new();
    let mut regain = [None, None];
    let mut escaped = [false, false];
    let mut behind = [None, None];
    for r in game.records() {
        let team = r.team;
        match r.incident {
            Incident::TackleWon | Incident::Interception => {
                regain = [None, None];
                behind = [None, None];
                escaped[team] = false;
                regain[team] = Some(r.tick);
                teams[team].regains += 1;
            }
            Incident::PassPlayed => {
                starts.insert(r.action, r);
            }
            Incident::PassCompleted => {
                if let Some(start) = starts.remove(&r.action) {
                    let e = start.execution.as_ref().unwrap();
                    let forward = (r.position[0] - start.position[0]) * e.direction;
                    if !escaped[team]
                        && regain[team].is_some_and(|t| r.tick - t <= 25)
                        && forward >= 10.
                    {
                        teams[team].escapes += 1;
                        // Count one escape per regained possession.
                        escaped[team] = true;
                    }
                    let x = if e.direction > 0. {
                        r.position[0]
                    } else {
                        105. - r.position[0]
                    };
                    if x > e.defensive_line {
                        behind[team] = Some(r.tick);
                    }
                }
            }
            Incident::ShotTaken => {
                let e = r.execution.as_ref().unwrap();
                let goal_x = if e.direction > 0. { 105. } else { 0. };
                teams[team].distance += (r.position[0] - goal_x).hypot(r.position[1] - 34.);
                teams[team].pressure += e.opponent_distance;
                if behind[team].is_some_and(|t| r.tick - t <= 50) {
                    teams[team].behind += 1;
                }
            }
            Incident::GoalAwarded => {
                if regain[team].is_some_and(|t| r.tick - t <= 50) {
                    teams[team].counter_goals += 1;
                }
                regain = [None, None];
                behind = [None, None];
            }
            Incident::FoulConfirmed
            | Incident::CornerAwarded
            | Incident::KickOff
            | Incident::OffsideOffence => {
                regain = [None, None];
                behind = [None, None];
            }
            _ => (),
        }
    }
    teams
}

fn main() {
    let count: usize = env::args()
        .nth(1)
        .expect("number of independent seeds")
        .parse()
        .unwrap();
    let seed_start: u32 = env::args().nth(2).expect("first seed").parse().unwrap();
    let workers: usize = env::args().nth(3).unwrap_or("1".into()).parse().unwrap();
    let fixtures = [
        ("default75_60", [75, 60], 0., 0., false),
        ("equal75", [75, 75], 0., 0., false),
        ("strongStrong", [85, 85], 0., 0., false),
        ("strongWeak", [85, 35], 0., 0., false),
        ("high_press", [75, 60], 8., 8., false),
        ("high_counter", [75, 60], 8., -4., true),
        ("deep_press", [75, 60], -8., 8., false),
        ("deep_counter", [75, 60], -8., -4., true),
    ];
    let base = frozen_roster();
    let next = AtomicUsize::new(0);
    println!("fixture,seed,swapped,goals_a,goals_b,shots_a,shots_b,on_target_a,on_target_b,corners_a,corners_b,passes_a,passes_b,completed_a,completed_b,history_payload_bytes,escapes_a,escapes_b,behind_a,behind_b,regains_a,regains_b,counter_goals_a,counter_goals_b,shot_distance_sum_a,shot_distance_sum_b,pressure_sum_a,pressure_sum_b,yellow_a,yellow_b,red_a,red_b,abandoned");
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| loop {
                let task = next.fetch_add(1, Ordering::Relaxed);
                if task >= count * fixtures.len() {
                    break;
                }
                let (name, levels, line_a, line_b, counter) = fixtures[task % fixtures.len()];
                let seed = seed_start + u32::try_from(task / fixtures.len()).unwrap();
                let mut rows = String::new();
                for a in [0, 1] {
                    let b = 1 - a;
                    let mut game = Match::new(seed, false, None);
                    game.enable_version_two();
                    let mut roster = base.clone();
                    set_strength(&mut roster,levels);
                    for (i,p) in roster.iter().enumerate() {game.set_player(i,p);}
                    if a==1 {game.swap_starting_sides().unwrap();}
                    game.set_tactics(a, line_a, false);
                    game.set_tactics(b, line_b, counter);
                    game.headless_ticks(usize::MAX).unwrap();
                    let mut rebuilt = [Default::default(), Default::default()];
                    for r in game.records() {
                        let t: &mut goat_match::pitch2d::report::Totals = &mut rebuilt[r.team];
                        t.count(r.incident);
                    }
                    assert_eq!(&rebuilt, game.totals());
                    assert!(game.abandoned() || matches!(game.records().last().unwrap().incident, Incident::FullTime));
                    assert_eq!(game.scoreboard(),[rebuilt[0].goals as usize,rebuilt[1].goals as usize]);
                    let x = &rebuilt[a];
                    let y = &rebuilt[b];
                    for t in &rebuilt {
                        assert!(t.on_target <= t.shots && t.completions <= t.attempts);
                    }
                    let bytes = serde_json::to_vec(game.records()).unwrap().len();
                    let abandoned=u8::from(game.abandoned());
                    let metrics=metrics(&game);
                    let ma=&metrics[a]; let mb=&metrics[b];
                    let extra=format!("{},{},{},{},{},{},{},{},{:.3},{:.3},{:.3},{:.3},{},{},{},{}",ma.escapes,mb.escapes,ma.behind,mb.behind,ma.regains,mb.regains,ma.counter_goals,mb.counter_goals,ma.distance,mb.distance,ma.pressure,mb.pressure,x.yellow,y.yellow,x.red,y.red);
                    rows += &format!(
                        "{name},{seed},{a},{},{},{},{},{},{},{},{},{},{},{},{},{bytes},{extra},{abandoned}\n",
                        x.goals,
                        y.goals,
                        x.shots,
                        y.shots,
                        x.on_target,
                        y.on_target,
                        x.corners,
                        y.corners,
                        x.attempts,
                        y.attempts,
                        x.completions,
                        y.completions
                    );
                }
                io::stdout().lock().write_all(rows.as_bytes()).unwrap();
            });
        }
    });
}
