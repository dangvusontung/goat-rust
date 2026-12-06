# Gameplay architecture · Become the GOAT

Proposed scope only, 2026-12-06. Baseline is 5fec7b0 plus local changes, including the live match prototype. [Delivery order and decision gates](../tasks/GAMEPLAY_BACKLOG.md) · [BA scope](GAMEPLAY_REQUIREMENTS.md) · [Match](SA_MATCH.md) · [Team](SA_TEAM.md) · [Career](SA_CAREER.md).

## Boundaries

Keep the offline Rust workspace, deterministic fixed-point rules and local binary saves. Use the TUI to test the first playable slice. Share the same Rust transitions with Flutter through goat-bridge and the WASM client through goat-web after approval. No server, accounts, database or runtime model dependency.

```text
TUI / Flutter bridge / WASM
    -> shared Rust session (proposed for integration)
        -> goat-world, goat-match, goat-meta -> goat-core
        -> goat-save -> goat-world, goat-core
```

Arrows denote dependencies, omitting utilities. See the [workspace](../Cargo.toml) and [engineering rules](../CLAUDE.md). Keep common value types and player rules in goat-core. World resolves actors, offers and roster availability. Match consumes an immutable assignment snapshot and emits an ordered result. Neither crate imports the other. The session coordinates transitions spanning crates. For stand-alone trials pass fixture data directly to pure Rust functions. Extract a thin session crate only when a second client needs the same orchestration. Clients format templates and submit intents. No economic or simulation rules in renderers.

## Shared records and invariants

| Record | Identity and authority | Lifetime |
|---|---|---|
| Actor and assignment | T01 owns the identity mapping. Resolve player ID in the generated world, team, fixture, side, position and actual role. Never use shirt number or current roster offset as durable identity. | Derive roster where possible. Preserve deviations and actual appearances. |
| Match event | Match ID, strictly increasing event ordinal, minute, actors, outcome. Decision token also identifies the active session and turn. | Full trace in test RAM. Deliver one result per fixture to career. |
| Career progress | Stable fixture key includes competition and season. Weekly training key spans club and national duty. An unused substitute has no appearance. | Persist only irreversible facts, compact totals and processing markers. |
| Offer and service | Window, club, offer ID and revision. Mandate, negotiated terms, signature, fees and promise share the same origin. | Retain active terms and consumed rights even after reload. |
| Relationship | Stable player pair, club and period together. Tactical assignment and short-term observed behaviour are separate records. | Clear match observations at full time. End eligibility on departure without erasing earned totals. |

## Command lifecycle

Validate session, revision, eligibility and deadline before drawing randomness. Compute on staged state, then commit the result, cursor, money and RNG together. A duplicate returns the previous receipt or an explicit stale response. A rejected command changes nothing. Regenerate session tokens on load to invalidate queued UI requests. Preview and hypothetical seasons operate on isolated state and RNG copies, including world and market state. No autosave, unlock notifications or achievements escape a preview.

Use stable iteration and domain-specific RNG streams for new rules. Preserve existing seed outputs when experiments are disabled. Keep diagnostics out of game logic. Bound work per update, report latency and peak memory for a dual-season preview, and measure save size before integration. Budgets require baseline measurements on target devices.

## Persistence and release

[Save codec](../crates/goat-save/src/save.rs) currently declares version 19. The v4 reference in CLAUDE.md is stale. Recheck the constant before implementation. One owner coordinates schema revisions across features. For each new field document why seed regeneration cannot recover it, the legacy default and validation limits. Unknown historical appearances and club tenure remain unknown. Do not infer a debut or loyalty credit from ambiguous old counters.

After approval, implement versioned decoding, validate IDs, lengths, dates and amounts before replacing an active session, and test old fixtures, malformed data, future versions and save/load continuation. Stage writes and preserve the previous slot on failure. Keep the old rules available for old careers until an explicit upgrade. Rollback uses a pre-upgrade copy because older builds may reject newer saves. Mid-match persistence and historical replay require separate decisions.

## Build order

Deliver a 15-minute match in memory first. In parallel, test role promises with synthetic lineups and establish the roster identity contract. Expand only after observing decisions in playtests. Integrate approved slices individually, run cross-feature and cross-client replay checks, then consider historical replay. The backlog specifies prerequisites and acceptance evidence.
