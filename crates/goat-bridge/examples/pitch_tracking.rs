//! Compare simulated 1 Hz spacing and ball actions to the whole-match IDSSE checks.
use goat_bridge::pitch_fixture::{frozen_roster, set_strength};
use goat_match::pitch2d::{report::Incident, Match};
use serde_json::{json, Value};

fn summary(mut v: Vec<f64>) -> Value {
    if v.is_empty() {
        return Value::Null;
    }
    v.sort_by(f64::total_cmp);
    let n = v.len();
    json!({"n":n,"mean":v.iter().sum::<f64>()/n as f64,
           "p50":v[(n-1)/2],"p95":v[(n-1)*95/100]})
}
fn main() {
    let mut roster = frozen_roster();
    set_strength(&mut roster, [75, 75]);
    let mut width = Vec::new();
    let mut depth = Vec::new();
    let mut shifts = Vec::new();
    let mut distance = Vec::new();
    let mut pressure = Vec::new();
    let mut delay = Vec::new();
    for seed in [7001, 7002] {
        let mut m = Match::new(seed, false, None);
        m.enable_version_two();
        for (i, p) in roster.iter().enumerate() {
            m.set_player(i, p);
        }
        let mut last = [None; 2];
        let mut tick = 0;
        loop {
            let batch = m.advance(None).unwrap();
            for f in batch.frames {
                if tick % 5 == 0 {
                    let f = serde_json::to_value(f).unwrap();
                    let xy = f["xy"].as_array().unwrap();
                    let period = f["clock"][0].as_u64().unwrap();
                    for t in 0..2 {
                        let mask = f["dismissedMask"].as_u64().unwrap_or(0);
                        if mask & (0x7ff << (11 * t)) != 0 {
                            last[t] = None;
                            continue;
                        }
                        let mut xs = Vec::new();
                        let mut ys = Vec::new();
                        for i in t * 11..t * 11 + 11 {
                            xs.push(xy[2 * i].as_f64().unwrap());
                            ys.push(xy[2 * i + 1].as_f64().unwrap());
                        }
                        let x = xs.iter().sum::<f64>() / 11.;
                        let y = ys.iter().sum::<f64>() / 11.;
                        xs.sort_by(f64::total_cmp);
                        ys.sort_by(f64::total_cmp);
                        depth.push(xs[10] - xs[0]);
                        width.push(ys[10] - ys[0]);
                        if let Some((half, prev_x, prev_y)) = last[t] {
                            if half == period {
                                shifts.push(f64::hypot(x - prev_x, y - prev_y));
                            }
                        }
                        last[t] = Some((period, x, y));
                    }
                }
                tick += 1;
            }
            if batch.finished {
                break;
            }
        }
        let mut regain = None;
        for r in m.records() {
            match r.incident {
                Incident::TackleWon | Incident::Interception => regain = Some((r.team, r.tick)),
                Incident::PassPlayed => {
                    if let Some((team, t)) = regain {
                        let e = r.execution.as_ref().unwrap();
                        if team != r.team {
                            regain = None;
                        } else if (e.destination[0] - r.position[0]) * e.direction
                            > 0.1
                                * (e.destination[0] - r.position[0])
                                    .hypot(e.destination[1] - r.position[1])
                        {
                            if r.tick - t <= 150 {
                                delay.push((r.tick - t) as f64 * 0.2);
                            }
                            regain = None;
                        }
                    }
                }
                Incident::ShotTaken => {
                    let e = r.execution.as_ref().unwrap();
                    let goal = if e.direction > 0. { 105. } else { 0. };
                    distance.push((r.position[0] - goal).hypot(r.position[1] - 34.));
                    pressure.push(e.opponent_distance);
                }
                Incident::HalfTime
                | Incident::KickOff
                | Incident::CornerAwarded
                | Incident::FoulConfirmed => regain = None,
                _ => (),
            }
        }
    }
    println!("{}",serde_json::to_string_pretty(&json!({"width_m":summary(width),"depth_m":summary(depth),"centroid_shift_m_per_s":summary(shifts),
           "shot_distance_m":summary(distance),"shot_nearest_defender_m":summary(pressure),"regain_to_forward_pass_s":summary(delay)})).unwrap());
}
