//! Weekly career settlement shared by native and WebAssembly clients.
use goat_core::state::{reduce, Intent, WorldState};
use goat_rng::GoatRng;

pub struct SeasonSummary {
    pub season: u32,
    pub won_title: bool,
    pub player_of_year: bool,
}

/// A repeated or premature request leaves state untouched, including wages,
/// peer careers and reputation. The caller supplies the completed table position.
/// The weekly national window is resolved with the club round before settlement.
pub fn settle_weekly_season(
    state: WorldState,
    rounds: u32,
    finish_pos: u32,
) -> (WorldState, Option<SeasonSummary>) {
    settle_weekly_season_with_economy(state, rounds, finish_pos, None)
}

/// The optional bonus selects full economy settlement instead of wage-only.
/// Both routes check retirement only after pay, contract expiry and Legacy.
/// The returned state retains the final season for the awards screen.
pub fn settle_weekly_season_with_economy(
    state: WorldState,
    rounds: u32,
    finish_pos: u32,
    bonus: Option<i64>,
) -> (WorldState, Option<SeasonSummary>) {
    if !state.can_settle_weekly_season(rounds) || finish_pos == 0 {
        return (state, None);
    }
    let season_goals = state.pc_season_goals;
    let season_assists = state.pc_season_assists;
    let season_decisive = state.pc_season_decisive_moments;
    let season_clutch = state.pc_season_clutch_index;
    let season_matches = state.pc_season_matches;
    let season_output = state.pc_season_output;
    let season_standout_matches = state.pc_season_standout_matches;
    let season_transfer_requests = state.pc_season_transfer_requests;

    let season_caps = state.pc_season_caps;
    let season_international_goals = state.pc_season_international_goals;
    let season_world_cups_won = state.pc_season_world_cups_won;
    let season_continental_championships_won = state.pc_season_continental_championships_won;
    let won_title = finish_pos == 1;

    let season_avg = if season_matches > 0 {
        season_output / season_matches as i32
    } else {
        0
    };
    let new_sporting = crate::update_sporting_rep(state.pc_sporting_rep, season_avg, finish_pos);
    let new_club_fan = crate::update_club_fan_rep(
        state.pc_club_fan_rep,
        state.pc_longest_club_tenure,
        season_avg,
        state.pc_clubs_served,
    );

    let Some(pc_id) = state.pc_player_id else {
        return (state, None);
    };
    let view = state.players.snapshot(pc_id);
    let player_of_year = crate::compute_player_of_year(
        &view.name,
        season_avg,
        season_goals,
        state.season_number,
        state.world_seed,
    )
    .pc_won;

    let season = state.season_number;
    let income = match bonus {
        Some(season_bonus) => Intent::SettleSeasonEconomy { season_bonus },
        None => Intent::CollectWage,
    };
    let mut state = reduce(state, income, &mut GoatRng::new(season as u64));
    state = reduce(
        state,
        Intent::BatchTickPeers { season },
        &mut GoatRng::new(0),
    );

    state = reduce(
        state,
        Intent::ApplySeasonEndLegacy {
            season_goals,
            season_assists,
            season_matches,
            season_output_sum: season_output,
            won_title,
            player_of_year,
            finish_position: finish_pos,
            decisive_moments: season_decisive,
            season_clutch_index: season_clutch,
            new_sporting_rep: new_sporting,
            new_club_fan_rep: new_club_fan,
            season_standout_matches,
            season_transfer_requests,
            season_caps,
            season_international_goals,
            season_world_cups_won,
            season_continental_championships_won,
        },
        &mut GoatRng::new(0),
    );

    // Compare the player and peers through the same completed season.
    if season >= 5 && state.pc_rival_idx.is_none() {
        let pc_avg = if state.pc_career_matches > 0 {
            (state.pc_career_output_sum / state.pc_career_matches as i64) as u8
        } else {
            0
        };
        let rival = state
            .pc_peers
            .iter()
            .enumerate()
            .find(|(_, p)| {
                p.career_matches >= 80 && (p.avg_output as i32 - pc_avg as i32).abs() <= 8
            })
            .map(|(i, _)| i);
        if let Some(rival_idx) = rival {
            state = reduce(
                state,
                Intent::DeclareRival {
                    peer_idx: rival_idx,
                    season,
                },
                &mut GoatRng::new(0),
            );
        }
    }

    state.finish_weekly_retirement(rounds);
    (
        state,
        Some(SeasonSummary {
            season,
            won_title,
            player_of_year,
        }),
    )
}
