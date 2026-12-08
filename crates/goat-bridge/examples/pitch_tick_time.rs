//! Measure a complete autonomous 75/60 match on the host or an Android shell.
use goat_bridge::pitch_fixture::{frozen_roster, set_strength};
use goat_match::pitch2d::Match;
use std::time::Instant;

fn main() {
    let mut samples = Vec::new();
    let mut roster = frozen_roster();
    set_strength(&mut roster, [75, 60]);
    for seed in 7070..7075 {
        let mut game = Match::new(seed, false, None);
        game.enable_version_two();
        for (slot, p) in roster.iter().enumerate() {
            game.set_player(slot, p);
        }
        while !game.is_report_ready() && !game.abandoned() {
            let start = Instant::now();
            game.headless_ticks(1).unwrap();
            samples.push(start.elapsed().as_nanos());
        }
    }
    samples.sort_unstable();
    let n = samples.len();
    println!("target_arch,ticks,p50_us,p95_us,max_us");
    println!(
        "{},{n},{:.3},{:.3},{:.3}",
        std::env::consts::ARCH,
        samples[n.div_ceil(2) - 1] as f64 / 1000.,
        samples[(95 * n).div_ceil(100) - 1] as f64 / 1000.,
        samples[n - 1] as f64 / 1000.
    );
}
