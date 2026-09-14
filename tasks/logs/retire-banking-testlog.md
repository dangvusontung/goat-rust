# Retire-banking test log — TASK-CORE-retire-banking

Date: 2026-09-14 21:42:02 +0700
Branch: feature/web-auto-advance @ db691bf

## Change under test

- `crates/goat-core/src/state.rs`: `Intent::Retire` now banks the running season's
  `pc_season_*` accumulators into `pc_career_*` (ApplySeasonEndLegacy fold arithmetic,
  minus awards/title logic) and zeroes the banked season counters (idempotent — a repeated
  Retire cannot double-bank), before setting `pc_retired = true`. New unit test
  `state::tests::retire_banks_running_season_into_career_totals`.
- `crates/goat-bridge/tests/spec_bridge_parity.rs`: updated the DTO-semantics comment in
  `assert_snapshot_invariants` (career_* now banks at season end OR retirement); new test
  `retire_banks_running_season_via_bridge` pins that retire() folds the running season into
  career_goals/career_matches and zeroes the season counters.

NB: the task doc's 'Tests' section referenced in the request does not exist in
`tasks/TASK-CORE-retire-banking.md` (the doc has no Tests section); the test plan was
taken from the request message itself.

## Result summary

- `cargo fmt --check`: PASS (exit 0)
- `cargo clippy --workspace --all-targets -- -D warnings`: PASS (exit 0)
- `cargo test --workspace`: FAIL (exit 101) — **only** `goat-tui --test smoke_stdin`,
  10 failures, all pre-existing on the clean tree (stash-verified, see §3). All new and
  touched tests pass: `retire_banks_running_season_into_career_totals`,
  `retire_banks_running_season_via_bridge`, `retire_sets_flag_via_bridge`,
  `retire_sets_retired_flag`, `full_career_to_retirement_holds_invariants`.

The smoke_stdin failures are unrelated to this change: the scripted stdin no longer matches
the TUI creation flow (the seed prompt now comes before nation/club selection, and club
names are world-generated), so every script stalls at club choice with 'Invalid choice.'
and EOF. They fail identically with this change stashed.

Not committed: the workspace suite is not green (per 'commit only when everything is green').

---

## 1. Full output — fmt + clippy + workspace tests (tree WITH the change)

