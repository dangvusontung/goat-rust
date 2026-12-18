#![forbid(unsafe_code)]

//! `goat-core` — headless deterministic simulation core.
//!
//! Public surface for renderers:
//! - `state::{WorldState, Intent, reduce}` — the only mutation point
//! - `generation::{CreationChoices, generate_player, STUB_*}` — player creation
//! - `positions::{PrimaryPosition}` — the 8 specific outfield positions creation picks from
//! - `player::{PlayerStore, PlayerView, PlayerId}` — storage types
//! - `derive::{derive_attrs, role_rating, ovr}` — derived display values
//! - `attrs::{AttrId, AttrFamily, AgeCurveArchetype, ATTR_NAMES, NUM_ATTRS}` — attribute metadata
//! - `roles::{RoleId, FamiliarityTier, ROLE_NAMES, NUM_ROLES}` — role metadata

pub mod attrs;
pub mod calendar_loop;
pub mod deep;
pub mod derive;
pub mod development;
pub mod discipline;
pub mod generation;
pub mod history;
pub mod journal;
pub mod match_model;
pub mod medical;
pub mod player;
pub mod positions;
pub mod promise;
pub mod roles;
pub mod staff;
pub mod state;
pub mod tactical;
pub mod tactical_identity;
pub mod team;
pub mod tuning;
pub mod week;
pub mod weekly_discipline;

pub use goat_calendar::chronology;

pub mod competitions;

/// Legal named NPC roster and match progression shared across adapters.
pub mod npc_match;
