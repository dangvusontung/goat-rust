# GOAT on Unity

Unity 6000.3.31f1 opens on the career menu. The existing Android package ID is com.goatlab.unityvision. The prototype and Flutter client use separate save directories. Starting a second career asks before replacing the automatic Unity slot. There is no automatic migration of Flutter data.

## Matching source for the M2a Android build

The Unity project and the Rust mobile core are two branches of the same repository. Place the core next to the Unity checkout in a directory named `goat-mobile-core`. Both `Career/Cargo.toml` and `Career/build.rs` read it by relative path. The tested core revision is `49ea775851ad5c1b8563c6446919cf6f24bc75d6` on `codex/goat-m2a-core`.

From the root of a fresh `codex/goat-m2a-unity` checkout, if the sibling directory does not already exist, run the following commands with the build prerequisites listed below.

```bash
git clone --branch codex/goat-m2a-core --single-branch "$(git remote get-url origin)" ../goat-mobile-core
git -C ../goat-mobile-core switch --detach 49ea775851ad5c1b8563c6446919cf6f24bc75d6
cd spikes/unity_vision
bash run.sh Test
bash run.sh Android
```

The scripts build the native plugins locally. The Android output is `Build/Vision.apk`.

## Live off-ball controls · M2a

Open **Thi đấu → Khoảnh khắc → Chạm sân** for a separate high-camera friendly with the built-in squads. Follow the gold ring around blue No. 10. The short clock runs at 30× during live play. Each half lasts about 90 seconds plus stoppages.

- Tap the grass once to run to the yellow target. A new tap redirects the player with the existing acceleration and fatigue. The last valid touch in each 200 ms interval wins.
- Tap the opposing ball carrier to press. A red ring follows that player until the ball leaves their feet. A white target marks a covering position when a teammate can get there sooner. The AI still chooses when to pass and the usual challenge rules decide whether anyone wins the ball.
- A short ripple marks the finger. Touches on the HUD, outside the pitch, at a restart or while No. 10 has the ball are ignored. The AI handles possession and takes over when a run ends. The two M1 shoulder-camera fixtures remain separate.
- **Menu** saves a checkpoint for **Tiếp tục chạm**. Starting **Chạm sân mới** replaces this friendly after confirmation. Unity also saves on pause and every 25 simulation ticks. A forced shutdown can lose roughly five seconds of play. The journal is `pitch-live-tap-v1.json`. At full time the verified v4 report appears in **Lịch sử trận**. Career and other friendly saves use separate paths.

Use `bash run.sh Test` for the combined Editor checks. Run `bash moment-preview.sh --live-tap` for a 16-second continuous Editor capture (`Build/GOAT-M2a.mp4`) and a five-second split-screen replay (`Build/GOAT-M2a-Pressing.mp4`). The first run is identical on both sides. The left view omits the pressing touch. Both use scripted screen taps via the normal touch handler, with the scoreboard and explanatory text added at encoding. Use `--live-tap --encode-only` to reuse existing frames. These commands use the Linux Editor plugin and do not install an APK.

## Playable moments · milestone 1

Open **Thi đấu → Khoảnh khắc** and choose **Hiệp một** (36:30) or **Hiệp hai** (72:42). Each button starts a separate seeded friendly with one handoff. Selecting a new fixture replaces the previous moment slot. **Tiếp tục pha** reopens it. The Unity client runs the high view, shoulder camera and return on one pitch. Flutter and Flame are on hold.

