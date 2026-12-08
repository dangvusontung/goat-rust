# Verification notes

## Reproduction

Build the release example with `cargo build --release -p goat-bridge --example pitch_study`. Run `target/release/examples/pitch_study 5000 8388608 14 > acceptance.csv`. Scheduling changes the order of adjacent pairs in the CSV. The summary sorts by seed before bootstrapping. Run `node scripts/pitch-study-summary.mjs acceptance.csv 5000 8388608`. The eight fixtures share seeds for paired tactical comparisons. Each seed sets the simulation draws while player attributes, roles and team identities stay fixed across swaps. The 85/35 stress fixture has its own row. No acceptance seed was used to tune outcomes. Earlier development campaigns began at 2097152 and 4194304. The latter uncovered a passing-lane eligibility issue during code audit. The corrected build uses a fresh range starting at 8388608.

## Two 75/60 matches

Reproduce either match with `cargo run --release -p goat-bridge --example pitch_trace -- SEED 0`. The traces use the same frozen roster and default tactics. Actor numbers are zero-based historical identities.

- Seed 8388645. Team B won 5–4 despite taking 14 shots to A’s 24. B put six on target, claimed four opposing shots and parried two. Neither team had a dismissal. At tick 28619, B’s player 19 received from 17. Player 19 then passed to 20, who controlled at tick 28645 and scored on action 4304. The shot began at (93.82, 32.57) with the nearest defender 3.04 m away and its sampled destination at y=36.68 m inside the posts.
- Seed 8388609. Team B lost 2–6 despite A having a dismissal. A took 28 shots and B took ten. B put three on target. B’s final goal came after 20 passed to 19 and received the return. At tick 23934, 20 shot from (94.83, 32.21) with the nearest defender 2.27 m away. Action 3554 finished inside the right goal. This successful passage could not offset A’s greater shot volume.

## Held-out tracking comparison

Two whole German league matches from the IDSSE dataset (1. FC Köln against FC Bayern München in the Bundesliga and Fortuna Düsseldorf against F.C. Hansa Rostock in the 2. Bundesliga) were selected before computing the distributions. See [Bassek et al.](https://www.nature.com/articles/s41597-025-04505-y) and the [original files](https://doi.org/10.6084/m9.figshare.28196177.v1). Each JSON contains the sample size, mean, median and 95th percentile. Run the tracking script on the original position and event XML. Shape metrics use team observations with eleven eligible players. Regain-to-pass samples use a forward component greater than 10% of pass length. Simulated tracking uses two 75/75 games on seeds 7001 and 7002. These comparisons describe spatial and event distributions. Two matches cannot estimate upset frequency for position-matched 75/60 squads.

| Mean | Simulation | J03WMX | J03WOY |
|---|---:|---:|---:|
| Team width (m) | 44.94 | 40.02 | 39.55 |
| Team depth (m) | 64.09 | 53.05 | 52.24 |
| Centroid displacement (m/s) | 3.29 | 1.37 | 1.42 |
| Shot distance (m) | 12.07 | 14.10 | 19.38 |
| Nearest defender at shot (m) | 3.08 | 1.49 | 1.97 |
| Regain to forward pass (s) | 1.30 | 5.89 | 3.84 |

Simulated teams moved their centroids faster, regained and released the ball sooner, and gave shooters more space. Tracking event definitions, two-match sampling and roster mismatch limit the comparison. The release still needs independent results linked to pre-match strength.

## Host history storage

The 38 actual GP02 compressed report files consumed 15,865,557 bytes in total. Median by nearest rank was 418,883 bytes and p95 was 428,506 bytes. These are file lengths on the development host. The arm64 filesystem, timing and memory gates require a named phone.

## Target-device measurement

The Android shell examples `pitch_tick_time` and `pitch_storage` can be built from goat-bridge for aarch64-linux-android using the NDK clang linker. Push both to /data/local/tmp on the same named phone used for playback. Run the timing example on seeds 7070–7074 and run the storage example with a fresh writable directory. The storage example saves 38 matches using the same bridge as Flutter. Record the exact model, OS version, build mode, display refresh rate and available space.

In the pitch screen, the Flutter timeline event `GOAT pick to first frame` spans the user pick to the post-frame callback for the first newly simulated tick. Use rendered samples for the 100 ms p95 target. Record presentation or raster delays separately with a Flutter performance trace and Android frame statistics. Capture peak process memory throughout the same run. The development host cannot supply phone measurements.

## Known limits of the frozen model

The corrected build excludes dismissed players from passing-lane evaluation and chooses an eligible replacement for a dismissed goalkeeper, penalty taker or kick-off taker. A focused fixture puts the excluded player in the middle of the passing lane and then tests each replacement restart. A separate fixture fixes the shot and release-time offside flag and moves only the attacker's position relative to the keeper's sight line. The referee calls active interference when that player actually screens the approaching ball. This geometric approximation does not model human visual acuity.

The central training drill fixes its two opening passes and heavy touch. The change in outlet and centre-back cover is evidence for that exercise. The paired tactical study separately tests whether the predicted benefit generalises to autonomous matches. Physical phone acceptance and human readability require a device and playtest participants.