```
=== COMMAND: cargo fmt --check ===
=== EXIT: 0 ===

=== COMMAND: cargo clippy --workspace --all-targets -- -D warnings ===
    Checking goat-core v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-core)
    Checking goat-world v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-world)
    Checking goat-match v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-match)
    Checking goat-meta v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-meta)
    Checking goat-training v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-training)
    Checking goat-save v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-save)
    Checking goat-bridge v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-bridge)
    Checking goat-tui v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-tui)
    Checking goat-web v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-web)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.74s
=== EXIT: 0 ===

=== COMMAND: cargo test --workspace ===
   Compiling goat-core v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-core)
   Compiling goat-world v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-world)
   Compiling goat-match v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-match)
   Compiling goat-meta v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-meta)
   Compiling goat-training v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-training)
   Compiling goat-save v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-save)
   Compiling goat-bridge v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-bridge)
   Compiling goat-web v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-web)
   Compiling goat-tui v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-tui)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 2.72s
     Running unittests src/lib.rs (target/debug/deps/goat_bridge-428aad550e5adf58)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_bridge_parity.rs (target/debug/deps/spec_bridge_parity-2d2642b7aab036a6)

running 16 tests
test advance_weeks_caps_to_one_week_while_match_is_pending ... ok
test bridge_path_matches_direct_reduce ... ok
test bridge_phase10_actions_match_direct_reduce ... ok
test calendar_shifts_with_played_rounds ... ok
test different_seeds_diverge ... ok
test double_fixture_week_ticks_once ... ok
test each_position_seeds_matching_family ... ok
test full_season_and_season_end_flow ... ok
test interactive_match_completes_and_advances_round ... ok
test new_game_snapshot_is_sane ... ok
test new_game_with_role_choice_matches_direct ... ok
test retire_banks_running_season_via_bridge ... ok
test retire_sets_flag_via_bridge ... ok
test same_seed_same_script_is_deterministic ... ok
test save_load_roundtrip_preserves_snapshot ... ok
test world_read_models_return_summaries_without_mutating_state ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s

     Running unittests src/lib.rs (target/debug/deps/goat_calendar-d3fa8f0c88867045)

running 7 tests
test clock::tests::calendar_window_contains_boundary_values ... ok
test clock::tests::epoch_relative_day_roundtrips ... ok
test clock::tests::sample_season_windows_do_not_overlap ... ok
test clock::tests::season_days_is_365_for_full_year ... ok
test rng_stream::tests::different_domains_produce_different_seeds ... ok
test rng_stream::tests::forked_stream_is_independent ... ok
test rng_stream::tests::same_seed_same_fork_sequence ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/conflict_resolution.rs (target/debug/deps/conflict_resolution-876c825df382391f)

running 7 tests
test bumped_fixture_avoids_active_windows ... ok
test bumped_fixture_reschedules_forward_not_backward ... ok
test bumped_fixture_respects_min_rest_gap ... ok
test no_clash_is_a_no_op ... ok
test higher_priority_competition_wins_same_day_clash ... ok
test two_legged_tie_reschedules_together ... ok
test playable_gate_league_and_cup_clash_resolves_to_exactly_one_match_per_day ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_calendar.rs (target/debug/deps/golden_calendar-73c248978d31ca1e)

running 10 tests
test different_seeds_differ_when_using_rng ... ok
test golden_advance_bounded_breaks_on_hard_stop ... ok
test golden_advance_bounded_no_break_runs_full ... ok
test determinism_same_seed_same_advance_until_flashpoint ... ok
test golden_chained_advance_bounded ... ok
test hard_stop_flushes_pending_softs ... ok
test golden_seed_stop_days ... ok
test soft_flashpoint_flushes_at_threshold ... ok
test sim_season_headless_advances_past_season_end ... ok
test determinism_sim_season_headless ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_round4_slice5_congestion_sanity.rs (target/debug/deps/spec_round4_slice5_congestion_sanity-daaffe25396d253d)

running 3 tests
test congestion_score_counts_every_orbit_competitions_fixtures_in_the_window ... ok
test congestion_score_is_higher_under_slice5_density_than_league_only ... ok
test soft_flush_threshold_can_fire_from_one_busy_multi_competition_week_alone ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_core-bfb13655355a5b6f)

running 56 tests
test calendar_loop::tests::epoch_day_advances_seven_per_week ... ok
test calendar_loop::tests::off_season_window_does_not_overlap_transfer_summer ... ok
test derive::tests::elite_key_attr_yields_high_ovr ... ok
test derive::tests::family_avg_uniform ... ok
test derive::tests::familiarity_tier_ordering ... ok
test derive::tests::flat_player_rating_equals_value ... ok
test derive::tests::off_role_spike_does_not_inflate ... ok
test derive::tests::position_familiarity_tier_ordering ... ok
test derive::tests::ovr_diversity_across_seeds ... ok
test calendar_loop::tests::windows_fire_once_on_entry_over_a_season ... ok
test derive::tests::role_rating_monotonic_in_key_attr ... ok
test derive::tests::vacuum_specialist_is_mid_not_elite ... ok
test generation::tests::all_attrs_in_valid_range ... ok
test generation::tests::chosen_position_favored_in_familiarity ... ok
test generation::tests::chosen_role_is_natural_and_shapes_familiarity ... ok
test generation::tests::current_never_exceeds_potential ... ok
test generation::tests::different_seeds_produce_different_players ... ok
test generation::tests::durability_is_deterministic_per_seed ... ok
test generation::tests::forward_key_attrs_outrank_zero_weight_attrs ... ok
test calendar_loop::tests::off_season_window_only_fires_in_a_tournament_season ... ok
test generation::tests::none_role_path_is_unchanged_by_the_role_feature ... ok
test generation::tests::primary_position_set_correctly ... ok
test generation::tests::same_seed_same_player ... ok
test generation::tests::durability_varies_across_seeds ... ok
test generation::tests::tactical_bias_shifts_technical_club_toward_technical_attrs ... ok
test generation::tests::winger_position_reachable_directly_and_shapes_generation ... ok
test generation::tests::unbiased_path_is_byte_identical ... ok
test state::tests::advance_week_grows_focused_attr ... ok
test state::tests::advance_week_raw_growth_nonzero_but_display_truncates_to_zero ... ok
test state::tests::assists_accrue_fold_and_reset_like_goals ... ok
test state::tests::attr_delta_clamped_at_min ... ok
test state::tests::apply_pundit_reputation_impact_clamps_to_0_100 ... ok
test state::tests::attr_delta_applies_correctly ... ok
test state::tests::attr_delta_clamped_by_ceiling ... ok
test state::tests::apply_pundit_reputation_impact_is_additive_not_overwriting ... ok
test state::tests::clutch_index_shares_weighting_and_folds_like_decisive ... ok
test state::tests::decisive_moments_are_weighted_accrued_folded_and_reset ... ok
test state::tests::national_tournament_win_increments_the_right_season_counter_only ... ok
test state::tests::decisive_weighting_tracks_late_season_table_tension ... ok
test state::tests::noop_leaves_state_unchanged ... ok
test state::tests::retire_banks_running_season_into_career_totals ... ok
test state::tests::advance_weeks_stops_on_event ... ok
test tactical_identity::tests::identity_deterministic_per_seed ... ok
test tactical_identity::tests::identity_differs_across_seeds ... ok
test tactical_identity::tests::natural_and_awkward_fit_are_both_reachable ... ok
test tactical_identity::tests::identity_weights_sum_to_average_one ... ok
test state::tests::set_routine_persists ... ok
test week::tests::durability_neutral_value_reproduces_pre_existing_injury_numbers ... ok
test week::tests::higher_durability_reduces_injury_probability ... ok
test week::tests::resting_recovers_energy ... ok
test week::tests::energy_stays_in_bounds ... ok
test week::tests::current_never_exceeds_potential ... ok
test week::tests::old_player_physical_declines ... ok
test week::tests::attrs_stay_in_valid_range ... ok
test generation::tests::tactical_bias_is_bounded ... ok
test player::tests::durability_never_serialized_or_displayed_raw ... ok

test result: ok. 56 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/golden_generate.rs (target/debug/deps/golden_generate-6fac584e78fb79b4)

running 2 tests
test golden_seed_12345_forward ... ok
test golden_seed_777_defender ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_phases_8_10.rs (target/debug/deps/golden_phases_8_10-02fa3089223a4b28)

running 17 tests
test accept_contract_resets_power_ladder ... ok
test agitate_advances_power_ladder ... ok
test agitate_burns_character_rep ... ok
test batch_tick_advances_peer_stats ... ok
test collect_wage_increases_savings_and_counts_down_contract ... ok
test declare_rival_records_peer_and_season ... ok
test flashy_lifestyle_has_lower_mult ... ok
test peers_are_deterministic_across_runs ... ok
test retire_sets_retired_flag ... ok
test round_result_counts_standout_matches_at_threshold ... ok
test season_end_legacy_best_ovr_is_a_running_max ... ok
test season_end_legacy_folds_standout_and_transfer_counters ... ok
test start_season_resets_standout_and_transfer_request_counters ... ok
test season_end_legacy_folds_national_tournament_wins ... ok
test transfer_changes_club ... ok
test professional_lifestyle_boosts_growth ... ok
test attrs_stay_in_bounds_with_lifestyle_professional ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_reduce.rs (target/debug/deps/golden_reduce-9b0f7a59157c5cf8)

running 2 tests
test golden_delta_sequence ... ok
test golden_noop_preserves_all_attrs ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_week.rs (target/debug/deps/golden_week-9caaf8f8b16d5eff)

running 3 tests
test dump_52_weeks_new_values ... ok
test golden_52_weeks_forward ... ok
test long_horizon_full_career ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/spec_phase10_economy.rs (target/debug/deps/spec_phase10_economy-a969b81e5e7ab424)

running 4 tests
test bankruptcy_is_reachable ... ok
test golden_cashflow_over_a_career ... ok
test dev_level_zero_is_neutral ... ok
test dev_investment_respects_talent_ceiling ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase10_life.rs (target/debug/deps/spec_phase10_life-5de3c09da14d4d7b)

running 4 tests
test relationships_and_reps_stay_in_range ... ok
test rupture_triggers_a_scandal ... ok
test media_response_is_a_real_tradeoff ... ok
test scandal_fires_once_not_every_dip ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase10_lifestyle.rs (target/debug/deps/spec_phase10_lifestyle-cc519014f3b2ed84)

running 5 tests
test lifestyle_never_breaks_talent_ceiling ... ok
test professional_lifestyle_reaches_higher_peak ... ok
test golden_lifestyle_seed3 ... ok
test flashy_lifestyle_increases_injuries ... ok
test lifestyle_pro_dominates_flashy_across_seeds ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s

     Running tests/spec_phase10_longhorizon.rs (target/debug/deps/spec_phase10_longhorizon-94dd34cf71ffebef)

running 1 test
test full_career_to_retirement_holds_invariants ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/spec_phase10_retire.rs (target/debug/deps/spec_phase10_retire-336a9857def29a00)

running 3 tests
test nobody_plays_past_the_hard_age ... ok
test out_of_contract_veteran_retires ... ok
test young_contracted_player_does_not_retire ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase10_sponsors.rs (target/debug/deps/spec_phase10_sponsors-56f75c0866f7ed30)

running 4 tests
test marketability_gates_sponsor_tier ... ok
test over_commercialising_dents_reputation ... ok
test sponsor_income_flows_into_savings ... ok
test sponsor_obligations_drain_energy_but_none_is_neutral ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase35_calendar.rs (target/debug/deps/spec_phase35_calendar-3b69c3a29c819f51)

running 3 tests
test epoch_day_advances_seven_per_week ... ok
test calendar_flashpoints_surface_over_a_season ... ok
test calendar_seed_does_not_affect_growth ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_round4_slice5_suspension_ledger.rs (target/debug/deps/spec_round4_slice5_suspension_ledger-eb1db055a2d1db75)

running 4 tests
test league_suspension_does_not_block_cup_availability ... ok
test served_out_suspension_is_removed_from_the_ledger ... ok
test simultaneous_suspensions_in_two_competitions_decrement_independently ... ok
test suspension_in_one_competition_does_not_block_availability_in_another ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_time_model_age_sync.rs (target/debug/deps/spec_time_model_age_sync-c13beeb694fac144)

running 3 tests
test untrained_rounds_still_sync_to_the_calendar ... ok
test trained_every_round_still_hits_exact_target ... ok
test start_season_alone_backfills_to_the_yearly_target ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_fixed-aa9fd0f5ed4b831e)

running 7 tests
test tests::golden_add ... ok
test tests::golden_clamp_attr ... ok
test tests::golden_div ... ok
test tests::golden_mul ... ok
test tests::golden_from_int ... ok
test tests::ordering ... ok
test tests::sub_saturates ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_match-73de889009c4351b)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/clutch.rs (target/debug/deps/clutch-4f16c38c08025c03)

running 5 tests
test equalizer_while_trailing_is_clutch ... ok
test go_ahead_goal_from_level_is_clutch ... ok
test late_stops_in_one_goal_games_are_clutch ... ok
test insurance_goal_while_ahead_is_decisive_not_clutch ... ok
test non_decisive_is_never_clutch ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/decisive.rs (target/debug/deps/decisive-887cab2903b4e778)

running 7 tests
test actual_concession_does_not_count ... ok
test blowout_goal_does_not_count ... ok
test late_assist_in_close_game_counts ... ok
test comeback_goals_late_in_close_game_both_count ... ok
test late_defensive_stand_in_close_game_counts_card_or_not ... ok
test minute_cutoff_is_inclusive ... ok
test non_stakes_beat_does_not_count ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_match.rs (target/debug/deps/golden_match-1fe81322e0362aa5)

running 10 tests
test headspace_stays_bounded ... ok
test dump_c9_match_values ... ok
test golden_seed_42_balanced_auto ... ok
test form_influences_starting_headspace ... ok
test skip_and_play_use_same_engine ... ok
test output_independent_of_result ... ok
test high_composure_stabilises_headspace ... ok
test high_attr_beats_low_attr_over_trials ... ok
test strict_ref_and_aggression_produces_more_cards ... ok
test position_bias_suppresses_but_does_not_lock_off_role_beats ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.24s

     Running unittests src/lib.rs (target/debug/deps/goat_meta-e01d465d7a7e25d9)

running 14 tests
test pundits::tests::every_pundit_has_nonempty_content_fields ... ok
test pundits::tests::every_pundit_school_idx_in_range ... ok
test pundits::tests::no_two_schoolmates_share_a_personality_string ... ok
test pundits::tests::every_school_has_exactly_three_pundits ... ok
test pundits::tests::pundit_count_is_twelve ... ok
test pundits::tests::pundit_comment_pantheon_arm_unchanged_after_refactor ... ok
test pundits::tests::pundit_reputation_delta_neutral_is_always_zero ... ok
test pundits::tests::pundit_reputation_delta_scales_with_tier ... ok
test pundits::tests::pundit_reputation_delta_sign_matches_sentiment ... ok
test pundits::tests::season_pundit_rep_delta_averages_within_schools ... ok
test pundits::tests::sentiment_from_rank_matches_existing_thresholds ... ok
test pundits::tests::tier_for_is_deterministic_per_seed ... ok
test pundits::tests::tier_for_varies_across_pundits_and_seeds ... ok
test pundits::tests::tier_for_roughly_matches_declared_split ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/awards_no_overflow.rs (target/debug/deps/awards_no_overflow-fc6101cfe057c7ca)

running 1 test
test award_hashing_survives_a_full_career_without_overflow ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_legacy.rs (target/debug/deps/golden_legacy-2511423358616610)

running 9 tests
test early_career_ranks_low ... ok
test eye_test_school_prefers_moment_makers ... ok
test golden_axes_high_output_career ... ok
test icon_axis_reflects_fame_and_scandal ... ok
test icon_axis_neutral_career_matches_stub ... ok
test loyalty_school_prefers_one_club_legend ... ok
test no_career_tops_all_schools ... ok
test schools_disagree_on_mixed_profiles ... ok
test stats_purist_school_prefers_high_ovr_over_trophies ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_rng-5b188dd76054d66f)

running 9 tests
test tests::different_seeds_differ ... ok
test tests::golden_range_sequence ... ok
test tests::golden_seed_sequence ... ok
test tests::next_range_u64_single_value ... ok
test tests::next_range_u64_within_bounds ... ok
test tests::next_range_u8_within_bounds ... ok
test tests::same_seed_same_sequence ... ok
test tests::zero_seed_is_non_zero ... ok
test tests::range_covers_endpoints ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_save-c60dda742d591a0c)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/save_roundtrip.rs (target/debug/deps/save_roundtrip-2d18c4e4bc507546)

running 32 tests
test list_slots_on_empty_dir_reports_all_unoccupied ... ok
test old_v10_save_with_zero_suspension_scalar_migrates_to_an_empty_ledger ... ok
test list_slots_reports_one_occupied_slot_and_leaves_others_untouched ... ok
test old_v11_save_without_club_budgets_defaults_to_empty ... ok
test old_v13_save_without_managers_defaults_to_empty ... ok
test old_v12_save_without_academy_boosts_defaults_to_empty ... ok
test old_v14_save_without_assists_defaults_to_zero ... ok
test old_v15_save_without_decisive_moments_defaults_to_zero ... ok
test old_v10_save_with_bare_suspension_scalar_migrates_to_a_league_scoped_ledger_entry ... ok
test old_v17_save_without_membership_defaults_to_genesis_static ... ok
test old_v16_save_without_clutch_index_defaults_to_zero ... ok
test old_v18_save_without_career_base_year_defaults_to_2025 ... ok
test old_v7_save_without_lifestyle_score_defaults_to_balanced ... ok
test save_load_restores_age_and_energy ... ok
test old_v8_save_without_pantheon_signals_defaults_to_zero ... ok
test save_load_restores_academy_boosts_through_bytes ... ok
test save_load_restores_career_base_year_through_bytes ... ok
test save_load_restores_assists_through_bytes ... ok
test save_load_restores_club_budgets_through_bytes ... ok
test save_load_restores_clutch_index_through_bytes ... ok
test save_load_restores_current_attrs ... ok
test save_load_restores_epoch_day_through_bytes ... ok
test save_load_restores_familiarity ... ok
test save_load_restores_decisive_moments_through_bytes ... ok
test save_load_restores_managers_through_bytes ... ok
test save_load_restores_lifestyle_score_and_derived_tier ... ok
test save_load_restores_multiple_competition_suspensions_through_bytes ... ok
test save_load_restores_nation_membership_through_bytes ... ok
test save_load_restores_pantheon_signals ... ok
test save_load_restores_potentials_from_seed ... ok
test save_load_restores_phase10_economy_and_life ... ok
test save_load_restores_season_state ... ok

test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

     Running unittests src/lib.rs (target/debug/deps/goat_training-443bc54063b43d12)

running 10 tests
test growth::tests::archetype_curves_have_distinct_shapes ... ok
test growth::tests::archetype_lookup_matches_goat_core_table ... ok
test growth::tests::goat_core_clamp_idiom_holds ... ok
test growth::tests::growth_is_zero_at_the_ceiling ... ok
test growth::tests::energy_stays_in_bounds_through_any_sequence ... ok
test growth::tests::growth_monotonic_in_intensity ... ok
test growth::tests::growth_never_exceeds_headroom ... ok
test growth::tests::low_energy_reduces_growth ... ok
test growth::tests::mental_appreciates_with_age ... ok
test growth::tests::technical_outgains_physical_when_young ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_season.rs (target/debug/deps/golden_season-030598630c1444cd)

running 3 tests
test golden_training_season ... ok
test determinism_byte_identical ... ok
test engine_tick_matches_direct_drive ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_traits-94d896db89ce4792)

running 7 tests
test models::tests::beat_summoner_bonus_zero_when_none ... ok
test models::tests::ghost_proficient_boosts_positioning_beats ... ok
test models::tests::roll_respects_ceiling_invariant ... ok
test models::tests::non_beat_summoner_traits_boost_nothing ... ok
test models::tests::roundtrip_tier_as_u8 ... ok
test models::tests::tier_ordering_is_sane ... ok
test models::tests::upgrade_chain_is_complete ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/bl3_sim.rs (target/debug/deps/bl3_sim-80528ece6d6efe57)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/career_sim.rs (target/debug/deps/career_sim-f70587350303eacf)

running 1 test
test orbit_fixtures::tests::ids_are_deterministic_and_distinct_per_round ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/main.rs (target/debug/deps/goat_tui-222af41310ff28aa)

running 15 tests
test continental_dispatch::tests::knockout_rounds_match_expected_ladder_depth ... ok
test cup_dispatch::tests::entry_round_scales_with_tier ... ok
test national_dispatch::tests::group_stage_advances_matchday_by_matchday ... ok
test national_dispatch::tests::qualifying_campaign_finds_pc_in_exactly_one_group ... ok
test continental_dispatch::tests::group_stage_advances_matchday_by_matchday ... ok
test national_dispatch::tests::tournament_kind_matches_engine_cadence ... ok
test continental_dispatch::tests::qualified_tier_respects_taper_table ... ok
test continental_dispatch::tests::qualified_tier_only_from_top_flight ... ok
test continental_dispatch::tests::run_start_draws_three_distinct_opponents_never_the_pc ... ok
test cup_dispatch::tests::spacing_gates_which_league_rounds_have_a_cup_fixture ... ok
test orbit_fixtures::tests::ids_are_deterministic_and_distinct_per_round ... ok
test national_dispatch::tests::tournament_run_draws_three_distinct_opponents_never_the_pc_nation ... ok
test cup_dispatch::tests::fixture_due_is_deterministic_and_never_the_pc_themselves ... ok
test cup_dispatch::tests::no_fixture_before_entry_round_or_when_eliminated ... ok
test national_dispatch::tests::qualifying_round_robin_completes_after_five_rounds ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

     Running tests/career_sim_verdict.rs (target/debug/deps/career_sim_verdict-b5248f13e4248e00)

running 1 test
test verdict_lifestyle_label_reflects_actual_drifted_tier_not_cli_seed ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.16s

     Running tests/full_sim.rs (target/debug/deps/full_sim-ecd4905a57a63d4e)

running 11 tests
test red_card_triggers_suspension ... ok
test energy_stays_bounded_under_heavy_load ... ok
test training_raises_focused_attrs ... ok
test wage_collection_and_contract_countdown ... ok
test professional_lifestyle_outgrows_balanced ... ok
test form_stays_in_range ... ok
test legacy_evidence_accumulates ... ok
test rival_can_crystallise ... ok
test career_is_deterministic ... ok
test talent_ceiling_never_violated ... ok
test all_positions_5_seasons_invariants ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.53s

     Running tests/smoke_stdin.rs (target/debug/deps/smoke_stdin-8c93147cf4c07065)

running 21 tests
test double_w_in_same_round_shows_message_not_silent_noop ... FAILED
test game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names ... FAILED
test confirm_screen_blank_enter_reprompts_instead_of_discarding_character ... FAILED
test continue_trains_week_and_offers_match_once_in_one_match_week ... ok
test load_empty_slot_reports_empty_not_crash ... ok
test key_moments_lines_close_with_ellipsis_not_ragged_cutoff ... FAILED
test hard_retirement_age_is_forced_not_offered ... ok
test legacy_screen_notes_mid_season_batching ... FAILED
test player_sheet_explains_ovr_is_position_weighted ... FAILED
test continue_two_match_week_stops_once_per_match ... ok
test main_loop_unrecognized_command_messages_and_continues ... FAILED
test slot_picker_shows_all_nine_slots_as_empty_on_fresh_save_dir ... ok
test preseason_friendly_is_playable_and_leaves_the_league_untouched ... ok
test save_overwrite_requires_explicit_confirmation ... FAILED
test stdin_eof_mid_prompt_exits_instead_of_hanging ... ok
test save_to_empty_slot_succeeds_without_confirmation ... FAILED
test status_header_shows_energy_percent_and_labeled_discipline_count ... FAILED
test viewing_legacy_twice_at_season_end_does_not_double_credit_career_totals ... ok
test continue_break_week_elapses_without_a_keypress ... ok
test promotion_relegation_fires_at_season_boundary_and_applies_once ... ok
test promoted_clubs_appear_in_next_season_table ... ok

failures:

---- double_w_in_same_round_shows_message_not_silent_noop stdout ----

thread 'double_w_in_same_round_shows_message_not_silent_noop' (3936890) panicked at crates/goat-tui/tests/smoke_stdin.rs:155:5:
second W in the same fixture round should message instead of silently no-op:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names stdout ----

thread 'game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names' (3936892) panicked at crates/goat-tui/tests/smoke_stdin.rs:206:9:
[England / Manchester City] the nationality/club line must close cleanly even for a long club name:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- confirm_screen_blank_enter_reprompts_instead_of_discarding_character stdout ----

thread 'confirm_screen_blank_enter_reprompts_instead_of_discarding_character' (3936885) panicked at crates/goat-tui/tests/smoke_stdin.rs:236:5:
a blank Enter at the confirm screen should reprompt, not discard:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- key_moments_lines_close_with_ellipsis_not_ragged_cutoff stdout ----

thread 'key_moments_lines_close_with_ellipsis_not_ragged_cutoff' (3936897) panicked at crates/goat-tui/tests/smoke_stdin.rs:187:5:
expected at least one key-moment line:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- legacy_screen_notes_mid_season_batching stdout ----

thread 'legacy_screen_notes_mid_season_batching' (3936917) panicked at crates/goat-tui/tests/smoke_stdin.rs:139:5:
expected the mid-season batching note on the Legacy screen:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- player_sheet_explains_ovr_is_position_weighted stdout ----

thread 'player_sheet_explains_ovr_is_position_weighted' (3936926) panicked at crates/goat-tui/tests/smoke_stdin.rs:265:5:
expected the new OVR explanation line on the sheet screen:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- main_loop_unrecognized_command_messages_and_continues stdout ----

thread 'main_loop_unrecognized_command_messages_and_continues' (3936925) panicked at crates/goat-tui/tests/smoke_stdin.rs:219:5:
an unmapped key at the main loop should message, not silently redraw:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- save_overwrite_requires_explicit_confirmation stdout ----

thread 'save_overwrite_requires_explicit_confirmation' (3936943) panicked at crates/goat-tui/tests/smoke_stdin.rs:511:5:
re-saving to an occupied slot must prompt for overwrite confirmation:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   [N] New game   [L] Load   [Q] Quit
  > Goodbye.


---- save_to_empty_slot_succeeds_without_confirmation stdout ----

thread 'save_to_empty_slot_succeeds_without_confirmation' (3936949) panicked at crates/goat-tui/tests/smoke_stdin.rs:482:5:
saving to an empty slot should succeed directly:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Redcliffe…      ║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   [N] New game   [L] Load   [Q] Quit
  > Goodbye.


---- status_header_shows_energy_percent_and_labeled_discipline_count stdout ----

thread 'status_header_shows_energy_percent_and_labeled_discipline_count' (3936954) panicked at crates/goat-tui/tests/smoke_stdin.rs:277:5:
expected a numeric energy percentage next to the bar:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.



failures:
    confirm_screen_blank_enter_reprompts_instead_of_discarding_character
    double_w_in_same_round_shows_message_not_silent_noop
    game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names
    key_moments_lines_close_with_ellipsis_not_ragged_cutoff
    legacy_screen_notes_mid_season_batching
    main_loop_unrecognized_command_messages_and_continues
    player_sheet_explains_ovr_is_position_weighted
    save_overwrite_requires_explicit_confirmation
    save_to_empty_slot_succeeds_without_confirmation
    status_header_shows_energy_percent_and_labeled_discipline_count

test result: FAILED. 11 passed; 10 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

error: test failed, to rerun pass `-p goat-tui --test smoke_stdin`
=== EXIT: 101 ===
```