- Rust fast-forwards the default lineup to the last pass. When the gold-ringed player receives the ball, move the left stick, hold Sprint and swipe up to shoot. The first input starts the 1× clock after the camera drops, with up to 0.65 s to react. The player has six seconds to act, with up to four more for the flight.
- A score increase for either team triggers **GOAL!** for 1.35 seconds in the shoulder or tactical view. The camera continues its return on schedule. Opening a saved score or showing the same score again leaves the graphic hidden. The graphic renders in Unity, including the Editor capture. Rebuild it with `gdk-pixbuf-thumbnailer -s 1536 Art/Goal.svg Assets/Resources/Goal.png`.
- After a goal, the high view uses the existing stoppage to move the dots to Rust's kickoff formation when it is available in the same half. Rust flags only the placement tick as a kickoff reset. During play Unity interpolates the players and ball between 5 Hz samples, including the last and first samples of adjacent batches. Rebuild the Career plugin with the matching `goat-mobile-core` checkout to pick up the reset fix.
- New Unity friendlies request `kickoffBackPass` at the start of each half and after a goal. Rust plays a short diagonal ground pass from the centre spot into the kicking team's half. In the second-half preview the red No. 8 receives the ball at 73:09. The two seeded moments keep their original simulated lead-in and enable the pass from the handoff onward. Existing saves keep the kickoff behaviour recorded in their configuration.
- The same match resumes after the outcome. Use **Menu** to leave, or let the automatic simulation finish for a report under **Lịch sử trận**. The slot is `pitch-moment-v1.json` under the persistent data directory. An interruption during control restarts the possession. A prepared or confirmed result is replayed once. Other friendlies and career files are independent.
- **Scope.** This test uses a single attacking role, one centre-back, a keeper and movement forecasts for the remaining players. A nearby fourth player can trigger an early return. The two seeds are independent fixtures. Selection across arbitrary career matches and on-device frame budgets remain open.

Run from this directory with the sibling `goat-mobile-core` checkout. `bash run.sh Test` runs the existing suite and the two recovery scenarios. `bash run.sh MomentPreview` runs 10 control sequences per direction, including recovery through full time. `bash moment-preview.sh` renders two of these plays and encodes `Build/GOAT-Moments-M1.mp4` with FFmpeg and libass. The clip uses scripted touch input and a scoreboard drawn from the actual frame log. The Editor capture omits the phone controls and audio. To re-encode existing frames use `bash moment-preview.sh --encode-only`.

For device profiling enable the integer PlayerPrefs key `goat.moment.bridgeTiming` before starting a fixture. Look for `GOAT MomentBridge` in logs for native calls and journal timing, and `GOAT FPS` for view-specific frame times. See the [handoff design and test scope](../../docs/UNITY-MOMENTS-ADR.vi.md).

## Career and gameplay

- Create a player, choose a club, role, nationality and position. The dashboard links to attributes, training, calendar and interactive or simulated fixtures, table, legacy and national team. Offers and retirement are on the dashboard. Season settlement and rollover are in Match.
- The Unity client uses the same Rust career implementation as the local flutter-goat/app checkout. Keep goat-mobile-core beside goat-rust. Career/build.rs imports its four bridge modules and derives serialization for the Unity build. Career/src/lib.rs owns the UTF-8 command interface. Each returned pointer must be released once with goat_free. Game saves, reports and the pitch command journal are stored under Application.persistentDataPath. The standalone drill plugin still comes from ../vision_drill/drill.rs.
- The 11v11 board uses Rust positions and actions. Tap the pitch at a decision to request options for a location. The match supports pause, speed, assist, undo, substitutions at restarts and saving a report at full time. Resume replays the recorded commands against a roster snapshot. Training has a 90-second active clock. The short attacks, contract and tactics trials are separate from career fixtures.
### Poster UI and navigation

The three main menu tabs are **Sự nghiệp**, **Thi đấu** and **Tập luyện**. Tap GOAT on a 3D pitch to return. The screen uses the device safe area in landscape. Scroll long lists vertically. The player sheet has a two-sided card and direct tabs. Tap a team-mate at a decision on the 11v11 pitch, then tap the marker for a pass or drag it at least 14 logical units for a through ball when available. Reports group statistics, timeline and highlights. Training has a 90-second active clock. The central drill supports reversing the pitch.

