//! Rust-only weekly commands. Keep the ticket paired with its displayed beat.
//! A guarded session rejects legacy index-only commands and vice versa.
use crate::api::{self, ActiveBeatDto, BeatOutcomeDto};

/// Open or resume a guarded match.
pub fn start() -> Option<(ActiveBeatDto, u64)> {
    let mut ticket = None;
    let beat = api::open_match(true, &mut ticket, None)?;
    Some((beat, ticket?))
}

/// Consume the ticket once. A completed match has no next ticket.
pub fn choose(ticket: u64, index: u8) -> Option<(BeatOutcomeDto, Option<u64>)> {
    let mut next = Some(ticket);
    let outcome = api::resolve_choice(index, &mut next)?;
    Some((outcome, next))
}
