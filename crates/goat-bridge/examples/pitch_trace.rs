//! Reproduce a default 75/60 study match and emit its ordered incidents as JSON.
use goat_bridge::pitch_fixture::{frozen_roster, set_strength};
use goat_match::pitch2d::Match;

fn main() {
    let mut args = std::env::args().skip(1);
    let seed = args.next().expect("seed").parse().expect("numeric seed");
    let swapped = args.next().expect("side 0 or 1");
    assert!(matches!(swapped.as_str(), "0" | "1"));
    let mut game = Match::new(seed, false, None);
    game.enable_version_two();
    let mut roster = frozen_roster();
    set_strength(&mut roster, [75, 60]);
    for (slot, player) in roster.iter().enumerate() {
        game.set_player(slot, player);
    }
    if swapped == "1" {
        game.swap_starting_sides().unwrap();
    }
    game.set_tactics(0, 0., false);
    game.set_tactics(1, 0., false);
    game.headless_ticks(usize::MAX).unwrap();
    serde_json::to_writer(std::io::stdout().lock(), game.records()).unwrap();
}
