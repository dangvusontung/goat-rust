# GOAT 11v11 match simulation: technical design

**Proposed design for the mobile 2D pitch, 7 December 2026.** Acceptance thresholds in this document are targets to validate once the simulator is running. The user controls one footballer and can hold position, make a run, call for support or play the ball. Each choice should change the options available to other players during the same passage of play. Stronger teams should win more often over many matches. A weaker team can win an individual match by creating favourable situations and converting a few chances.

## 1. Integration with the existing match engine

The starting point is `crates/goat-match/src/pitch2d.rs`. The current `Match` runs at five ticks per second with 22 player slots. A `Frame` contains the positions of the players and ball. A `Batch` groups frames, events and a pending decision. The existing `players`, `step`, `fly`, `decision` and `apply` methods handle movement, ball flight and interactive choices. The engine already supports unlimited training, a wide-channel drill, player facing, passes to a selected point and seeded play. Its `Restart` type has five variants. Half-time and full-time currently occur at fixed ticks. The career Match tab has a separate lifecycle.

Rust owns match state, events and referee decisions. Flutter renders and interpolates frames and submits choices through `pitch_request`. Preserve the existing seeded session start, point query, pick, undo and session ID/tick checks for existing clients. A new protocol version should expose the period clock, reason for a stoppage, team awarded the restart, simulation tick and last tick in the batch. The client reads match time from the core so it can display added time. Reject stale or invalid commands before mutating state. Playback speed affects presentation only. Undo restores player memories, random generator state, referee state and the pending decision.

## 2. State and update order

| Entity | State to retain |
|---|---|
| Match | Engine, rules and tuning versions, seed, pitch dimensions in metres, attacking direction per half, tick, period, match clock, added time, score, eligible players, substitutions and discipline. |
| Ball | Centre and velocity in three dimensions, radius, spin where applicable, and whether the ball is loose, controlled or in flight. Record the player, contact point, contact type and time within the tick for the last touch. Track established possession separately. |
| Player | Stable ID, position, velocity, body and head orientation, turning rate, foot used, attributes, workload, remaining stamina, current intention, conditions for ending it and latest observation of each relevant player or object. |
| Team | Formation and responsibilities by phase, width, depth, pressing direction, players protecting space behind the ball and risk appetite given the clock and score. Record who holds each responsibility and when a handover was last signalled. |
| Referee | Ball in or out of play, offside snapshot, foul pending advantage, restart decision and taker, second-touch restrictions and pending cards. |
| Replay | Initial line-ups and attributes, tactics, seed, versions, inputs by tick, checkpoints and ordered events. Derive rendered positions from the simulation. |

Interactive and fully autonomous matches use the same 0.2-second step.

1. Read a common start-of-step snapshot and update perceptions and intentions.
2. Accept valid user input and resolve team responsibilities.
3. Integrate movement and resolve contacts in chronological order within the step.
4. Apply the laws in that order. A whistle ends live play at its timestamp.
5. Commit the resulting state together and emit a frame.

For fast ball movement, sweep the ball against players, lines and the goal frame, or subdivide the step according to distance travelled. Recompute the remaining trajectory after a deflection. Resolve simultaneous challenges with a symmetric, reproducible tie-break. Swapping kits and sides must expose any advantage caused by player array order.

## 3. Coordinating 22 players with limited information

Team tactics determine which space a side will concede. Forcing play wide leaves more room on the far side. Sending both full-backs forward adds attacking options and leaves fewer players behind the ball. In possession, the front line stretches the defence, midfield offers passing angles at different depths, and the back line offers a return pass and protects against a turnover. Out of possession, the forwards steer the next pass, midfield screens receivers between the lines, and the defence protects the space behind it. The goalkeeper offers an outlet and adjusts angle and depth according to pressure on the passer and who could reach a through ball first.

On a new cue, each player considers feasible actions such as holding position, pressing, covering, tracking a runner, offering a short pass, moving wide or running beyond a line. A player remembers the last observed position and velocity of each relevant opponent. Uncertainty grows as that observation ages. A shoulder check updates the field of view before receiving. Players share the team plan and can perceive nearby movement or hear a delayed call. They estimate the position of opponents they have lost sight of.