- Create a player in three steps. Preferred foot stays in setup, matching the Flutter client. Choose a country or default to the first club. Filters cover continent, league and name.
- Continue uses the automatic career slot. A separate manual save can be made in the dashboard. Loading that slot asks before replacing current progress. The .match sidecar stores choices and a beat signature bound to the pre-match save. If the restored state differs, the app falls back to the state before kickoff. Flutter files remain separate.
- The five stages at season end cover the season summary, awards, legacy, contract negotiations and rollover.
- The 11v11 journal and report directory are independent from the career. The menu asks before replacing a resumable fixture. A report can be opened from history and verified by Rust simulation.
- Presentation follows reference A with a dedicated screen-print illustration, Barlow fonts, angular GOAT wordmark, halftone masks, petrol ink, cream, vermilion and gold. Game UI shares the same type and palette. The country atlas uses the original mobile nationality strings rendered with Noto Color Emoji. Source art lives in Art and runtime assets in Assets/Resources. Keep the atlas and the order in nationality_display.json in sync.

To rebuild the flag atlas on Linux with the Noto font and Pango installed, run from the Unity project directory:

```sh
mkdir -p Build
cc Art/flags.c -o Build/flags -l:libpangocairo-1.0.so.0 -l:libpango-1.0.so.0 -l:libcairo.so.2
node -e "Object.values(require('./Assets/Resources/nationality_display.json')).forEach(r=>console.log(r[1]))" | Build/flags
```

The Unity version uses native IMGUI and a landscape sidebar. It has its own presentation and storage layout. Screen-by-screen device parity and iOS builds still need verification.

## Art and builds

Art/Striker.blend contains the editable rig and Art/striker.py generates the mesh consumed by Assets/PosterPlayer.cs. Run `uv run --no-project --python 3.11 --with bpy==4.3.0 --with 'numpy<2' -- python Art/striker.py --blend` to regenerate both. The shooting model uses 10 bones with rigid weights, a custom two-tone shader and procedural poses. The 3v3 and keeper models retain their separate geometry. The editor test renders a model close-up into Assets/Resources/Cover.png. The menu and player card use Entrance.png with flag-free stands. Nationality icons are drawn separately.

On macOS with Xcode, Unity iOS Build Support and the aarch64-apple-ios Rust target, run `bash run.sh iOS` to export Build/iOS. Set UNITY_EDITOR if the editor is elsewhere. Select the signing team and provisioning profile in Xcode. This path has not been built on the Linux development host. The iOS target links both Rust modules in libcareer.a and uses __Internal. Linux and Android use separate shared libraries.

## Free shooting

The camera looks over the player’s shoulder. The bottom-left map opens near the target goal. Tap TOÀN SÂN beneath it to place the ball across the full 105 × 68 m pitch. Tap THU GỌN to restore the close view. Tap one of six dots for a preset aim. Tap the player card to cycle through three local profiles. These use the Finishing, Long Shots, Shot Power and Curve attributes from goat-core as a reference. An active Unity career adds the player’s four live attributes with neutral specialty. The specialty presets remain available. Accuracy blends from finishing to long shots over 14–23 m. Power scales top speed, curve scales sidespin, and the matching specialty boosts outside spin, inside spin or laces speed. The table gives baseline speeds. The outfield models use articulated knees and elbows. Holding the boot winds up the shooting leg, then the torso turns through the strike.