## 2. Pre-existing-failure verification (clean tree, change stashed)

```
=== clean tree (git stash) — cargo test -p goat-tui --test smoke_stdin ===
   Compiling goat-core v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-core)
   Compiling goat-world v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-world)
   Compiling goat-match v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-match)
   Compiling goat-meta v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-meta)
   Compiling goat-save v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-save)
   Compiling goat-tui v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-tui)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.71s
     Running tests/smoke_stdin.rs (target/debug/deps/smoke_stdin-eb3e0663a364f82e)

running 21 tests
test confirm_screen_blank_enter_reprompts_instead_of_discarding_character ... FAILED
test game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names ... FAILED
test double_w_in_same_round_shows_message_not_silent_noop ... FAILED
test continue_two_match_week_stops_once_per_match ... ok
test key_moments_lines_close_with_ellipsis_not_ragged_cutoff ... FAILED
test continue_trains_week_and_offers_match_once_in_one_match_week ... ok
test load_empty_slot_reports_empty_not_crash ... ok
test legacy_screen_notes_mid_season_batching ... FAILED
test main_loop_unrecognized_command_messages_and_continues ... FAILED
test hard_retirement_age_is_forced_not_offered ... ok
test player_sheet_explains_ovr_is_position_weighted ... FAILED
test preseason_friendly_is_playable_and_leaves_the_league_untouched ... ok
test slot_picker_shows_all_nine_slots_as_empty_on_fresh_save_dir ... ok
test save_to_empty_slot_succeeds_without_confirmation ... FAILED
test stdin_eof_mid_prompt_exits_instead_of_hanging ... ok
test save_overwrite_requires_explicit_confirmation ... FAILED
test status_header_shows_energy_percent_and_labeled_discipline_count ... FAILED
test viewing_legacy_twice_at_season_end_does_not_double_credit_career_totals ... ok
test continue_break_week_elapses_without_a_keypress ... ok
test promotion_relegation_fires_at_season_boundary_and_applies_once ... ok
test promoted_clubs_appear_in_next_season_table ... ok

failures:

---- confirm_screen_blank_enter_reprompts_instead_of_discarding_character stdout ----

thread 'confirm_screen_blank_enter_reprompts_instead_of_discarding_character' (3938035) panicked at crates/goat-tui/tests/smoke_stdin.rs:236:5:
a blank Enter at the confirm screen should reprompt, not discard:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

---- game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names stdout ----

thread 'game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names' (3938042) panicked at crates/goat-tui/tests/smoke_stdin.rs:206:9:
[England / Manchester City] the nationality/club line must close cleanly even for a long club name:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- double_w_in_same_round_shows_message_not_silent_noop stdout ----

thread 'double_w_in_same_round_shows_message_not_silent_noop' (3938040) panicked at crates/goat-tui/tests/smoke_stdin.rs:155:5:
second W in the same fixture round should message instead of silently no-op:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- key_moments_lines_close_with_ellipsis_not_ragged_cutoff stdout ----

thread 'key_moments_lines_close_with_ellipsis_not_ragged_cutoff' (3938050) panicked at crates/goat-tui/tests/smoke_stdin.rs:187:5:
expected at least one key-moment line:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- legacy_screen_notes_mid_season_batching stdout ----

thread 'legacy_screen_notes_mid_season_batching' (3938061) panicked at crates/goat-tui/tests/smoke_stdin.rs:139:5:
expected the mid-season batching note on the Legacy screen:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- main_loop_unrecognized_command_messages_and_continues stdout ----

thread 'main_loop_unrecognized_command_messages_and_continues' (3938072) panicked at crates/goat-tui/tests/smoke_stdin.rs:219:5:
an unmapped key at the main loop should message, not silently redraw:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- player_sheet_explains_ovr_is_position_weighted stdout ----

thread 'player_sheet_explains_ovr_is_position_weighted' (3938077) panicked at crates/goat-tui/tests/smoke_stdin.rs:265:5:
expected the new OVR explanation line on the sheet screen:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.


---- save_to_empty_slot_succeeds_without_confirmation stdout ----

thread 'save_to_empty_slot_succeeds_without_confirmation' (3938097) panicked at crates/goat-tui/tests/smoke_stdin.rs:482:5:
saving to an empty slot should succeed directly:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Redcliffe…      ║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   [N] New game   [L] Load   [Q] Quit
  > Goodbye.


---- save_overwrite_requires_explicit_confirmation stdout ----

thread 'save_overwrite_requires_explicit_confirmation' (3938095) panicked at crates/goat-tui/tests/smoke_stdin.rs:511:5:
re-saving to an occupied slot must prompt for overwrite confirmation:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   Please choose S, R, or Q.

╔══════════════════════════════════════════════╗
║  Unnamed Legend  OVR 63                      ║
║  OVR is position-weighted, not a simple avg. ║
╠══════════════════════════════════════════════╣
║  Position: ST          Seed: 1               ║
║  Nationality: England  Club: Solmoor Athletic║
║  Lifestyle: Balanced                          ║
╠══════════════════════════════════════════════╣
║  ATTRIBUTES (current / potential)            ║
║  ─────────────────────────────────────────── ║
║  PACE        76                               ║
║    Acceleration        76 /  90               ║
║    Sprint Speed        75 /  89               ║
║  SHOOTING    54                               ║
║    Finishing           64 /  92               ║
║    Long Shots          30 /  44               ║
║    Shot Power          60 /  87               ║
║    Volleys             58 /  84               ║
║    Penalties           62 /  89               ║
║    Att. Positioning    51 /  94               ║
║  PASSING     34                               ║
║    Short Pass          60 /  87               ║
║    Long Pass           30 /  44               ║
║    Vision              24 /  44               ║
║    Crossing            30 /  44               ║
║    FK Accuracy         30 /  44               ║
║    Curve               30 /  44               ║
║  DRIBBLING   50                               ║
║    Close Control       65 /  93               ║
║    Ball Control        58 /  83               ║
║    Agility             37 /  44               ║
║    Balance             37 /  44               ║
║    Reactions           53 /  98               ║
║    Composure           53 /  98               ║
║  DEFENDING   37                               ║
║    Standing Tackle     30 /  44               ║
║    Marking             24 /  44               ║
║    Interceptions       24 /  44               ║
║    Heading             77 /  91               ║
║    Sliding Tackle      30 /  44               ║
║  PHYSICAL    39                               ║
║    Strength            72 /  85               ║
║    Stamina             37 /  44               ║
║    Aggression          24 /  44               ║
║    Jumping             37 /  44               ║
║    Bravery             24 /  44               ║
╠══════════════════════════════════════════════╣
║  ROLES                                       ║
║  ─────────────────────────────────────────── ║
║  Inside Forward      55  (Natural     )       ║
║  Complete Forward    51  (Competent   )       ║
║  Target Forward      48  (Competent   )       ║
║  Pressing Forward    46  (Competent   )       ║
║  Trequartista        45  (Competent   )       ║
║  Winger              26  (Awkward     )       ║
║  Attacking Mid       24  (Awkward     )       ║
║  Wing Back           23  (Awkward     )       ║
║  Box-to-Box          23  (Awkward     )       ║
║  Centre Back         21  (Awkward     )       ║
║  Central Mid         20  (Awkward     )       ║
║  Full Back           20  (Awkward     )       ║
║  Sweeper             20  (Awkward     )       ║
║  Defensive Mid       20  (Awkward     )       ║
╚══════════════════════════════════════════════╝

  [S] Start game   [R] Re-roll   [Q] Back
  >   [N] New game   [L] Load   [Q] Quit
  > Goodbye.


---- status_header_shows_energy_percent_and_labeled_discipline_count stdout ----

thread 'status_header_shows_energy_percent_and_labeled_discipline_count' (3938106) panicked at crates/goat-tui/tests/smoke_stdin.rs:277:5:
expected a numeric energy percentage next to the bar:

╔══════════════════════════════════════════════╗
║         BECOME THE GOAT — v0.3 (TUI)        ║
╚══════════════════════════════════════════════╝

  [N] New game   [L] Load   [Q] Quit
  > 
--- CREATE YOUR PLAYER ---
  Player name: 
Pick a position:
  1. ST
  2. W
  3. WM
  4. CAM
  5. CM
  6. DM
  7. FB
  8. CB
  Choice [1-8]:   Seed (Enter = random): 
Pick a nation:
   1. England          (stature 27)
   2. Spain            (stature 41)
   3. Germany          (stature 64)
   4. Italy            (stature 50)
   5. France           (stature 59)
   6. Brazil           (stature 55)
   7. Argentina        (stature 80)
   8. Portugal         (stature 52)
   9. Netherlands      (stature 31)
  10. Belgium          (stature 88)
  11. Uruguay          (stature 94)
  12. Colombia         (stature 28)
  13. Croatia          (stature 78)
  14. Mexico           (stature 53)
  15. USA              (stature 63)
  16. Japan            (stature 34)
  17. South Korea      (stature 32)
  18. Nigeria          (stature 64)
  19. Morocco          (stature 43)
  20. Norway           (stature 31)
  Choice [1-20]: 
Pick a division:
  1. England Premier League
  2. England Division Two
  3. England Division Three
  Choice [1-3]: 
Pick a club:
   1. Kingsmere Albion       **
   2. Redcliffe Athletic     **
   3. Redcliffe Rovers       **
   4. Solmoor Athletic       **
   5. Marlow Albion          *
   6. Cresthill Athletic     **
   7. Cresthill City         *
   8. Marlow United          *
   9. Brackwell United       **
  10. Marlow City            *
  11. Ellsworth Athletic     **
  12. Fenwick Athletic       **
  13. Hartfield Town         **
  14. Ashford Town           *
  15. Ellsworth Town         **
  16. Kingsmere Athletic     *
  17. Ravensdale City        *
  18. Ashford City           *
  19. Wynstead United        *
  20. Hallowgate Albion      *
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]:   Invalid choice.
  Choice [1-20]: 
  No more input — exiting.



failures:
    confirm_screen_blank_enter_reprompts_instead_of_discarding_character
    double_w_in_same_round_shows_message_not_silent_noop
    game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names
    key_moments_lines_close_with_ellipsis_not_ragged_cutoff
    legacy_screen_notes_mid_season_batching
    main_loop_unrecognized_command_messages_and_continues
    player_sheet_explains_ovr_is_position_weighted
    save_overwrite_requires_explicit_confirmation
    save_to_empty_slot_succeeds_without_confirmation
    status_header_shows_energy_percent_and_labeled_discipline_count

test result: FAILED. 11 passed; 10 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

error: test failed, to rerun pass `-p goat-tui --test smoke_stdin`
=== EXIT: 101 ===
```