**Action selection.** Score each option on a common scale. Reward arriving in time to affect the next touch, opening or closing a valuable passing lane, and fulfilling the current assignment. Deduct the danger of space vacated, physical effort and cost of changing intention. Arrival time includes reaction, turning, acceleration and travel. For a pass, compare the defender’s arrival time with the ball’s arrival time at several points along its path. Two players at the same distance may have different interception opportunities because they are running in different directions. Keep an assignment until a new option clears a switching margin or the assignment ceases to apply. A pass, heavy touch, beaten teammate or lost runner can trigger reassessment.

The first defender needs a viable approach angle and enough cover behind the press. The covering defender takes away the most dangerous remaining outlet. A third player tracks a runner or fills the space the covering defender has left. Two defenders may press near the touchline when the space behind them is protected. Attackers consider who offers short support, who draws a defender and who can use the resulting gap. Holding position is a valid contribution. When the user steps out, teammates can cover only if they see the movement and can arrive in time. Opponents can exploit the space that opens elsewhere.

**Turnovers.** A loose ball creates a contested phase. The player who can arrive first challenges, the next player screens the outlet, and far-side players prepare a recovery or attacking run. Once possession is established, the winning side weighs the forward pass against pressure on the receiver. The losing side counterpresses when it can block the first outlet and protect the space behind the press. Otherwise the nearest defender delays play while teammates recover centrally. A change of possession preserves every player’s velocity.

## 4. Ball execution, attributes and upsets

A pass, low cross or shot gives the ball an initial speed, direction, height and contact error. The resulting flight may reach a receiver, meet an interceptor, hit the post, go wide or cross the goal line. The goalkeeper chooses whether to hold position, claim or parry based on sight, reach and arrival time. A tackle depends on approach angle, leg reach, timing and dangerous contact. A player who touches the ball can still commit a dangerous challenge. Repeated sprints reduce the capacity for further efforts, with recovery at lower intensity. A declared coaching policy can adjust risk in response to the score, time remaining, cards and fatigue.

| Attributes | Local effect | Visible consequence |
|---|---|---|
| Vision, Reactions, AttPositioning | Recognising a lane and timing a run | The No. 8 waits or breaks as the passer opens their body. |
| Acceleration, SprintSpeed, Stamina | Arrival time and ability to make repeated recovery runs | A fast defender still pays for an initial step in the wrong direction. |
| Marking, Interceptions, StandingTackle | Cover angle, anticipation and challenge timing | Closing the inside lane can force a sideways pass. |
| ShortPassing, Crossing, Finishing, BallControl | Dispersion in direction and force, and first-touch quality | A clear chance can be missed. A mishit ball remains live while it stays on the pitch. |

### How a weaker team can win

The stronger side pushes its full-backs up to sustain pressure. The weaker side keeps its midfield and defence close together. Its holding midfielder screens the cutback while a far-side runner waits on the centre-back’s outside shoulder. A heavy touch gives the midfielder an interception. The first pass beats the advanced full-back. A finish into the corner puts the weaker side 1–0 ahead. The stronger side can still create several chances and miss or draw saves. The same plan can fail if the weaker side drops so deep that its outlet becomes isolated.

Sample execution error per action, conditioned on skill, body position, pressure, ball speed and fatigue. Calibrate dispersion against observed passing and shooting errors. Key reproducible random draws by seed, purpose and event, for example a player’s shot number. Rendering, pausing and inspecting options must leave those draws untouched. Log the expected action, sampled error and physical outcome for replay analysis. The engine must exclude preselected winners, per-seed win quotas, hidden boosts for trailing teams and scoring multipliers based on an underdog label. Skill affects the distribution of outcomes across many actions.

## 5. Refereeing and match lifecycle