Shooting uses a 105 × 68 m training pitch. The goal line runs through the posts. The pitch and position picker share the 5.5 m goal area, 16.5 m penalty area, 11 m mark and 9.15 m penalty arc from [IFAB Law 1](https://theifab.com/laws/latest/the-field-of-play/). The central 12 m practice shot starts one metre behind the mark. Switching to 3v3 restores the small arena.

### Sút phạt and saved highlights

Open **TẬP LUYỆN → SÚT PHẠT**. Tap the distance label to cycle through central 22 m, left or right diagonal (about 22 m), and central 28 m. Drag horizontally to rotate the view and set the shooting direction. Flick straight up to use the selected direction, or angle and curve the stroke to adjust it. The same spot retains its aim on retry. Changing spots recentres aim. The right-footed striker takes a three-step, 0.89 s approach before the ball launches. Replay and saved highlights start at contact. A four-player wall jumps 9.15 m from the ball, covering one side while the keeper shades the other. A wall block ends the attempt and the ball rebounds. Swipe down from the top edge to exit.

After a shot or during replay, tap **LƯU HIGHLIGHT** once. **TẬP LUYỆN → Highlight** lists local replays by timestamp, newest first. Each .goatclip in the app’s highlights directory records the shot and any follow-through already played when saved. Replays support all three cameras and slow motion. Clearing app data removes the in-game replays.

On Android, **LƯU MP4** exports the shot from contact through the recorded follow-through. Choose a camera in replay before exporting, including for a highlight opened from the gallery. The silent H.264 video runs at normal speed, 1280 × 640 at 30 fps, without HUD. Android 10 and later publish to Movies/GOAT in the video library. Android 8 and 9 use the app’s external Movies directory. Keep the app in the foreground during export. An interrupted export can be retried.

### Qua người — one attacking moment

Choose **SỰ NGHIỆP → QUA NGƯỜI** for a striker against a centre back and goalkeeper. The centre back starts six metres up the lane and moves after the first touch. The defender shades the inside, tracks observed ball roll, needs time to reverse momentum and commits to a tackle for 0.28 s followed by 0.44 s of recovery. Draw the defender to one side, cut across and sprint into the opening. A defender touch while dribbling ends the attempt. A blocked shot can be replayed. Tap to retry after losing possession. The drill shares the career striker and controls with Rê & sút. The defender uses a fixed tuning profile.

### Rê & sút — 3D duel

Choose **RÊ & SÚT** in the first menu tab. Opening it uses the active career player, loading the local autosave on a cold start. With no career save the standalone striker is available. Practice leaves weekly progression and energy untouched.

The Rust career bridge returns a named `duel` profile in `summary` from the same current attributes used by the player screen. Unity caches it on career refresh. Acceleration controls pace gain, SprintSpeed sets the target (5.9 + 0.012 × rating in m/s), Agility controls turn rate, Balance limits speed loss on cuts, CloseControl adjusts ball lead and BallControl adjusts recovery. Finishing and Curve feed the existing shot dispersion and spin calculations alongside LongShots and ShotPower. The 240 Hz simulation runs locally in Unity. On bends the runner tracks lateral roll, limits the approach to the ball and directs the next touch into the turn.

Use the fixed lower-left joystick to move relative to the camera. Nudge it to walk or push farther to run (up to 4.8 m/s). Hold the right SPRINT button while moving for up to 7.1 m/s of commanded pace. The first two sprint steps add forward lean, a stronger arm drive and a longer push-off. The first straight touch gets an extra push. During a cut, the boots guide the ball toward the stick direction while the body turns and keeps stepping. Release to slow down or swipe up from the button to shoot with the same thumb. The player brakes into sharp cuts, leans into turns and plants the left foot before striking. The free kick approach uses the same animated stride. While holding the joystick, start an upward flick anywhere with another finger, even on the left. Without the joystick, start within 36 virtual units of the ball (400 units per screen height). Aim toward the visible goal. Swipe farther up for lift and faster for power. A dotted ring confirms touch capture. The cream stroke tracks your finger. The gold trail shows recorded ball travel and turns coral after keeper contact. For the right foot use a straight line for laces, bow the middle of the stroke to the right for inside or left for outside. The joystick shows RÊ CHẬM up to 42% input, CHẠY above that and SPRINT while using the separate button. The ball has independent velocity and spin. At 240 Hz, swept capsules on the two boots deliver assisted touches based on closing speed and stick intent. Between touches the ball slides and rolls on grass. Releasing the stick invites a braking touch. Dribble across the entire 105 × 68 m pitch. The attacking goal is the scoring target. A dribble over the lines, a keeper interception or a dribbled goal ends the attempt. Tap to retry. Only shots create replay clips. When shooting in stride, the ball continues rolling through the last step, and the player follows through after contact. On abrupt turns the runner adjusts the interception path to recover loose or stopped balls.

After a result tap left to restart or right to replay. Swipe down from the top edge to return to the menu. To adjust goalkeeper style or practice individual contacts choose **TẬP LUYỆN → SÚT TỰ DO**.

Select Sút tự do to open right-foot practice at the right cut-in spot. Tap a dot in the bottom-left map to change the starting point and camera. Distances are measured to goal centre. Choices include central 12 m, narrow angles on either side at 13.5 m, left and right approaches at 18.4 m and a central 22 m shot. Each spot suggests a starting aim for a right-foot trivela, sometimes outside the posts. The ball contact setting persists. For the opening shot, try centre contact, outside foot and 90% power. These are practice positions inspired by [the right-flank cut-in described by FIFA](https://inside.fifa.com/en/news/quaresma-s-trivela-treat), with no claim to exact match coordinates. Tap or drag on the goal to aim. Drag the gold marker on the ball (viewed from behind) to choose the impact point. The centre gives a neutral strike. Hit below centre for lift or above centre to keep it low. Move sideways for additional spin. Touch the top-down right boot to choose a technique, hold to charge and release to shoot. From the player’s view the toe is up, heel down, inside left, outside right and laces in the centre. The technique locks on touch-down. The selected region lights up and power appears above the boot. Full power takes 0.88 seconds and stays at 100% until release. A cancelled touch does not kick. The dotted path shows the flight and the speed shown is at launch. The next kick keeps aim and ball contact. Choose the technique again with each hold. Touch a setting to adjust it. The counters count goals and attempts across keeper settings for this session.

| Technique | Vietnamese | Character |
|---|---|---|
| Laces / instep | Mu bàn chân | Straight drive, up to 34 m/s |
| Inside foot | Lòng trong | Leftward bend, up to 27 m/s |
| Outside foot | Má ngoài | Starts left of the aim line and curves right. Left-of-centre contact increases bend and right contact reduces it. Up to 30 m/s |
| Toe poke | Chích mũi | Low, reduced spin, up to 31 m/s |
| Backheel | Đánh gót | Low, softer strike toward the target, up to 19 m/s |

For a comparison turn the keeper off, centre the strike, aim at the middle and release near 80% power. Try each technique without changing aim. Turn the keeper back on to test a corner. The keeper shifts weight before the shot and commits from the first 190 ms of flight. The lead hand reaches first. After the dive the keeper lands and recovers, even after the result appears. The aim marker indicates intent, not the final position.

Shots run at 240 simulation steps per second in Unity C# with gravity, drag, spin and turf bounces. The keeper tracks observed flight, commits after a short adjustment window and can be wrong-footed. Continuous contact checks follow 14 moving body volumes. A square, slow impact near the chest can be caught (up to 11 m/s relative speed). Deflections account for limb motion, friction and spin. A glancing touch can still score once the entire ball crosses. After conceding on a full dive the keeper stays down for about 1.35 s, braces, kneels and stands near the landing point at 2.68 s. Goals animate the net and rebound. There is no playable second shot after a save or frame hit. This drill is separate from Rust 3v3.

Tap the upper-right keeper control to toggle. Hold at least 0.45 seconds and release inside to cycle CÂN BẰNG, BỨC TƯỜNG (reach), MÈO RỪNG (reflexes), ĐỌC TÌNH HUỐNG (longer adjustment). This resets the current shot. Slow replay shows the first contact for 0.14 simulated seconds and interpolates recorded joints in all three views.

The full practice pitch uses printed grass, a stadium and sunset sky. Its markings and the simulation coordinates are unchanged. Art/Keeper.blend and Art/keeper.py are the source for Resources/Keeper.bytes, a 15-bone goalkeeper with a vermilion shirt and cream gloves.

Use **3 v 3** to return to the possession drill and **Shooting** to switch back. Switching resets the possession drill. The editor test also renders Build/Goal.png and checks shot outcomes and switching.

## 3v3 possession

Select V 40, V 65 or V 90, then Play. Steer with the left thumb, swipe the open field to turn, hold Look L or Look R for a shoulder check. Tap Pass for a short pass, or hold up to 0.7 seconds and release for more power. Hold Press to pursue. Compare the fading minimap dots after looking away from the teammate on the left for one second. Memory lasts 0.6, 2.3 and 4.0 seconds. The ball is always tracked. The counters show completed passes for blue and red.

Unity uses tick_physics in Rust. The Flutter baseline still uses tick. The ground ball rolls between impulses and slows through rolling resistance and speed-dependent drag. Board rebounds retain 63% of normal speed. For an aimed pass, charge sets a desired arrival speed of 4–16 m/s at the teammate’s current position. The launch speed compensates for rolling losses up to 22 m/s. The ball travels freely after release. An unaimed pass still launches at 12–22 m/s. First touches cushion incoming speed. A ball more than 1.32 m away breaks control. Only nearby players can intercept or tackle. The camera is pitched down and the ball mesh follows its simulated location, including when a sharp cut leaves it behind. The possession mode has no shooting or career integration.

## Local checks

Use Linux x86_64 with Rust, the aarch64-linux-android Rust target, Unity 6.3.31f1 with Android support, and the Android NDK 28.2.13676358 in ANDROID_HOME for the Rust plugin. Unity uses its own NDK. Close the project in the editor before running batch commands.

- `bash run.sh Test` builds the plugins, generates the scene and tests movement, shoulder checks, passing, turnovers and Vision memory. See Build/Test.log and Build/Pitch.png. The camera capture excludes the HUD.
- `bash run.sh Android` builds Build/Vision.apk for ARM64 with IL2CPP. Inspect Build/Android.log.
- `adb install -r Build/Vision.apk` installs com.goatlab.unityvision alongside Flutter. During play the app logs average FPS for each five seconds of active gameplay under the Unity tag.

The scene is populated at runtime with GameObject.CreatePrimitive. Keep the collider and mesh preservation rules in Assets/link.xml. The original stripped Android player omitted BoxCollider, which broke initialization even though editor tests passed. Verify an actual Android launch and check the Unity log before trusting a new build.

Run `rustc --edition 2021 --test ../vision_drill/drill.rs -o /tmp/goat-ball && /tmp/goat-ball` to exercise both Rust modes. For a phone check, push forward and reverse abruptly, then reset and compare a tap with a charged pass toward the same teammate.

### Right-foot spin model

For the 12 m drill, positive X is to the shooter's right. An effective strike offset combines selected shoe surface and contact on the ball. Angular velocity is computed from the offset crossed with the launch velocity using a thin-shell inertia approximation. Drag opposes velocity. The side force follows angular velocity crossed with velocity. The same angular velocity turns the mesh in flight. For a straight laces strike, contacting the right side now imparts leftward spin. Inside and outside strikes bias the offset in opposite directions.

The side and drag coefficient curves are game approximations near the Sp ≈ 0.18, Cs ≈ Cd ≈ 0.25 example from [Asai et al. (2007)](https://people.stfx.ca/smackenz/Courses/HK474/Labs/Jump%20Float%20Lab/Asai%202007%20Fundamental%20aerodynamics%20of%20the%20soccer%20ball.pdf). See also [foot impact and offset](https://people.stfx.ca/smackenz/Courses/HK474/Labs/Jump%20Float%20Lab/Asai%202002%20The%20curve%20kick%20of%20a%20football%20I-%20impact.pdf) and [the technique review, §5.2](https://www.mdpi.com/2076-3417/12/21/10886). The shoe sweep, launch-angle correction and spin decay are tuned for gameplay. No measured trivela trajectory was fitted.

### Slow-motion replay

After a shot tap **XEM LẠI** before changing the setup. **TRÊN CAO** (overhead) shows lateral bend, **NGANG SÂN** (side) shows height and dip, and **SAU GÔN** (behind goal) shows the keeper's view with the mesh hidden. The gold trail follows recorded ball positions. The dotted cream line connects the starting position to the end of the attempt, including an early save. It is a geometric reference, not a prediction of a shot without spin.

Playback starts at quarter speed. Tap the speed label to cycle through 0.5×, 0.125×, 1× and 0.25×. Pause or drag the bottom timeline. Camera changes preserve playback time. Tap **SÚT TIẾP** to return. Only the current shot is kept in RAM, including up to about 0.65 s of follow-through if recorded before entering replay. No score or physics is recomputed. Starting another shot or resetting the setup clears the clip.

### Ball calibration and limits

The drag transition follows the qualitative [wind tunnel findings of Asai and colleagues](https://www.jstage.jst.go.jp/article/jjpehss/52/1/52_3/_article/-char/en). The zero-spin drag coefficient falls smoothly from 0.42 at 10 m/s to 0.18 at 18 m/s. The endpoints are tuning choices. The existing 0.12 m collision radius, 0.43 kg mass and still air are retained.

[Oblique soccer ball bounce experiments](https://pubmed.ncbi.nlm.nih.gov/21777166/) motivate tracking spin and speed together across contact. In the drill, the normal rebound ratio is 0.54 above 0.8 m/s of downward speed. Slower impacts settle. Friction opposes the bottom point’s slip. The thin shell needs a tangential velocity change of −0.4 times slip to roll, limited to 0.42 times the normal velocity change. This updates both velocity and spin. The same contact model runs after saves and goal-frame impacts. Turf coefficients are gameplay settings. Deformation, grass moisture and seam orientation are omitted.

Both modes use rolling deceleration A + Bv² with A = 1.9 m/s² and B = 0.013/m. For distance d and desired arrival speed u, the Rust drill solves v₀² = (u² + A/B) exp(2Bd) − A/B before applying the speed cap. A moving receiver or interception can change where contact occurs. Rust tests measure unobstructed travel at 60, 90 and 240 Hz. Unity tests cover bounce with opposite spins, rolling contact, shot outcomes and replay.

### Android Emulator and frame rate

Install the Rust x86_64-linux-android target and a Google Play x86_64 Android 36 system image. Use an AVD named GOAT_API_36 or set GOAT_AVD to a different x86_64 virtual device name. Suggested settings are 720 × 1440, 4 cores and 3 GB RAM. The launcher needs an existing AVD.

- Run `bash run.sh Emulator` to generate Build/Vision-x86_64.apk with native x86_64 IL2CPP and Rust libraries. This is separate from the ARM64 phone build.
- Run `bash play-emulator.sh` to start or reuse that AVD, install the APK and launch the game. The default graphics mode is host. Set GOAT_GPU=software for a software-rendered fallback on a cold start.
- The frame target follows the active display refresh rate instead of a fixed 60 FPS. The 3D HUD shows a one-second average. To see five-second summaries run `adb -s emulator-5554 logcat -s Unity | grep 'GOAT FPS'` with the serial printed by the launcher. Each window includes the game mode, average FPS, 95th percentile and maximum frame time in milliseconds, and moving and shooting frame counts. The counter measures intervals between Unity Update calls. It resets on mode changes and app pause. These measurements depend on the host and emulator configuration.
