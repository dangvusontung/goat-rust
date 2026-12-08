# GOAT 11v11 paired evaluation

Each fixture uses 5000 independent seeds. Each seed plays twice with sides exchanged. A seed enters W/D/L only if both matches finish. W/D/L is from the perspective of team A. Percentile intervals resample whole seed pairs with 4,000 deterministic bootstrap replicates.

| Fixture | Abandoned matches | W/D/L | A win 95% CI | Draw 95% CI | B win 95% CI | Blue minus Red win rate, 95% CI |
|---|---|---|---|---|---|---|
| deep_counter | 0 | 8978/506/516 | 89.20% to 90.38% | 4.64% to 5.49% | 4.74% to 5.59% | 1.60% to 3.48% |
| deep_press | 1 | 3625/1738/4635 | 35.32% to 37.20% | 16.63% to 18.16% | 45.36% to 47.36% | -0.05% to 3.48% |
| default75_60 | 0 | 8936/516/548 | 88.77% to 89.96% | 4.75% to 5.60% | 5.03% to 5.94% | 1.21% to 3.16% |
| equal75 | 0 | 4303/1376/4321 | 42.08% to 44.01% | 13.09% to 14.45% | 42.22% to 44.20% | 2.57% to 6.23% |
| high_counter | 9 | 9829/101/52 | 98.22% to 98.71% | 0.81% to 1.22% | 0.39% to 0.67% | -0.31% to 0.38% |
| high_press | 12 | 7305/1502/1169 | 72.35% to 74.12% | 14.37% to 15.76% | 11.09% to 12.37% | -1.96% to 0.66% |
| strongStrong | 8 | 4320/1346/4318 | 42.31% to 44.23% | 12.82% to 14.17% | 42.28% to 44.22% | 1.72% to 5.44% |
| strongWeak | 2 | 9996/0/0 | 100.00% to 100.00% | 0.00% to 0.00% | 0.00% to 0.00% | 0.00% to 0.00% |

## Tactical comparisons

Changes are mid-block with counter outlet minus high press for team B, paired by seed and side. PPM awards 3/1/0. Shots are deliberate attempts.

| Opposing line | Δ points/match (95% CI) | Δ shots for (95% CI) | Δ shots against (95% CI) | Δ escapes (95% CI) | Δ behind-line chances (95% CI) |
|---|---|---|---|---|---|
| high | -0.477 (-0.496 to -0.457) | -1.093 (-1.173 to -1.011) | 20.744 (20.589 to 20.905) | -4.142 (-4.453 to -3.830) | -0.199 (-0.239 to -0.157) |
| deep | -1.359 (-1.390 to -1.329) | -1.594 (-1.736 to -1.454) | 19.438 (19.292 to 19.584) | -10.145 (-10.424 to -9.865) | -0.011 (-0.028 to 0.005) |

## Action log size on the host

For 75/60, median 2481848 bytes, p95 2529328 bytes and 94372409 bytes for the first 38 matches in seed/side order. These are encoded action records on the host. Identity tables, report envelopes, filesystem allocation and on-device memory are outside this measurement. Bulk evaluation wrote CSV only.

## Acceptance gates

The 75/60 favourite won 89.36% and the underdog won 5.48%. The underdog interval passes the proposed 3–12% band. The equal-strength kit difference interval misses the ±3 percentage point gate.

## Match characteristics

Per completed match, team A / team B. Shot distance and nearest defender are shot-weighted means in metres. Escapes require a regained possession followed within five seconds by a completed pass advancing at least ten metres. Behind-line chances require a shot within ten seconds of a completed pass received beyond the release-time defensive line.

| Fixture | Goals | Shots | On target | Corners | Completed passes | Regains | Counter goals | Yellow | Red | Shot distance | Nearest defender |
|---|---|---|---|---|---|---|---|---|---|---|---|
| deep_counter | 6.90 / 2.50 | 32.60 / 18.28 | 14.79 / 6.66 | 3.92 / 2.23 | 739.24 / 652.35 | 338.45 / 315.00 | 2.92 / 0.92 | 2.64 / 1.99 | 0.38 / 0.20 | 11.46 / 11.96 | 2.85 / 2.86 |
| deep_press | 2.55 / 2.88 | 13.16 / 19.87 | 5.08 / 7.35 | 1.48 / 2.38 | 870.57 / 622.63 | 341.17 / 328.69 | 0.91 / 1.37 | 2.56 / 2.86 | 0.36 / 0.42 | 15.82 / 12.03 | 2.40 / 2.73 |
| default75_60 | 6.39 / 2.20 | 29.70 / 14.42 | 13.29 / 5.32 | 3.52 / 1.83 | 777.37 / 642.25 | 354.95 / 325.87 | 2.54 / 0.87 | 2.85 / 2.57 | 0.43 / 0.34 | 12.26 / 13.17 | 2.67 / 2.49 |
| equal75 | 4.20 / 4.24 | 22.44 / 22.48 | 9.90 / 9.93 | 3.06 / 3.09 | 721.70 / 721.84 | 343.41 / 343.48 | 1.68 / 1.70 | 2.97 / 2.95 | 0.44 / 0.43 | 12.31 / 12.30 | 2.58 / 2.58 |
| high_counter | 7.57 / 0.97 | 35.49 / 6.58 | 16.19 / 2.03 | 4.26 / 0.74 | 743.27 / 715.56 | 370.38 / 325.99 | 3.64 / 0.38 | 3.53 / 2.33 | 0.59 / 0.29 | 11.64 / 16.34 | 2.85 / 2.05 |
| high_press | 2.87 / 1.12 | 14.74 / 7.67 | 5.75 / 2.39 | 1.62 / 0.84 | 847.22 / 703.12 | 372.75 / 333.74 | 1.21 / 0.53 | 3.50 / 3.08 | 0.59 / 0.50 | 15.79 / 16.07 | 2.39 / 2.08 |
| strongStrong | 4.10 / 4.09 | 21.58 / 21.65 | 10.30 / 10.29 | 3.23 / 3.21 | 726.75 / 726.84 | 343.56 / 343.68 | 1.78 / 1.78 | 3.38 / 3.36 | 0.56 / 0.56 | 12.69 / 12.71 | 2.57 / 2.56 |
| strongWeak | 12.17 / 0.43 | 43.51 / 4.19 | 21.98 / 1.13 | 4.98 / 0.54 | 829.55 / 520.79 | 372.89 / 261.66 | 5.34 / 0.16 | 3.45 / 1.87 | 0.73 / 0.19 | 13.19 / 13.45 | 2.81 / 2.34 |

For the 85/35 stress fixture, no completed pair contained an underdog victory. The percentile bootstrap therefore gives a degenerate interval. The one-sided exact 95% upper bound for an independent pair to contain at least one such win is 0.06%. This also bounds the per-match win probability in completed pairs.