Target the 2026/27 IFAB Laws of the Game with competition rules declared before kick-off. The first version covers league matches with two 45-minute halves, added time, a change of ends and draws at full-time. Track presentation time, simulated match time and time lost separately. Time spent reading a decision on the phone contributes no added time. Configure the bench, substitution limit and permitted substitution opportunities. Remove sent-off players from active play and check that each team still has enough players to continue. Extra time, penalty shoot-outs and VAR are later competition-specific extensions. [IFAB Law 7](https://www.theifab.com/laws/latest/the-duration-of-the-match/)

| Event | Decision and retained state |
|---|---|
| Ball crosses a boundary | Test the whole ball, crossing point and height against the lines, posts and crossbar. A valid goal awards a kick-off to the conceding side. Across a touchline, award a throw-in at the exit point to the opponents of the last player to touch it. Across a goal line outside the goal, use the last touch to award a corner or goal kick. |
| Offside | At a teammate’s play or touch, record attackers in the opposing half whose eligible body parts are nearer the goal line than both the ball and the second-last opponent. Use the first point of contact, except that a goalkeeper’s throw uses the release. Penalise subsequent involvement through playing the ball, interfering with an opponent or gaining an advantage as defined by the law. Distinguish deliberate play by an opponent from a deflection or deliberate save. Apply the direct-receipt exceptions for throw-ins, corners and goal kicks. Award an indirect free kick where the offence occurred, subject to positional exceptions. |
| Fouls and advantage | Record the offence, participants, location, severity and whether the ball was in play. A defending player’s direct-free-kick offence inside their own penalty area can result in a penalty. Apply the relevant conditions for indirect offences, handball, dangerous play and cards. When allowing advantage, retain the original foul for the next few seconds, return to it if the expected advantage fails to materialise, and administer discipline at the appropriate time. |
| Restarts | Store the type, team, location, taker, player-position requirements, required signal and condition for the ball to become live. Cover direct and indirect free kicks, penalties, throw-ins, corners, goal kicks, kick-offs and dropped balls. Enforce distances and the applicable conditions for the ball to be in play: a kick that clearly moves it, a throw that enters the field, or a dropped ball that touches the ground. Retain second-touch and direct-scoring restrictions by restart type. Misconduct during a stoppage may warrant a card while the original reason for the restart stands. |

Dedicated law fixtures should cover excessive goalkeeper handling time, an incorrectly taken throw-in, a quick free kick before opponents retreat, penalty-area encroachment and holding that starts outside the area and continues inside. Pin the law edition before recording reference replays. [IFAB Law 11](https://www.theifab.com/laws/latest/offside/) · [Law 12](https://www.theifab.com/laws/latest/fouls-and-misconduct/) · [Law 13](https://www.theifab.com/laws/latest/free-kicks/)

At a stoppage, attackers assign a taker, short option, near- and far-post runs, a player for the second ball and cover against a counterattack. Defenders mark players or zones, form a wall where appropriate, protect the goal and keep an outlet. Permit a legal quick restart while players are recovering. When the ball becomes live, resume ordinary movement from each player’s actual position and velocity.

## 6. Replay test for the effect of a user decision

Fix the seed and starting positions. Blue’s centre-back passes to the No. 6. The No. 8 moves behind the pressing midfielder, receives the forward pass and takes a heavy touch.

- **Branch A — hold.** The No. 6 stays behind the ball and screens the pass into Red’s striker. The No. 8 counterpresses. With the central outlet closed, Red has to look sideways.
- **Branch B — run beyond the ball.** The No. 6 runs past the No. 8. Red’s striker can receive centrally. Blue’s centre-back must decide whether to stay deep or step out.

Measure the passing angle, the opponent’s time to the interception point and the space behind the centre-back. Both branches may finish 0–0. Their consequences should be visible before a shot occurs. In a phone playtest, pause just before the heavy touch, ask who must cover and which lane will open, then replay the sequence from each side.

## 7. Measuring realism and underdog win rates

**Proposed fixtures.** Field two complete, position-matched elevens at a neutral venue with equal initial fitness. Use target attribute levels of 75 and 60 out of 99 while preserving role-specific skill profiles. Include a balanced 75–75 control, the existing `strongWeak` stress case with base levels of 85/35, and `strongStrong`. GOAT attribute points have no established Elo conversion. For the 75–60 fixture with default tactics, the proposed product target is a **3–12% underdog win rate at full-time**, with the stronger side winning more often. Count draws separately. This range requires design approval and empirical calibration. For 85–35, report a separate confidence interval and investigate runs in which the weaker team creates no chances.

**Experiment.** Freeze the engine, tuning, line-ups and evaluation seeds before running. Use separate seeds for tuning. Run 5,000 independent seeds per fixture, playing each seed twice with kits and sides swapped and roles and attacking directions matched. Report wins, draws and losses by team identity, chances, shot locations, pressure, turnovers, set pieces, cards and counterattack goals. Compute 95% confidence intervals by bootstrapping seed clusters so each pair of swapped matches stays together. For 75–60, require the entire underdog-win interval to fall inside the approved range. For equal teams, require the interval for the difference in win rates between kits to lie within ±3 percentage points. Increase the sample when uncertainty prevents a decision. Retain all results and the seeds that expose failures.

**Separate tactical effects from execution variance.** Against the same high defensive line and on paired seeds, change only the weaker side’s plan between a high press and a mid-block with a counterattacking outlet. Compare successful escapes, chances behind the line, chances conceded and points per match (3/1/0). Evidence for the tactical hypothesis requires the intermediate measures to move in the predicted direction and the confidence interval for the points gain to lie above zero. Repeat against a side that keeps cover behind the ball to test whether the effect depends on the opponent. To isolate luck, restore a checkpoint before the same shot and vary only its execution-error sample in the analysis run. Trajectories must match up to the shot and may then diverge. Review wins and losses. If implausible goalkeeper errors account for every upset, revise the execution model even when the aggregate win rate meets its target.

**Reference data.** The IDSSE dataset contains tracking and events for seven real matches. Use it to compare block movement, team width and depth, time from a turnover to the opponent’s forward pass, and distributions of shot distance and pressure. Split evaluation data by whole match. Calibrating upset rates across strength gaps requires a larger results history with strength estimates available before kick-off. Stratify by strength gap, home advantage and competition format, and compare draw rates as well. [Bassek et al., Scientific Data](https://doi.org/10.1038/s41597-025-04505-y)

## 8. Delivery milestones and acceptance criteria

| Milestone | Evidence required |
|---|---|
| Ball and laws | Test a goalkeeper touch before the ball crosses the line, shots over the bar, a ball still overlapping the line, rebounds into play, offside and its exceptions, fouls before and after the ball goes out, restart placement and second touches. A single incident can increment the score at most once and produce at most one stoppage. |
| Wide 3v2 and central transitions | Replay the same seed from both sides. Check pressing time, cover, short passing options, runs into gaps, low crosses and space behind the press. Add the No. 6 scenario from section 6 and inspect the reactions of both teams to the turnover. |
| Autonomous and interactive 90-minute matches | Verify both halves, change of ends, added time, kick-offs after goals, dismissals, substitutions and deterministic termination. Event order must survive changes in playback speed and batch size. Undo followed by the same choice must reproduce the state hash. Run regression checks for open training, the existing match mode and the Flutter bridge. |
| Calibration and mobile delivery | Meet the criteria in section 7. Review outlier replays and test tactical readability on a phone. On Android arm64, measure p95 tick time, input-to-first-frame latency, peak memory and dropped frames. The proposed latency target is 100 ms at p95 from a pick to its first frame on a named reference device. |

A regulation match takes 27,000 steps before added time, or about 594,000 player updates. The 46 coordinate values per frame alone consume nearly 5 MB per match as 32-bit floats, before headings, events and JSON overhead. For the new client, cap each batch at a proposed 50 frames and prefetch according to playback speed. Run Monte Carlo fixtures headless and retain detailed traces for selected seeds. Limit CPU spikes by reassessing intentions on relevant cues while preserving the time resolution needed for ball contacts and referee decisions. When rollback or a platform change causes replay divergence, locate the first differing event, then inspect contact ordering, state quantisation at commit and random draw keys. A future off-ball movement model can be evaluated against this rule-based baseline using the same acceptance criteria.

## 9. Match Statistics and Match Events

At full-time, every 11v11 match played or simulated by the user produces a saved report with two views. **Match Statistics** compares the two teams. **Match Events** lets the user read the passage that produced a statistic, including attempts that failed. Both use the final replay revision. Training sessions and bulk calibration runs save detailed history only on explicit request.

### Match Statistics

Rust calculates both team columns from the ordered event stream. The event names below describe the proposed contract. Flutter formats the returned values. Incidents overturned by a referee ruling retain their timeline explanation; the report applies the ruling before counting official statistics.

| Displayed row | Core event and counting rule |
|---|---|
| Final score | Count each valid GoalAwarded once for the credited team, including an own goal for the opposition. |
| Shots | Count one ShotTaken per deliberate attempt, including penalties, blocked shots and misses. A deliberate follow-up after a rebound starts a new shot ID. |
| Shots on target | Read ShotResolved for the same ID. Count an attacking goal, a saved goal-bound shot, or a goal-bound shot stopped by the last defender on the goal line. A direct woodwork hit that stays out counts only as an attempt. An own goal alone adds no attacking attempt. |
| Possession | Sum live time between timestamped changes of possession. Credit an uninterrupted teammate pass to the passing side. Exclude dead time and contested loose-ball intervals. Divide each side’s credited time by total credited time; show a dash if the denominator is zero. |
| Passes completed / attempted | Count PassPlayed for an intentional pass, cross or restart delivery aimed at a teammate. Resolve by pass ID. Controlled reception or a deliberate one-touch action by a teammate completes it; interception or exit leaves it incomplete. |
| Corners awarded | Count each distinct corner RestartAwarded, even if time expires before the kick. A retake refers to the original award. |
| Fouls committed | Count FoulConfirmed once against the offending team, including advantage. Recalling advantage, issuing a card or awarding a penalty can all refer to that foul. |
| Offsides | Count OffsideOffence when the referee penalises involvement. An offside-position snapshot alone contributes zero. |
| Yellow / red cards | Count player cautions and dismissals separately. A second caution followed by dismissal gives that player two yellows and one red over the match. |

### Action records and timeline

Allocate an action ID when the action begins. Persist ordered start, resolution and related incident events under the match ID and replay revision. Joining them yields one action with period, start/end tick and sub-tick order, team, actor, action type, outcome, start/end pitch location and control status after resolution. Include intended receiver, challenger, resulting controller, related action or ruling ID when applicable. A loose ball has an unknown next controller until someone establishes possession. Store run distance accumulated along the carry. Count a carry once from start to end, even if it spans batches. Close open actions at a stoppage or full-time with their observed outcome or an interruption reason.

**All Actions** shows passes, crosses, carries, feints, take-ons, tackles, interceptions and shots, alongside official incidents. **Highlights** selects goals, shot outcomes, penalty awards and kicks, cautions and dismissals, substitutions, kick-off, half-time, second-half kick-off and full-time. Display period and match clock, including added time such as 45+2′. Preserve event order for equal clock labels. A scoring shot produces one goal entry with scorer, scoreline, own-goal or penalty designation and an assist only when established. A penalty award and the subsequent kick remain separate. A second-yellow dismissal can occupy one line. Substitutions identify both players.

| Clock | Example action log |
|---|---|
| 23:14 | A passes to B through the centre. B controls the ball. |
| 23:16–23:18 | B carries the ball 7 m towards the penalty area. |
| 23:18 | B tries a step-over against C. C holds position; B retains the ball. |
| 23:20 | B attempts to beat C. C wins the tackle and takes possession. |
| 23:22 | C passes towards D. A intercepts before D receives. |

The failed step-over and failed take-on have different possession outcomes. The intercepted pass and interception share a link so the UI can describe both in one line while the core credits the correct players. Routine movement samples are unnecessary for this text history.

### Saving and replay reconciliation

Save the versioned compact event log, player/team identity information needed for historical display, and the final statistics together under one match ID. Commit them atomically and make retries idempotent. Checkpoints include the event cursor, pending actions and any open possession interval. Undo discards the abandoned suffix; the final report references only the committed branch. Rebuilding statistics from its incidents must reproduce every stored total, and each contribution must be traceable to an incident or interval.

Keep text history distinct from full spatial replay. Flutter can generate sentences after reload from typed fields. Measure on-device history growth separately from APK size and peak memory during play. Record median and p95 saved bytes per completed match with **All Actions** enabled and the storage required for 38 matches. The action count and encoded record size need measurement before setting a storage budget.

### Interactive V2 and saved matches, 17 December 2026

Half-time clears pending advantage before the second-half kick-off. A foul in the first half cannot change second-half possession.

A live V2 match returns the first restart frame at the end of a batch. The client can pause there for substitutions or continue immediately. Later countdown frames can appear in the following batch without opening another window. Replay also respects the tick of recorded commands inside a stoppage so that a substitution saved under the previous batching policy can still be applied.

Opening a V2 report now reconstructs the match and checks team totals and the ordered action stream as well as the replay digest. A mismatch rejects both loadReport and replayReport. Reports predating V2 remain available for display without replay verification. Saved files are not rewritten during these checks.

### Recovering a native V2 preview, 18 December 2026

The JSON entry point stays `pitch_request`. A V2 seed with `guarded: true` starts at turn 0. Keep the new session `id` from the seed tuple. Read `{id, sync: true}` for the current `turn`, `endTick` and stable `matchId`. Submit the displayed `id`, `tick` and `turn` with gameplay commands, bench and point queries and report saves. Each successful pick, continue, substitution or undo increments turn once. Reads, saves and rejected commands leave it unchanged. Undo can rewind the tick. A client without the flag keeps the original ID/tick checks.

For the career scenario, `snapshotPath` selects a frozen save even when another career is active. Missing or unreadable snapshots fail the seed. For a guarded preview created without a career, `defaultRoster: true` reproduces the generated lineup independently of the current career. These two inputs are mutually exclusive. Legacy `savePath` remains a fallback when there is no active career.

To recover, reissue the original seed and roster with `resumeMatchId` from the journal. This key is the pair of positive decimal numbers separated by a hyphen issued by Rust. Rebind commands to the new session ID. Check the expected tick and turn before each command. Replay only successful gameplay inputs, including undos. Preview results never advance the career. At full time, retry `saveReport` before removing the journal. An identical retry returns the stored report without replacement. Conflicting IDs fail unless the legacy replay checks below succeed. Writers and undo lock a persistent `.history.lock` file. Under the lock, check both archive formats before writing. Flush and sync the temporary file, rename it atomically in the same directory, then sync the directory on Unix. A subsequent save for the same ID removes an interrupted temporary file. Keep the lock file in place across launches.

New sessions request `portableMath:true` at seed time. Preserve that flag on resume and leave it absent for old journals. Only legacy GP02 reports without `initial.portable_math` can try the historical Android and Linux distance calculations after native replay fails. A cross-platform retry requires identical keys, kickoff, commands and all metadata. Each report must reproduce its own actions, details (including restart coordinates) and digest exactly in one complete replay. Return the original bytes on success. The digest checks simulation consistency and provides no authentication of the author.

`loadReport` accepts versions 1 and 2. V1 validates the two team totals and typed action list. Archives lacking display fields receive placeholder names and a half-time tick from the action stream, falling back to 13500. V1 auxiliary details are omitted. The stored file is unchanged. V2 also checks the lineup size and clock against replay. Unknown versions are rejected.

Android acquires the history lock with Bionic `flock(LOCK_EX)` and retries interrupted calls. Other platforms use `File::lock`. The open file holds the lock through publication and directory sync. Save errors identify the failed I/O step, including opening the lock file, acquiring the lock, writing, syncing and renaming.

## Unity friendly handoff · milestone 1, 19 December 2026

The Unity client can take over one possession in either of two default-roster friendlies. The bridge uses the existing `pitch_request` interface. Start with `momentFixture`, `guarded`, `portableMath`, `mobileRules`, `shortClock` and `defaultRoster` set to true, `training` false, `engineVersion` 2, `role` forward and `scenario` career. Choose seed 2 for tick 377 in the first half or seed 1 for tick 755 in the second. Both run from the initial state with automatic choices up to the decision. Regular sessions remain separate.

1. Include the current `id`, `tick` and `turn`. Send `beginMoment: true` after playing the final frame of the decision batch. An ineligible tick returns null. At the selected decision, the response includes a ticket, rules version, `clock240` within the half, direction, participants, positions and velocities in metres and seconds, ball centre height, score and the remaining players' 5 Hz tracks. Reopening a pending possession returns the same snapshot. Other choices wait for resolution.
2. Persist the ticket. Before submitting a result persist the complete `resolveMoment` object with its ticket. The object contains the integer `steps`, the three player poses with slots, a ball with `lastTouch`, a `shot` flag and an outcome. Supported outcomes are `goal`, `keeper`, `tackle`, `out`, `loose`, `carry` and `shoot`. Use `shoot` to pass an unlaunched shot back to the engine. Set `shot` for a flight already simulated in Unity.
3. The match validates the result on a copy. The ACK contains the absolute `endTick`, next turn, digest, score, `clock240`, contact frame, events and the batch for continuation. Advance using the ACK cursor and `continue: true`. A repeat of the same ticket and payload returns the original ACK. Conflicting results and invalidated branches are rejected. On process restart use `resumeMatchId`, replay the command journal and reopen the ticket before applying a saved result.
4. A normal live short-clock tick costs 1,440 units of 1/240 s. A possession contributes exactly its step count, across rounded-up groups of 48 steps. Maximum control is 1,440 steps, maximum including shot is 2,400. Camera motion has no cost. A v3 report carries inclusive `momentSpans` triples of first tick, last tick and actual steps. Replaying a report validates the result digest. Existing v2 reports retain the previous clock rules.

The 19 background tracks decelerate to rest over two seconds. Loose-ball return currently preserves horizontal velocity. Career handoffs, general opportunity selection and a live fourth participant remain outside this trial. See [the protocol test](../crates/goat-bridge/tests/pitch_moment_bridge.rs) and [the match implementation](../crates/goat-match/src/pitch2d/moment.rs).

### Frame interpolation at kickoff

A frame with `reset: true` signals a discontinuous placement. For kickoff it applies to the placement tick only, including the first frame of either half and the restart following a goal. The caption can still read “Giao bóng” during subsequent live ticks. Interpolate between those samples normally. The kickoff marker is transient and excluded from the checkpoint and report digest. Other restarts retain their existing placement signal.

### Kickoff pass

Set `kickoffBackPass: true` in the initial pitch request to play a ground pass before the carrier AI moves at kickoff. This applies to both halves and restarts after goals. The taker releases the ball from the centre spot toward a teammate 11 m back and 4 m to one side, relative to the attacking direction. The default outlet is No. 8, followed by No. 7, No. 6 and then an eligible outfield teammate. The simulation uses normal pass physics and records the pass and its outcome. Training and short demos ignore the option.

The match stores the activation tick in `kickoff_pass_from`. Ordinary matches start at tick 0. A seeded `momentFixture` keeps its original lead-in until the chosen handoff tick so its starting situation remains reproducible. Omitting the option preserves the previous behaviour and leaves the field out of serialized match state, including the initial state used for report replay.

## Unity off-ball taps in a live friendly · M2a

Start a separate default-roster match via `pitch_request`. Use a seed, `engineVersion` 2, `role` forward, `scenario` career, `training` false, and enable `liveTap`, `guarded`, `mobileRules`, `portableMath`, `shortClock`, `kickoffBackPass` and `defaultRoster`. Omit `momentFixture`, demos and save paths. The first batch contains the kickoff at tick 0. Store the match ID from sync for `resumeMatchId`. This mode leaves the existing decision-based and 3D fixtures unchanged.

Each subsequent request contains the latest `id`, `tick`, `turn` and `continue` set to true. Optionally include one `tap` object. An example of each type follows.

```json
{"type":"runTo","x":72.0,"y":20.0}
{"type":"press","id":17}
```

Coordinates use the fixed 105 × 68 m Rust pitch. The press ID comes from the visible frame's `tapState.ownerId`. The existing frame's `owner` is the roster slot. Check ownership before submission. A stale press must never switch to the next receiver. The last valid tap during interpolation from N to N+1 is sent at cursor N+1, effective from N+2. Rust advances one live sample per request and can group the goal pause through kickoff placement. Always use the returned `endTick` and `turn`. Simulation decisions use the existing automatic choice, falling back to the first option. Picks, undo, substitutions and 3D handoffs are unavailable in this mode.

- Each frame has `tapState` with status, team, ownerId, target, partner, x and y. Status is one of `idle`, `run`, `press`, `cover`, `arrived` or `cancelled`. An eligible presser gets priority within 0.45 s of the selected teammate's arrival estimate and aims 0.2–0.6 s ahead of the ball carrier. Otherwise No. 10 screens a passing lane. Movement, fatigue, challenges and discipline use the existing pitch logic.
- Malformed requests return an error. A well-formed but ineligible tap can return `tapAccepted` false while advancing play. Store only `acceptedTap` entries returned by the bridge. They carry tick, effectiveTick, seq, source and tap. Record the last returned cursor independently. No per-frame checkpoint or synthetic AI command is required.
- Restore a fresh live match at tick and turn 0 with the original seed and match ID. Send `restoreLive` containing the saved tick and the ordered commands array. The bridge validates replay before replacing the fresh state. A cursor inside a grouped stoppage is invalid. Full-time `saveReport` uses format 4 with the initial state and sparse manual commands. Format 2 and 3 retain their existing replay paths.
- Run `cargo test --offline -p goat-match` and `cargo test --offline -p goat-bridge --test 'pitch_*' --no-fail-fast`. The focused integration test is `crates/goat-bridge/tests/pitch_live_tap.rs`.

### Roster compatibility on main

Unity rebuilds friendly lineups from the seed when it restores a match. Reports v1–v4 use the original pitch names, potential ceiling and starting ratings for generated players. The pitch-specific entry points are `pitch_name_from_seed`, `Population::promote_for_pitch` and `generate_pitch_player`. A player supplied by a career snapshot keeps the saved attributes. Regular career generation still uses the current model for NPC potential and debut ratings. Changing the pitch roster rules requires a replay migration or a new protocol version.
