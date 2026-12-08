//! Frozen position-matched rosters shared by the bridge stress fixtures and headless study.
use goat_core::player::PlayerView;
use goat_fixed::Fixed;

pub fn set_strength(roster: &mut [PlayerView], levels: [i32; 2]) {
    for slot in 0..11 {
        let profile = roster[slot].current;
        for (team, level) in levels.into_iter().enumerate() {
            roster[slot + team * 11].current =
                profile.map(|v| Fixed::from_int(level + (v.to_int() - 50) / 5));
        }
    }
}

pub fn frozen_roster() -> Vec<PlayerView> {
    super::api::pitch_lineup(42, 9, None)
}