---

## 3. Follow-up: smoke_stdin script fix (option (b)) — 2026-09-14 21:54:58 +0700

The 10 pre-existing `goat-tui --test smoke_stdin` failures were fixed by updating the
stale scripted-stdin helpers to the current creation flow: the seed prompt now comes
right after position, before nation/division/club selection (world-genesis scale-up
prompt order). Changes in `crates/goat-tui/tests/smoke_stdin.rs`:

- `new_game_england_man_city` → `new_game_england_premier_league`:
  `N\n\n1\n1\n1\n1\n42\nS\n` → `N\n\n1\n42\n1\n1\n1\nS\n` (seed moved ahead of nation).
- `new_game_brazil_chapecoense` → `new_game_brazil_division_two`: same reorder
  (`...42\n2\n2\n2\nS`). Club names are world-generated, so the real-club names in the
  helper names/comments/failure labels were dropped.
- `confirm_screen_blank_enter_reprompts...` inline script: same reorder.
- `new_game_reaching_menu` now delegates to `new_game_england_premier_league`
  (byte-identical scripts); its stale 'older helpers no longer reach the menu'
  comment removed.
- Two tests needed more than prompt order: the 7-week pre-season means a match-week
  state must first be reached via the existing `through_pre_season()` helper —
  `double_w_in_same_round_shows_message_not_silent_noop` (the already-trained gate only
  bites in a competition week) and `key_moments_lines_close_with_ellipsis_not_ragged_cutoff`
  (KEY MOMENTS only renders after a real match result — skip round 1).

