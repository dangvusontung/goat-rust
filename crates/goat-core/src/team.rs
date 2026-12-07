//! P0 fixture snapshots. All identifiers are scoped to one career.
//! No name, shirt number, kick-off date or roster order is part of an identifier.

use crate::{positions::PrimaryPosition, roles::RoleId};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActorId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FixtureId {
    pub season: u32,
    pub competition: u32,
    pub number: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TeamId {
    Club(u32),
    National(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Side {
    Left,
    Centre,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Assignment {
    pub position: PrimaryPosition,
    pub side: Side,
    pub role: RoleId,
}

/// Source indices must be immutable. Regenerated cohorts get a fresh generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    CareerPlayer,
    Population { generation: u32, index: u32 },
    Peer { generation: u32, index: u32 },
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Identities(BTreeMap<Source, ActorId>);

impl Identities {
    /// Never remove mappings. Call in deterministic creation order.
    pub fn resolve(&mut self, source: Source) -> ActorId {
        let next = ActorId(self.0.len() as u64 + 1);
        *self.0.entry(source).or_insert(next)
    }

    /// Only the generator with evidence of common origin should link sources.
    pub fn link(&mut self, alias: Source, original: Source) -> Result<ActorId, TeamError> {
        let actor = *self.0.get(&original).ok_or(TeamError::UnknownActor)?;
        if self.0.get(&alias).is_some_and(|old| *old != actor) {
            return Err(TeamError::Conflict);
        }
        self.0.insert(alias, actor);
        Ok(actor)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Eligibility {
    Available,
    Injured,
    Suspended,
}

/// Half-open event ordinals, including a final whistle ordinal.
/// Entry and exit can occur within the same displayed minute.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stint {
    pub from: u32,
    pub until: u32,
    pub assignment: Assignment,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Participant {
    pub team: TeamId,
    pub eligibility: Eligibility,
    pub planned: Option<Assignment>,
    pub played: Vec<Stint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fact {
    Shot,
    Goal,
    Assist,
    CompletedPass(ActorId),
    Assessment { positive: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contribution {
    pub ordinal: u32,
    pub actor: ActorId,
    pub fact: Fact,
}

/// Only finished fixtures produce a summary. A postponement does not change id.
/// Keep the historical team snapshot even if a participant later transfers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: FixtureId,
    pub official: bool,
    pub teams: [TeamId; 2],
    pub whistle: u32,
    pub roster: BTreeMap<ActorId, Participant>,
    pub contributions: Vec<Contribution>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TeamError {
    UnknownActor,
    InvalidTeam,
    InvalidStint,
    InvalidEvent,
    Conflict,
}

impl Summary {
    fn on_pitch(&self, actor: ActorId, at: u32) -> Result<TeamId, TeamError> {
        let p = self.roster.get(&actor).ok_or(TeamError::UnknownActor)?;
        if p.played.iter().any(|s| s.from <= at && at < s.until) {
            Ok(p.team)
        } else {
            Err(TeamError::InvalidEvent)
        }
    }

    pub fn validate(&self) -> Result<(), TeamError> {
        if self.teams[0] == self.teams[1] {
            return Err(TeamError::InvalidTeam);
        }
        if self.whistle == 0 {
            return Err(TeamError::InvalidEvent);
        }
        for p in self.roster.values() {
            if !self.teams.contains(&p.team) {
                return Err(TeamError::InvalidTeam);
            }
            let mut end = 0;
            for s in &p.played {
                if p.eligibility != Eligibility::Available
                    || s.from < end
                    || s.from >= s.until
                    || s.until > self.whistle
                {
                    return Err(TeamError::InvalidStint);
                }
                end = s.until;
            }
        }
        let mut previous = None;
        for c in &self.contributions {
            if previous.is_some_and(|n| n >= c.ordinal) {
                return Err(TeamError::InvalidEvent);
            }
            let team = self.on_pitch(c.actor, c.ordinal)?;
            if let Fact::CompletedPass(to) = c.fact {
                if to == c.actor || self.on_pitch(to, c.ordinal)? != team {
                    return Err(TeamError::InvalidEvent);
                }
            }
            previous = Some(c.ordinal);
        }
        Ok(())
    }

    pub fn together(&self, a: ActorId, b: ActorId) -> bool {
        let (Some(x), Some(y)) = (self.roster.get(&a), self.roster.get(&b)) else {
            return false;
        };
        a != b
            && x.team == y.team
            && x.played.iter().any(|s| {
                y.played
                    .iter()
                    .any(|t| s.from < t.until && t.from < s.until)
            })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ledger(BTreeMap<FixtureId, Summary>);

impl Ledger {
    pub fn get(&self, id: FixtureId) -> Option<&Summary> {
        self.0.get(&id)
    }
    /// True on first commit. False for an exact retry. Reject conflicting retries.
    pub fn record(&mut self, summary: &Summary) -> Result<bool, TeamError> {
        if let Some(old) = self.0.get(&summary.id) {
            return if old == summary {
                Ok(false)
            } else {
                Err(TeamError::Conflict)
            };
        }
        summary.validate()?;
        self.0.insert(summary.id, summary.clone());
        Ok(true)
    }

    pub fn appearances(&self, actor: ActorId, team: TeamId) -> usize {
        self.0
            .values()
            .filter(|s| {
                s.official
                    && s.roster
                        .get(&actor)
                        .is_some_and(|p| p.team == team && !p.played.is_empty())
            })
            .count()
    }
}
