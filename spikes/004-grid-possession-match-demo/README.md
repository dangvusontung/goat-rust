# Spike 004 — grid possession-chain match sim demo

## Verdict: PARTIAL

**Question:** Does the "discrete grid position + possession-chain stat-battles + commentary"
concept (designed in chat 2026-09-14 for a rebuilt goat-rust match engine, player's own
matches only) feel like watching a real match, enough to justify a multi-week rebuild?

**Evidence:** Standalone throwaway prototype (not wired to the real Rust/Flutter code —
plain JS so it runs both headless in Node and visually in a browser):
- `sim.js` — the engine: 22 hardcoded players (11v11, role-based stats with jitter,
  seeded RNG for determinism), possession resolved as a chain of build-up → chance
  creation → shot, each transition a real stat-battle between the two specific players
  involved (e.g. CM `pass` vs CM `tackle`; winger `dribble` vs fullback `tackle`;
  striker `finish` vs GK `gk`). Team A's ST is flagged `isYou` (+10 dribble/finish) to
  stand in for the player character.
- `headless-check.js` — runs a full match with no rendering, prints the commentary
  transcript + final score/possession/shots. Run: `node headless-check.js [seed] [shoot|challenge|pass]`.
- `index.html` — the actual visual: canvas pitch, 22 dots (blue/red by team, gold ring
  on "YOU"), lerped toward each player's current grid cell every animation frame so
  discrete data reads as smooth movement, plus a live commentary feed + score/stats
  panel. Open directly in a browser, click "Kick off".
- Every phase now recalculates the complete team shape around the ball. The two contest
  participants meet in the ball cell; the other 20 players shift from their role home
  toward the ball by one cell, producing visible support, compactness and pressing.

Sample transcript (seed 7, after fixing the bug below):
```
[0] Sông Lam FC build from the back — DM shrugs off DM in midfield.
[1] RW beats LB down the right — chance is on!
[2] RW shoots but it's blocked — scrappy defending from Thép Xanh United.
...
[8] GOAL!! 🧑 YOU beats GK — Sông Lam FC 1 - 0 Thép Xanh United!
...
[30] GOAL!! ST beats GK — Sông Lam FC 1 - 1 Thép Xanh United!
--- FINAL ---
Sông Lam FC 1 - 2 Thép Xanh United
Possession: 50% - 50%
Shots: 9 (3 on target) - 10 (4 on target)
```

**What worked:**
- The stat-battle chain reads as plausible football commentary out of the box — no
  hand-tuning needed to get lines like "RW beats LB down the right" or "DM cuts out
  CM's pass in midfield" to make sense.
- "YOU" involvement naturally surfaces only when the ball is in the player's zone
  (ST → chance creation / shot phases), matching the "personal camera" design goal
  from the chat discussion — didn't have to special-case this, it falls out of the
  role→phase mapping.
- Score-line formatting bug caught by actually running it (`node headless-check.js`):
  the GOAL commentary hardcoded the away team's name at the end regardless of which
  team scored, producing "Thép Xanh United 1 - 1 Thép Xanh United" when the away side
  leveled. Fixed in `sim.js` (canonical fixture-order name now used consistently).
- Perf is a non-issue: full 70-possession "match" resolves in well under a millisecond
  in Node. Confirms the earlier claim that this is cheap enough for mobile even before
  touching real fixed-point/Rust.

**What's unproven (needs Tùng's eyes, not mine):**
- I cannot see the animated canvas myself — only reviewed the render code and the
  data it drives. Whether the dot movement *actually looks* like a match (not
  jittery, not too sparse) is the one thing only opening `index.html` can answer.
- Off-ball movement is still a deliberately coarse tactical approximation: one-cell
  shifts toward the ball, without speed, acceleration, marking assignments or collision.
- Only 3 phases per possession and a flat 70-possession match length are placeholders
  — real pacing (how many possessions per "match", how long each lerp takes) needs
  tuning once someone's actually watching it.

**Recommendation:** Open `spikes/004-grid-possession-match-demo/index.html` in a
browser and click "Kick off" — that's the actual test. If the movement/pacing feels
right (or close with tuning), this validates the direction well enough to write a real
task doc for the Rust rebuild (grid engine + FFI + Flutter render layer). If it feels
flat or unconvincing, cheaper to find out now, from ~400 lines of throwaway JS, than
after weeks of Rust work.

## Files
- `sim.js` — engine (Node + browser compatible, no framework)
- `headless-check.js` — `node headless-check.js [seed] [shoot|challenge|pass]` for a full transcript. Defaults to `shoot` at every player decision.
- `position-log.js` — `node position-log.js [seed]` for the first 25 grid updates, including decision positions and shot resolution.
- `index.html` — visual demo, open directly, no build step / server needed
