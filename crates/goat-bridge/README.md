# goat-bridge — FFI surface for the Flutter client

`api.rs` is hand-written; `frb_generated.rs` is **codegen output — never
hand-edit it**. It is field-locked: any DTO/`pub fn` change breaks its
compilation until regenerated.

## Regenerating after an api.rs change

Prereq (once): `cargo install flutter_rust_bridge_codegen --version 2.9.0`
(must match the pinned `flutter_rust_bridge = "=2.9.0"` in Cargo.toml).

```bash
cd app/            # the minimal Dart target (pubspec + flutter_rust_bridge.yaml)
flutter_rust_bridge_codegen generate
cd .. && cargo build -p goat-bridge && cargo test -p goat-bridge
```

This refreshes `crates/goat-bridge/src/frb_generated.rs` and the Dart bindings
under `app/lib/src/rust/`. Commit both. The codegen auto-aligns the
`flutter_rust_bridge` version in Cargo.toml to the pinned 2.9.0 — do not bump
it manually without asking.

## Match libraries and read-only world queries

Matches use the seeded live engine unless `load_beat_library` successfully
loads authored JSON. The override applies to future automatic and interactive
matches. An active interactive match keeps the library it started with, even
if the app loads a different library before full time.

Standings, rival and other world-summary queries read a snapshot of the inputs
and leave the active game accessible while computing their response.

Career mutations hold the game lock until the reduced state is committed.
Concurrent readers observe a complete state. Calling `apply_season_end` before
all league rounds are played returns the current snapshot without banking.

For native pitch requests, seed and pick return an object with `id`, `revision`,
`tick` and `batch`. Undo returns the same three cursor fields. Echo the cursor
on each pick, Undo or point query. Point queries still return an options array.
A successful pick or Undo increments the revision even when Undo restores an
earlier tick. A client using the previous JSON protocol must update its parser.
