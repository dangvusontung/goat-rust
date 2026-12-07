//! C01. RAM-only contract scoped to one signed role and club.
//! The caller submits finished fixtures in play order (not schedule order).

pub mod trial;

use crate::{
    roles::RoleId,
    team::{ActorId, Eligibility, Ledger, Summary, TeamError, TeamId},
};

pub const TARGET: u8 = 3;
pub const WINDOW: u8 = 5;
pub const EXTENSION: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Package {
    Flexible,
    Promised,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Offer {
    pub contract_id: u64,
    pub actor: ActorId,
    pub club: u32,
    pub years: u8,
    pub preferred: RoleId,
    pub flexible_salary: u32,
    pub promised_salary: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Closure {
    Expired,
    Transferred,
    Retired,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Active,
    Breached,
    Fulfilled,
    ExitPending,
    Closed(Closure),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub status: Status,
    pub eligible: u8,
    pub met: u8,
    pub extended: bool,
}

impl Progress {
    pub fn limit(self) -> u8 {
        if self.extended {
            WINDOW + EXTENSION
        } else {
            WINDOW
        }
    }
    pub fn can_extend(self) -> bool {
        self.status == Status::Breached && !self.extended
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Credit {
    Inactive,
    Unofficial,
    OtherTeam,
    Injured,
    Suspended,
    Unused,
    OtherRole,
    CorrectRole,
    Duplicate,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    InvalidTerms,
    Fixture(TeamError),
    DecisionRequired,
    Unavailable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Contract {
    terms: Offer,
    progress: Option<Progress>,
    ledger: Ledger,
}

impl Offer {
    pub fn sign(self, package: Package) -> Result<Contract, Error> {
        if self.years == 0
            || self.promised_salary == 0
            || self.promised_salary >= self.flexible_salary
        {
            return Err(Error::InvalidTerms);
        }
        Ok(Contract {
            terms: self,
            progress: (package == Package::Promised).then_some(Progress {
                status: Status::Active,
                eligible: 0,
                met: 0,
                extended: false,
            }),
            ledger: Ledger::default(),
        })
    }
}

impl Contract {
    pub fn terms(&self) -> &Offer {
        &self.terms
    }
    pub fn progress(&self) -> Option<Progress> {
        self.progress
    }

    pub fn salary(&self) -> u32 {
        if self.progress.is_some() {
            self.terms.promised_salary
        } else {
            self.terms.flexible_salary
        }
    }

    fn classify(&self, s: &Summary) -> Result<Credit, Error> {
        if !s.official {
            return Ok(Credit::Unofficial);
        }
        let club = TeamId::Club(self.terms.club);
        if !s.teams.contains(&club) {
            return Ok(Credit::OtherTeam);
        }
        let p = s
            .roster
            .get(&self.terms.actor)
            .ok_or(Error::Fixture(TeamError::UnknownActor))?;
        if p.team != club {
            return Err(Error::Fixture(TeamError::InvalidTeam));
        }
        Ok(match p.eligibility {
            Eligibility::Injured => Credit::Injured,
            Eligibility::Suspended => Credit::Suspended,
            Eligibility::Available if p.played.is_empty() => Credit::Unused,
            Eligibility::Available
                if p.played
                    .iter()
                    .any(|s| s.assignment.role == self.terms.preferred) =>
            {
                Credit::CorrectRole
            }
            Eligibility::Available => Credit::OtherRole,
        })
    }

    pub fn record(&mut self, s: &Summary) -> Result<Credit, Error> {
        if let Some(old) = self.ledger.get(s.id) {
            return if old == s {
                Ok(Credit::Duplicate)
            } else {
                Err(Error::Fixture(TeamError::Conflict))
            };
        }
        let Some(mut progress) = self.progress else {
            return Ok(Credit::Inactive);
        };
        match progress.status {
            Status::Active => (),
            Status::Breached => return Err(Error::DecisionRequired),
            _ => return Ok(Credit::Inactive),
        }
        let credit = self.classify(s)?;
        self.ledger.record(s).map_err(Error::Fixture)?;
        if matches!(
            credit,
            Credit::Unused | Credit::OtherRole | Credit::CorrectRole
        ) {
            progress.eligible += 1;
            progress.met += u8::from(credit == Credit::CorrectRole);
            if progress.met >= TARGET {
                progress.status = Status::Fulfilled;
            } else if progress.eligible >= progress.limit() {
                progress.status = Status::Breached;
            }
            self.progress = Some(progress);
        }
        Ok(credit)
    }

    pub fn extend(&mut self) -> Result<(), Error> {
        let p = self.progress.as_mut().ok_or(Error::Unavailable)?;
        if !p.can_extend() {
            return Err(Error::Unavailable);
        }
        p.extended = true;
        p.status = Status::Active;
        Ok(())
    }

    /// One pending request keyed by contract. Never call AgitateForTransfer.
    pub fn request_exit(&mut self) -> Result<(), Error> {
        let p = self.progress.as_mut().ok_or(Error::Unavailable)?;
        if !matches!(p.status, Status::Breached | Status::ExitPending) {
            return Err(Error::Unavailable);
        }
        p.status = Status::ExitPending;
        Ok(())
    }

    pub fn close(&mut self, reason: Closure) {
        if let Some(p) = self.progress.as_mut() {
            if !matches!(p.status, Status::Closed(_) | Status::Fulfilled) {
                p.status = Status::Closed(reason);
            }
        }
    }
}