Final result: **all green** — fmt exit 0, clippy exit 0, `cargo test --workspace` exit 0,
473 tests passed, 0 failed (57 test binaries/suites). Raw output below.

```
=== COMMAND: cargo fmt --check ===
=== EXIT: 0 ===

=== COMMAND: cargo clippy --workspace --all-targets -- -D warnings ===
    Checking goat-tui v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-tui)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.21s
=== EXIT: 0 ===

=== COMMAND: cargo test --workspace ===
   Compiling goat-tui v0.1.0 (/home/tungdvs/projects/goat-rust/crates/goat-tui)
    Finished `test` profile [unoptimized + debuginfo] target(s) in 0.32s
     Running unittests src/lib.rs (target/debug/deps/goat_bridge-428aad550e5adf58)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_bridge_parity.rs (target/debug/deps/spec_bridge_parity-2d2642b7aab036a6)

running 16 tests
test advance_weeks_caps_to_one_week_while_match_is_pending ... ok
test bridge_path_matches_direct_reduce ... ok
test bridge_phase10_actions_match_direct_reduce ... ok
test different_seeds_diverge ... ok
test calendar_shifts_with_played_rounds ... ok
test double_fixture_week_ticks_once ... ok
test full_season_and_season_end_flow ... ok
test each_position_seeds_matching_family ... ok
test interactive_match_completes_and_advances_round ... ok
test new_game_snapshot_is_sane ... ok
test new_game_with_role_choice_matches_direct ... ok
test retire_banks_running_season_via_bridge ... ok
test retire_sets_flag_via_bridge ... ok
test same_seed_same_script_is_deterministic ... ok
test save_load_roundtrip_preserves_snapshot ... ok
test world_read_models_return_summaries_without_mutating_state ... ok

test result: ok. 16 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s

     Running unittests src/lib.rs (target/debug/deps/goat_calendar-d3fa8f0c88867045)

running 7 tests
test clock::tests::calendar_window_contains_boundary_values ... ok
test clock::tests::epoch_relative_day_roundtrips ... ok
test clock::tests::sample_season_windows_do_not_overlap ... ok
test clock::tests::season_days_is_365_for_full_year ... ok
test rng_stream::tests::different_domains_produce_different_seeds ... ok
test rng_stream::tests::forked_stream_is_independent ... ok
test rng_stream::tests::same_seed_same_fork_sequence ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/conflict_resolution.rs (target/debug/deps/conflict_resolution-876c825df382391f)

running 7 tests
test bumped_fixture_avoids_active_windows ... ok
test bumped_fixture_reschedules_forward_not_backward ... ok
test no_clash_is_a_no_op ... ok
test bumped_fixture_respects_min_rest_gap ... ok
test higher_priority_competition_wins_same_day_clash ... ok
test two_legged_tie_reschedules_together ... ok
test playable_gate_league_and_cup_clash_resolves_to_exactly_one_match_per_day ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_calendar.rs (target/debug/deps/golden_calendar-73c248978d31ca1e)

running 10 tests
test different_seeds_differ_when_using_rng ... ok
test golden_advance_bounded_breaks_on_hard_stop ... ok
test golden_advance_bounded_no_break_runs_full ... ok
test determinism_same_seed_same_advance_until_flashpoint ... ok
test golden_chained_advance_bounded ... ok
test hard_stop_flushes_pending_softs ... ok
test golden_seed_stop_days ... ok
test soft_flashpoint_flushes_at_threshold ... ok
test sim_season_headless_advances_past_season_end ... ok
test determinism_sim_season_headless ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_round4_slice5_congestion_sanity.rs (target/debug/deps/spec_round4_slice5_congestion_sanity-daaffe25396d253d)

running 3 tests
test congestion_score_counts_every_orbit_competitions_fixtures_in_the_window ... ok
test congestion_score_is_higher_under_slice5_density_than_league_only ... ok
test soft_flush_threshold_can_fire_from_one_busy_multi_competition_week_alone ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_core-bfb13655355a5b6f)

running 56 tests
test calendar_loop::tests::epoch_day_advances_seven_per_week ... ok
test calendar_loop::tests::off_season_window_does_not_overlap_transfer_summer ... ok
test derive::tests::elite_key_attr_yields_high_ovr ... ok
test derive::tests::familiarity_tier_ordering ... ok
test derive::tests::family_avg_uniform ... ok
test derive::tests::flat_player_rating_equals_value ... ok
test derive::tests::off_role_spike_does_not_inflate ... ok
test derive::tests::ovr_diversity_across_seeds ... ok
test calendar_loop::tests::windows_fire_once_on_entry_over_a_season ... ok
test derive::tests::position_familiarity_tier_ordering ... ok
test derive::tests::role_rating_monotonic_in_key_attr ... ok
test derive::tests::vacuum_specialist_is_mid_not_elite ... ok
test generation::tests::all_attrs_in_valid_range ... ok
test generation::tests::chosen_position_favored_in_familiarity ... ok
test generation::tests::chosen_role_is_natural_and_shapes_familiarity ... ok
test generation::tests::current_never_exceeds_potential ... ok
test generation::tests::different_seeds_produce_different_players ... ok
test generation::tests::durability_is_deterministic_per_seed ... ok
test calendar_loop::tests::off_season_window_only_fires_in_a_tournament_season ... ok
test generation::tests::forward_key_attrs_outrank_zero_weight_attrs ... ok
test generation::tests::durability_varies_across_seeds ... ok
test generation::tests::none_role_path_is_unchanged_by_the_role_feature ... ok
test generation::tests::primary_position_set_correctly ... ok
test generation::tests::same_seed_same_player ... ok
test generation::tests::tactical_bias_shifts_technical_club_toward_technical_attrs ... ok
test generation::tests::winger_position_reachable_directly_and_shapes_generation ... ok
test state::tests::advance_week_grows_focused_attr ... ok
test generation::tests::unbiased_path_is_byte_identical ... ok
test state::tests::apply_pundit_reputation_impact_clamps_to_0_100 ... ok
test state::tests::assists_accrue_fold_and_reset_like_goals ... ok
test state::tests::advance_week_raw_growth_nonzero_but_display_truncates_to_zero ... ok
test state::tests::apply_pundit_reputation_impact_is_additive_not_overwriting ... ok
test state::tests::attr_delta_applies_correctly ... ok
test state::tests::attr_delta_clamped_at_min ... ok
test state::tests::attr_delta_clamped_by_ceiling ... ok
test state::tests::advance_weeks_stops_on_event ... ok
test state::tests::clutch_index_shares_weighting_and_folds_like_decisive ... ok
test state::tests::decisive_moments_are_weighted_accrued_folded_and_reset ... ok
test state::tests::national_tournament_win_increments_the_right_season_counter_only ... ok
test state::tests::noop_leaves_state_unchanged ... ok
test state::tests::decisive_weighting_tracks_late_season_table_tension ... ok
test tactical_identity::tests::identity_deterministic_per_seed ... ok
test state::tests::set_routine_persists ... ok
test tactical_identity::tests::identity_differs_across_seeds ... ok
test tactical_identity::tests::identity_weights_sum_to_average_one ... ok
test state::tests::retire_banks_running_season_into_career_totals ... ok
test tactical_identity::tests::natural_and_awkward_fit_are_both_reachable ... ok
test week::tests::durability_neutral_value_reproduces_pre_existing_injury_numbers ... ok
test week::tests::higher_durability_reduces_injury_probability ... ok
test week::tests::resting_recovers_energy ... ok
test week::tests::energy_stays_in_bounds ... ok
test week::tests::current_never_exceeds_potential ... ok
test week::tests::attrs_stay_in_valid_range ... ok
test week::tests::old_player_physical_declines ... ok
test generation::tests::tactical_bias_is_bounded ... ok
test player::tests::durability_never_serialized_or_displayed_raw ... ok

test result: ok. 56 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/golden_generate.rs (target/debug/deps/golden_generate-6fac584e78fb79b4)

running 2 tests
test golden_seed_777_defender ... ok
test golden_seed_12345_forward ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_phases_8_10.rs (target/debug/deps/golden_phases_8_10-02fa3089223a4b28)

running 17 tests
test accept_contract_resets_power_ladder ... ok
test agitate_advances_power_ladder ... ok
test agitate_burns_character_rep ... ok
test batch_tick_advances_peer_stats ... ok
test collect_wage_increases_savings_and_counts_down_contract ... ok
test declare_rival_records_peer_and_season ... ok
test flashy_lifestyle_has_lower_mult ... ok
test peers_are_deterministic_across_runs ... ok
test retire_sets_retired_flag ... ok
test round_result_counts_standout_matches_at_threshold ... ok
test season_end_legacy_best_ovr_is_a_running_max ... ok
test season_end_legacy_folds_national_tournament_wins ... ok
test season_end_legacy_folds_standout_and_transfer_counters ... ok
test start_season_resets_standout_and_transfer_request_counters ... ok
test transfer_changes_club ... ok
test professional_lifestyle_boosts_growth ... ok
test attrs_stay_in_bounds_with_lifestyle_professional ... ok

test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_reduce.rs (target/debug/deps/golden_reduce-9b0f7a59157c5cf8)

running 2 tests
test golden_delta_sequence ... ok
test golden_noop_preserves_all_attrs ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_week.rs (target/debug/deps/golden_week-9caaf8f8b16d5eff)

running 3 tests
test dump_52_weeks_new_values ... ok
test golden_52_weeks_forward ... ok
test long_horizon_full_career ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/spec_phase10_economy.rs (target/debug/deps/spec_phase10_economy-a969b81e5e7ab424)

running 4 tests
test bankruptcy_is_reachable ... ok
test golden_cashflow_over_a_career ... ok
test dev_level_zero_is_neutral ... ok
test dev_investment_respects_talent_ceiling ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase10_life.rs (target/debug/deps/spec_phase10_life-5de3c09da14d4d7b)

running 4 tests
test media_response_is_a_real_tradeoff ... ok
test relationships_and_reps_stay_in_range ... ok
test rupture_triggers_a_scandal ... ok
test scandal_fires_once_not_every_dip ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase10_lifestyle.rs (target/debug/deps/spec_phase10_lifestyle-cc519014f3b2ed84)

running 5 tests
test lifestyle_never_breaks_talent_ceiling ... ok
test professional_lifestyle_reaches_higher_peak ... ok
test golden_lifestyle_seed3 ... ok
test flashy_lifestyle_increases_injuries ... ok
test lifestyle_pro_dominates_flashy_across_seeds ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.13s

     Running tests/spec_phase10_longhorizon.rs (target/debug/deps/spec_phase10_longhorizon-94dd34cf71ffebef)

running 1 test
test full_career_to_retirement_holds_invariants ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

     Running tests/spec_phase10_retire.rs (target/debug/deps/spec_phase10_retire-336a9857def29a00)

running 3 tests
test nobody_plays_past_the_hard_age ... ok
test out_of_contract_veteran_retires ... ok
test young_contracted_player_does_not_retire ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase10_sponsors.rs (target/debug/deps/spec_phase10_sponsors-56f75c0866f7ed30)

running 4 tests
test marketability_gates_sponsor_tier ... ok
test sponsor_income_flows_into_savings ... ok
test over_commercialising_dents_reputation ... ok
test sponsor_obligations_drain_energy_but_none_is_neutral ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_phase35_calendar.rs (target/debug/deps/spec_phase35_calendar-3b69c3a29c819f51)

running 3 tests
test epoch_day_advances_seven_per_week ... ok
test calendar_flashpoints_surface_over_a_season ... ok
test calendar_seed_does_not_affect_growth ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_round4_slice5_suspension_ledger.rs (target/debug/deps/spec_round4_slice5_suspension_ledger-eb1db055a2d1db75)

running 4 tests
test league_suspension_does_not_block_cup_availability ... ok
test served_out_suspension_is_removed_from_the_ledger ... ok
test simultaneous_suspensions_in_two_competitions_decrement_independently ... ok
test suspension_in_one_competition_does_not_block_availability_in_another ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/spec_time_model_age_sync.rs (target/debug/deps/spec_time_model_age_sync-c13beeb694fac144)

running 3 tests
test untrained_rounds_still_sync_to_the_calendar ... ok
test trained_every_round_still_hits_exact_target ... ok
test start_season_alone_backfills_to_the_yearly_target ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_fixed-aa9fd0f5ed4b831e)

running 7 tests
test tests::golden_add ... ok
test tests::golden_from_int ... ok
test tests::golden_clamp_attr ... ok
test tests::golden_div ... ok
test tests::golden_mul ... ok
test tests::ordering ... ok
test tests::sub_saturates ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_match-73de889009c4351b)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/clutch.rs (target/debug/deps/clutch-4f16c38c08025c03)

running 5 tests
test equalizer_while_trailing_is_clutch ... ok
test go_ahead_goal_from_level_is_clutch ... ok
test insurance_goal_while_ahead_is_decisive_not_clutch ... ok
test non_decisive_is_never_clutch ... ok
test late_stops_in_one_goal_games_are_clutch ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/decisive.rs (target/debug/deps/decisive-887cab2903b4e778)

running 7 tests
test actual_concession_does_not_count ... ok
test blowout_goal_does_not_count ... ok
test comeback_goals_late_in_close_game_both_count ... ok
test late_assist_in_close_game_counts ... ok
test late_defensive_stand_in_close_game_counts_card_or_not ... ok
test minute_cutoff_is_inclusive ... ok
test non_stakes_beat_does_not_count ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_match.rs (target/debug/deps/golden_match-1fe81322e0362aa5)

running 10 tests
test headspace_stays_bounded ... ok
test dump_c9_match_values ... ok
test golden_seed_42_balanced_auto ... ok
test form_influences_starting_headspace ... ok
test skip_and_play_use_same_engine ... ok
test output_independent_of_result ... ok
test high_attr_beats_low_attr_over_trials ... ok
test high_composure_stabilises_headspace ... ok
test strict_ref_and_aggression_produces_more_cards ... ok
test position_bias_suppresses_but_does_not_lock_off_role_beats ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.23s

     Running unittests src/lib.rs (target/debug/deps/goat_meta-e01d465d7a7e25d9)

running 14 tests
test pundits::tests::every_pundit_school_idx_in_range ... ok
test pundits::tests::every_pundit_has_nonempty_content_fields ... ok
test pundits::tests::every_school_has_exactly_three_pundits ... ok
test pundits::tests::no_two_schoolmates_share_a_personality_string ... ok
test pundits::tests::pundit_count_is_twelve ... ok
test pundits::tests::pundit_comment_pantheon_arm_unchanged_after_refactor ... ok
test pundits::tests::pundit_reputation_delta_neutral_is_always_zero ... ok
test pundits::tests::pundit_reputation_delta_scales_with_tier ... ok
test pundits::tests::pundit_reputation_delta_sign_matches_sentiment ... ok
test pundits::tests::season_pundit_rep_delta_averages_within_schools ... ok
test pundits::tests::sentiment_from_rank_matches_existing_thresholds ... ok
test pundits::tests::tier_for_is_deterministic_per_seed ... ok
test pundits::tests::tier_for_varies_across_pundits_and_seeds ... ok
test pundits::tests::tier_for_roughly_matches_declared_split ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/awards_no_overflow.rs (target/debug/deps/awards_no_overflow-fc6101cfe057c7ca)

running 1 test
test award_hashing_survives_a_full_career_without_overflow ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_legacy.rs (target/debug/deps/golden_legacy-2511423358616610)

running 9 tests
test eye_test_school_prefers_moment_makers ... ok
test early_career_ranks_low ... ok
test golden_axes_high_output_career ... ok
test icon_axis_neutral_career_matches_stub ... ok
test icon_axis_reflects_fame_and_scandal ... ok
test loyalty_school_prefers_one_club_legend ... ok
test no_career_tops_all_schools ... ok
test schools_disagree_on_mixed_profiles ... ok
test stats_purist_school_prefers_high_ovr_over_trophies ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_rng-5b188dd76054d66f)

running 9 tests
test tests::different_seeds_differ ... ok
test tests::golden_range_sequence ... ok
test tests::golden_seed_sequence ... ok
test tests::next_range_u64_single_value ... ok
test tests::next_range_u64_within_bounds ... ok
test tests::next_range_u8_within_bounds ... ok
test tests::zero_seed_is_non_zero ... ok
test tests::same_seed_same_sequence ... ok
test tests::range_covers_endpoints ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_save-c60dda742d591a0c)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/save_roundtrip.rs (target/debug/deps/save_roundtrip-2d18c4e4bc507546)

running 32 tests
test list_slots_on_empty_dir_reports_all_unoccupied ... ok
test list_slots_reports_one_occupied_slot_and_leaves_others_untouched ... ok
test old_v15_save_without_decisive_moments_defaults_to_zero ... ok
test old_v11_save_without_club_budgets_defaults_to_empty ... ok
test old_v14_save_without_assists_defaults_to_zero ... ok
test old_v10_save_with_bare_suspension_scalar_migrates_to_a_league_scoped_ledger_entry ... ok
test old_v12_save_without_academy_boosts_defaults_to_empty ... ok
test old_v10_save_with_zero_suspension_scalar_migrates_to_an_empty_ledger ... ok
test old_v13_save_without_managers_defaults_to_empty ... ok
test old_v16_save_without_clutch_index_defaults_to_zero ... ok
test old_v18_save_without_career_base_year_defaults_to_2025 ... ok
test old_v17_save_without_membership_defaults_to_genesis_static ... ok
test old_v7_save_without_lifestyle_score_defaults_to_balanced ... ok
test save_load_restores_academy_boosts_through_bytes ... ok
test old_v8_save_without_pantheon_signals_defaults_to_zero ... ok
test save_load_restores_age_and_energy ... ok
test save_load_restores_assists_through_bytes ... ok
test save_load_restores_career_base_year_through_bytes ... ok
test save_load_restores_clutch_index_through_bytes ... ok
test save_load_restores_club_budgets_through_bytes ... ok
test save_load_restores_decisive_moments_through_bytes ... ok
test save_load_restores_current_attrs ... ok
test save_load_restores_epoch_day_through_bytes ... ok
test save_load_restores_lifestyle_score_and_derived_tier ... ok
test save_load_restores_managers_through_bytes ... ok
test save_load_restores_multiple_competition_suspensions_through_bytes ... ok
test save_load_restores_nation_membership_through_bytes ... ok
test save_load_restores_familiarity ... ok
test save_load_restores_pantheon_signals ... ok
test save_load_restores_phase10_economy_and_life ... ok
test save_load_restores_potentials_from_seed ... ok
test save_load_restores_season_state ... ok

test result: ok. 32 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s

     Running unittests src/lib.rs (target/debug/deps/goat_training-443bc54063b43d12)

running 10 tests
test growth::tests::archetype_curves_have_distinct_shapes ... ok
test growth::tests::archetype_lookup_matches_goat_core_table ... ok
test growth::tests::energy_stays_in_bounds_through_any_sequence ... ok
test growth::tests::goat_core_clamp_idiom_holds ... ok
test growth::tests::growth_is_zero_at_the_ceiling ... ok
test growth::tests::growth_monotonic_in_intensity ... ok
test growth::tests::growth_never_exceeds_headroom ... ok
test growth::tests::low_energy_reduces_growth ... ok
test growth::tests::mental_appreciates_with_age ... ok
test growth::tests::technical_outgains_physical_when_young ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running tests/golden_season.rs (target/debug/deps/golden_season-030598630c1444cd)

running 3 tests
test golden_training_season ... ok
test determinism_byte_identical ... ok
test engine_tick_matches_direct_drive ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_traits-94d896db89ce4792)

running 7 tests
test models::tests::beat_summoner_bonus_zero_when_none ... ok
test models::tests::ghost_proficient_boosts_positioning_beats ... ok
test models::tests::non_beat_summoner_traits_boost_nothing ... ok
test models::tests::roll_respects_ceiling_invariant ... ok
test models::tests::roundtrip_tier_as_u8 ... ok
test models::tests::tier_ordering_is_sane ... ok
test models::tests::upgrade_chain_is_complete ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/bl3_sim.rs (target/debug/deps/bl3_sim-80528ece6d6efe57)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/career_sim.rs (target/debug/deps/career_sim-f70587350303eacf)

running 1 test
test orbit_fixtures::tests::ids_are_deterministic_and_distinct_per_round ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/main.rs (target/debug/deps/goat_tui-222af41310ff28aa)

running 15 tests
test continental_dispatch::tests::knockout_rounds_match_expected_ladder_depth ... ok
test cup_dispatch::tests::entry_round_scales_with_tier ... ok
test national_dispatch::tests::group_stage_advances_matchday_by_matchday ... ok
test national_dispatch::tests::qualifying_campaign_finds_pc_in_exactly_one_group ... ok
test continental_dispatch::tests::run_start_draws_three_distinct_opponents_never_the_pc ... ok
test national_dispatch::tests::tournament_kind_matches_engine_cadence ... ok
test national_dispatch::tests::tournament_run_draws_three_distinct_opponents_never_the_pc_nation ... ok
test orbit_fixtures::tests::ids_are_deterministic_and_distinct_per_round ... ok
test continental_dispatch::tests::group_stage_advances_matchday_by_matchday ... ok
test continental_dispatch::tests::qualified_tier_respects_taper_table ... ok
test cup_dispatch::tests::fixture_due_is_deterministic_and_never_the_pc_themselves ... ok
test continental_dispatch::tests::qualified_tier_only_from_top_flight ... ok
test cup_dispatch::tests::no_fixture_before_entry_round_or_when_eliminated ... ok
test cup_dispatch::tests::spacing_gates_which_league_rounds_have_a_cup_fixture ... ok
test national_dispatch::tests::qualifying_round_robin_completes_after_five_rounds ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s

     Running tests/career_sim_verdict.rs (target/debug/deps/career_sim_verdict-b5248f13e4248e00)

running 1 test
test verdict_lifestyle_label_reflects_actual_drifted_tier_not_cli_seed ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.15s

     Running tests/full_sim.rs (target/debug/deps/full_sim-ecd4905a57a63d4e)

running 11 tests
test red_card_triggers_suspension ... ok
test energy_stays_bounded_under_heavy_load ... ok
test training_raises_focused_attrs ... ok
test wage_collection_and_contract_countdown ... ok
test professional_lifestyle_outgrows_balanced ... ok
test form_stays_in_range ... ok
test legacy_evidence_accumulates ... ok
test rival_can_crystallise ... ok
test talent_ceiling_never_violated ... ok
test career_is_deterministic ... ok
test all_positions_5_seasons_invariants ... ok

test result: ok. 11 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.60s

     Running tests/smoke_stdin.rs (target/debug/deps/smoke_stdin-8c93147cf4c07065)

running 21 tests
test hard_retirement_age_is_forced_not_offered ... ok
test double_w_in_same_round_shows_message_not_silent_noop ... ok
test confirm_screen_blank_enter_reprompts_instead_of_discarding_character ... ok
test key_moments_lines_close_with_ellipsis_not_ragged_cutoff ... ok
test load_empty_slot_reports_empty_not_crash ... ok
test legacy_screen_notes_mid_season_batching ... ok
test continue_trains_week_and_offers_match_once_in_one_match_week ... ok
test continue_two_match_week_stops_once_per_match ... ok
test main_loop_unrecognized_command_messages_and_continues ... ok
test player_sheet_explains_ovr_is_position_weighted ... ok
test preseason_friendly_is_playable_and_leaves_the_league_untouched ... ok
test game_sheet_and_player_sheet_boxes_close_for_short_and_long_club_names ... ok
test slot_picker_shows_all_nine_slots_as_empty_on_fresh_save_dir ... ok
test stdin_eof_mid_prompt_exits_instead_of_hanging ... ok
test save_to_empty_slot_succeeds_without_confirmation ... ok
test status_header_shows_energy_percent_and_labeled_discipline_count ... ok
test viewing_legacy_twice_at_season_end_does_not_double_credit_career_totals ... ok
test save_overwrite_requires_explicit_confirmation ... ok
test continue_break_week_elapses_without_a_keypress ... ok
test promotion_relegation_fires_at_season_boundary_and_applies_once ... ok
test promoted_clubs_appear_in_next_season_table ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s

     Running unittests src/lib.rs (target/debug/deps/goat_web-6564632b503634a1)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

     Running unittests src/lib.rs (target/debug/deps/goat_world-2ec4f043aaae11bd)

running 139 tests
test academy::tests::academy_boost_never_exceeds_cap ... ok
test academy::tests::academy_boost_decays_without_reinvestment ... ok
test academy::tests::academy_investment_has_diminishing_returns ... ok
test academy::tests::apply_academy_investment_ignores_nonpositive_spend ... ok
test academy::tests::run_academy_investment_pass_spends_exactly_the_lane_cap ... ok
test calendar::tests::break_week_has_no_rounds ... ok
test academy::tests::academy_boost_raises_effective_intake_anchor ... ok
test calendar::tests::counts_sum_to_rounds_per_season ... ok
test calendar::tests::round_to_week_first_round ... ok
test calendar::tests::date_crosses_year_boundary ... ok
test calendar::tests::match_weekdays_correct_every_season_year ... ok
test calendar::tests::round_to_week_week1_rounds ... ok
test calendar::tests::season_opener_date ... ok
test calendar::tests::two_match_week_dates ... ok
test calendar::tests::week_day_offset_matches_weekday_pattern ... ok
test calendar::tests::week_day_offset_strictly_increases_with_week ... ok
test calendar::tests::week_to_rounds_preseason_is_empty ... ok
test calendar::tests::week_to_rounds_week1 ... ok
test continental::tests::club_league_helper_is_used_correctly_for_clubs_per_div ... ok
test continental::tests::continental_group_draw_deterministic_per_seed ... ok
test continental::tests::continental_group_stage_top_two_advance ... ok
test continental::tests::continental_season_is_deterministic_per_seed ... ok
test continental::tests::continental_champion_per_tier_per_season ... ok
test continental::tests::continental_slots_match_taper_table ... ok
test continental::tests::group_stage_size_num_groups_knockout_size_are_consistent ... ok
test continental::tests::continental_tier2_knockout_uses_a_bye_round_at_24_to_3 ... ok
test continental::tests::continental_streams_independent_of_domestic_cup ... ok
test continental::tests::group_draw_covers_every_qualified_club_exactly_once ... ok
test continental::tests::slot_allocation_is_deterministic_and_a_total_order ... ok
test continental::tests::tier1_and_tier3_knockouts_need_no_byes ... ok
test domestic_cup::tests::bracket_converges_to_one_champion_per_nation_per_season ... ok
test domestic_cup::tests::different_rounds_or_seasons_redraw_differently ... ok
test domestic_cup::tests::domestic_cup_draw_is_deterministic_per_seed ... ok
test continental::tests::qualify_clubs_reads_only_tier1_position ... ok
test domestic_cup::tests::even_pool_never_produces_a_bye ... ok
test domestic_cup::tests::cup_is_deterministic_per_seed ... ok
test domestic_cup::tests::two_tier1_clubs_can_meet_in_their_entry_round ... ok
test economy::tests::age_value_pct_peaks_in_mid_twenties ... ok
test economy::tests::budget_can_go_negative_and_stays_negative_until_income_recovers ... ok
test economy::tests::total_income_is_monotonic_in_strength_and_tier ... ok
test economy::tests::valuation_favors_current_over_potential ... ok
test economy::tests::valuation_underprices_young_high_ceiling_players_relative_to_ovr_sum ... ok
test economy::tests::window_wage_deduction_scales_with_squad_quality_and_size ... ok
test domestic_cup::tests::tier_clubs_reads_current_membership ... ok
test domestic_cup::tests::entry_table_matches_confirmed_shape ... ok
test history::tests::backfill_is_internally_consistent ... ok
test manager::tests::hire_replacement_resets_form_and_grace_period_but_keeps_identity ... ok
test manager::tests::identity_shift_applies_on_every_hire_not_just_genesis ... ok
test manager::tests::hire_replacement_keeps_pool_closed ... ok
test manager::tests::identity_shift_moves_toward_manager_not_past_it ... ok
test manager::tests::manager_generation_is_deterministic ... ok
test manager::tests::identity_shift_preserves_the_sum_invariant ... ok
test manager::tests::should_fire_false_before_grace_period_fills ... ok
test manager::tests::should_fire_false_for_matching_or_exceeding_expectation ... ok
test manager::tests::should_fire_true_for_sustained_underperformance ... ok
test names::tests::affix_arrays_non_empty_and_contain_empty_option ... ok
test names::tests::affixes_carry_only_single_spaces ... ok
test names::tests::country_names_non_empty_and_unique ... ok
test names::tests::every_country_has_enough_combos ... ok
test names::tests::no_empty_stems_and_no_stem_whitespace ... ok
test names::tests::stems_unique_within_country ... ok
test manager::tests::manager_genesis_pool_is_closed ... ok
test domestic_cup::tests::bye_recipient_is_uniformly_random_not_tier_biased ... ok
test national_tournament::tests::national_streams_independent_of_continental_and_domestic_cup ... ok
test national_tournament::tests::qualifying_group_partition_is_deterministic_per_seed ... ok
test national_tournament::tests::qualifying_round_robin_completes_in_five_rounds_with_one_bye_per_round ... ok
test history::tests::history_is_deterministic ... ok
test national_tournament::tests::national_team_strength_is_bounded_and_deterministic ... ok
test national_tournament::tests::tournament_knockout_is_single_leg_not_two_legged ... ok
test batch_tick::tests::one_champion_per_division_per_season ... ok
test national_tournament::tests::world_cup_and_continental_championship_never_land_in_the_same_season ... ok
test population::tests::anchor_branch_unchanged_when_no_outlier ... ok
test batch_tick::tests::batch_tick_returns_one_result_per_division ... ok
test national_tournament::tests::top_two_per_qualifying_group_advance ... ok
test population::tests::background_rederive_is_deterministic ... ok
test batch_tick::tests::match_points_sum_matches_table_points ... ok
test population::tests::genesis_headcount_matches_sum_of_squad_sizes ... ok
test population::tests::genesis_is_full_and_columnar ... ok
test national_tournament::tests::tournament_group_stage_produces_correct_advancers ... ok
test population::tests::lazy_promote_never_resurrects_retired ... ok
test population::tests::live_strength_changes_as_roster_ages ... ok
test population::tests::live_strength_excludes_retired_players ... ok
test population::tests::live_strength_matches_live_strength_from_squad ... ok
test population::tests::outlier_rate_is_roughly_two_percent ... ok
test population::tests::outlier_roll_breaks_the_weak_club_ceiling ... ok
test population::tests::promote_passes_club_tactical_identity ... ok
test population::tests::promoted_player_respects_talent_ceiling ... ok
test population::tests::genesis_is_deterministic ... ok
test population::tests::background_current_never_exceeds_potential ... ok
test national_tournament::tests::tournament_produces_exactly_one_champion ... ok
test promotion::tests::apply_for_nation_only_touches_that_nation ... ok
test national_tournament::tests::national_tournament_cycle_is_deterministic_per_seed ... ok
test promotion::tests::effective_and_overlay_membership_round_trip ... ok
test population::tests::intake_player_age_is_correct_mid_career ... ok
test population::tests::youth_intake_respects_ceiling ... ok
test population::tests::youth_intake_uses_shared_outlier_formula ... ok
test batch_tick::tests::career_totals_are_monotonic_across_seasons ... ok
test promotion::tests::full_bl3_loop_fires_a_manager_wins_a_contested_auction_and_gem_hunts_an_outlier ... ok
test population::tests::fingerprint_changes_after_intake_but_is_still_deterministic ... ok
test promotion::tests::sim_league_season_is_deterministic_and_complete ... ok
test population::tests::youth_intake_adds_players_deterministically ... ok
test promotion::tests::idempotent_view_does_not_double_apply ... ok
test promotion::tests::total_system_budget_change_equals_total_income_minus_total_wages ... ok
test promotion::tests::promotion_and_relegation_are_symmetric_counts ... ok
test promotion::tests::manager_firing_reflects_the_full_season_not_just_one_window ... ok
test scouting::tests::candidates_by_position_is_deterministic_and_sorted ... ok
test scouting::tests::gem_hunt_ignores_position_gaps ... ok
test scouting::tests::gem_hunt_prefers_outlier_style_prospects ... ok
test scouting::tests::gem_hunt_score_zero_past_max_age ... ok
test scouting::tests::target_search_never_returns_own_players_or_downgrades ... ok
test scouting::tests::target_search_respects_lane_cap ... ok
test scouting::tests::weakest_position_finds_the_real_gap ... ok
test transfers::tests::auction_is_deterministic_per_seed ... ok
test transfers::tests::auction_result_is_order_independent ... ok
test transfers::tests::budget_conservation_across_a_transfer ... ok
test transfers::tests::contested_target_pays_strictly_more_than_valuation ... ok
test transfers::tests::losing_bidders_budget_unaffected ... ok
test transfers::tests::negative_budget_club_never_bids ... ok
test transfers::tests::uncontested_target_pays_exactly_valuation ... ok
test world::tests::club_league_lookup_is_consistent ... ok
test world::tests::club_names_deterministic_per_seed ... ok
test world::tests::club_names_differ_across_seeds ... ok
test world::tests::club_names_unique_within_nation_and_diverse_within_league ... ok
test world::tests::club_naming_is_nation_flavored ... ok
test world::tests::genesis_seeds_two_windows_of_income ... ok
test world::tests::nation_names_are_distinct ... ok
test world::tests::nations_are_the_real_country_table ... ok
test world::tests::squad_size_always_in_band ... ok
test world::tests::squad_size_correlates_with_strength ... ok
test world::tests::world_deterministic_per_seed ... ok
test world::tests::world_differs_across_seeds ... ok
test world::tests::world_matches_agreed_shape ... ok
test promotion::tests::full_season_tick_is_deterministic ... ok
test promotion::tests::top_tier_never_relegated_from_above_bottom_tier_never_promoted_from_below ... ok
test rival::tests::a_named_rival_has_a_real_career ... ok
test promotion::tests::league_sizes_stay_uniform_after_transitions ... ok
test rival::tests::both_outcomes_are_reachable ... ok
test rival::tests::crystallisation_is_deterministic ... ok
test promotion::tests::replay_is_deterministic ... ok

test result: ok. 139 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 10.59s

     Running tests/fixture_mirror_check.rs (target/debug/deps/fixture_mirror_check-e15554e1e184db93)

running 2 tests
test current_round_never_resolves_to_a_break_week ... ok
test every_pair_mirrors_home_away_across_seeds ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running tests/golden_world.rs (target/debug/deps/golden_world-1795370dfa0874ec)

running 10 tests
test golden_team_match_seed_42 ... ok
test each_round_has_correct_match_count ... ok
test different_seasons_give_different_fixtures ... ok
test each_club_plays_full_season_games ... ok
test fixture_list_is_deterministic ... ok
test each_club_plays_exactly_once_per_round ... ok
test world_has_correct_size ... ok
test golden_fixture_count ... ok
test five_headless_seasons_no_panic ... ok
test twenty_seasons_full_career_no_panic ... ok

test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s

     Running tests/spec_phase9_genesis.rs (target/debug/deps/spec_phase9_genesis-19ca227d16f710f2)

running 5 tests
test genesis_headcount_is_fixed ... ok
test history_fingerprint_is_stable ... ok
test genesis_fingerprint_is_stable ... ok
test batch_tick_world_fingerprint_is_stable ... ok
test rival_verdict_pattern_is_stable ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 35.41s

   Doc-tests goat_bridge

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_calendar

running 1 test
test crates/goat-calendar/src/rng_stream.rs - rng_stream (line 8) ... ignored

test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_core

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_fixed

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_match

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_meta

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_rng

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_save

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_training

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_traits

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_web

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

   Doc-tests goat_world

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

=== EXIT: 0 ===
```
