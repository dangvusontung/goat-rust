use goat_core::{
    promise::{trial, Closure, Contract, Credit, Error, Package, Status},
    roles::RoleId,
    team::*,
};

const PC: ActorId = ActorId(1);
const CLUB: TeamId = TeamId::Club(1);

fn signed() -> Contract {
    trial::offer().sign(Package::Promised).unwrap()
}

#[test]
fn t01_same_name_or_source_index_does_not_establish_identity() {
    let mut ids = Identities::default();
    let a = Source::Peer {
        generation: 1,
        index: 5,
    };
    let b = Source::Population {
        generation: 1,
        index: 5,
    };
    let namesakes = [("An", ids.resolve(a)), ("An", ids.resolve(b))];
    assert_ne!(namesakes[0].1, namesakes[1].1);
    assert_eq!(ids.link(a, b), Err(TeamError::Conflict));
    let linked = Source::Population {
        generation: 1,
        index: 9,
    };
    assert_eq!(ids.link(linked, a), Ok(namesakes[0].1));
    assert_eq!(ids.resolve(linked), ids.resolve(a));
    assert_ne!(
        ids.resolve(Source::Peer {
            generation: 2,
            index: 5
        }),
        ids.resolve(a)
    );
}

#[test]
fn t01_substitution_boundary_and_contribution_validation() {
    let mut f = trial::fixtures().nth(4).unwrap(); // PC enters one tick before whistle
    let mate = ActorId(2);
    let mut p = f.roster[&PC].clone();
    p.played[0].from = 0;
    p.played[0].until = 89;
    f.roster.insert(mate, p);
    assert!(!f.together(PC, mate));
    f.contributions.push(Contribution {
        ordinal: 89,
        actor: PC,
        fact: Fact::CompletedPass(mate),
    });
    let mut ledger = Ledger::default();
    assert_eq!(ledger.record(&f), Err(TeamError::InvalidEvent));
    assert_eq!(ledger.appearances(PC, CLUB), 0);
    f.roster.get_mut(&mate).unwrap().played[0].until = 90;
    assert!(f.together(PC, mate));
    assert_eq!(ledger.record(&f), Ok(true));
    assert_eq!(ledger.appearances(PC, CLUB), 1);
    f.contributions[0].actor = ActorId(99);
    assert_eq!(f.validate(), Err(TeamError::UnknownActor));
    f.contributions.clear();
    let subs = &mut f.roster.get_mut(&PC).unwrap().played;
    subs.push(subs[0]);
    assert_eq!(f.validate(), Err(TeamError::InvalidStint));
}

#[test]
fn t01_postponed_match_transfer_national_and_retry() {
    let mut ledger = Ledger::default();
    let mut f = trial::fixtures().nth(1).unwrap();
    let postponed = f.clone();
    f.id.number += 1;
    ledger.record(&f).unwrap();
    assert_eq!(ledger.record(&postponed), Ok(true));
    assert_eq!(ledger.record(&postponed), Ok(false));
    assert_eq!(ledger.appearances(PC, CLUB), 2);
    let transferred = TeamId::Club(3);
    f.teams[0] = transferred;
    f.roster.get_mut(&PC).unwrap().team = transferred;
    assert_eq!(ledger.record(&f), Err(TeamError::Conflict));
    f.id.season += 1;
    ledger.record(&f).unwrap();
    assert_eq!(ledger.appearances(PC, CLUB), 2);
    assert_eq!(ledger.appearances(PC, transferred), 1);
    let national = TeamId::National(1);
    f.id.competition += 1;
    f.teams = [national, TeamId::National(2)];
    let p = f.roster.get_mut(&PC).unwrap();
    p.team = national;
    p.played.clear();
    ledger.record(&f).unwrap();
    assert_eq!(ledger.appearances(PC, national), 0);
}

#[test]
fn ac04_1_offer_frozen_on_signature_and_flexible_has_no_counter() {
    let mut terms = trial::offer();
    let initial = terms.clone();
    trial::preview(&terms);
    assert_eq!(terms, initial);
    let mut flex = terms.clone().sign(Package::Flexible).unwrap();
    let mut fixed = terms.clone().sign(Package::Promised).unwrap();
    terms.preferred = RoleId::Winger;
    assert_ne!(fixed.terms().preferred, terms.preferred);
    assert!(flex.salary() > fixed.salary());
    let f = trial::fixtures().nth(3).unwrap();
    assert_eq!(flex.record(&f), Ok(Credit::Inactive));
    assert_eq!(flex.progress(), None);
    assert_eq!(fixed.record(&f), Ok(Credit::OtherRole));
    terms.promised_salary = terms.flexible_salary;
    assert_eq!(terms.sign(Package::Promised), Err(Error::InvalidTerms));
}

fn breached() -> Contract {
    let mut c = signed();
    for f in trial::fixtures().take(7) {
        c.record(&f).unwrap();
    }
    c
}

#[test]
fn ac04_2_fixture_credits_and_snapshot_retry() {
    use Credit::*;
    let mut c = signed();
    for (f, expected) in trial::fixtures().zip([
        Injured,
        CorrectRole,
        Suspended,
        OtherRole,
        CorrectRole,
        OtherRole,
        Unused,
    ]) {
        assert_eq!(c.record(&f), Ok(expected));
        let mut resumed = c.clone(); // RAM snapshot only
        assert_eq!(resumed.record(&f), Ok(Duplicate));
        let mut conflicting = f;
        conflicting.official = false;
        assert_eq!(
            resumed.record(&conflicting),
            Err(Error::Fixture(TeamError::Conflict))
        );
        assert_eq!(c, resumed);
        c = resumed;
    }
    assert_eq!(c, breached());
    let p = c.progress().unwrap();
    assert_eq!((p.met, p.eligible, p.status), (2, 5, Status::Breached));
    assert_eq!(
        c.record(&trial::fixtures().nth(7).unwrap()),
        Err(Error::DecisionRequired)
    );
}

#[test]
fn ac04_2_skip_friendly_and_national_reject_missing_eligibility() {
    let mut c = signed();
    let mut f = trial::fixtures().nth(1).unwrap();
    f.official = false;
    assert_eq!(c.record(&f), Ok(Credit::Unofficial));
    f.official = true;
    f.id.number += 1;
    f.roster.clear();
    let before = c.clone();
    assert_eq!(c.record(&f), Err(Error::Fixture(TeamError::UnknownActor)));
    assert_eq!(before, c);
    f.teams = [TeamId::National(1), TeamId::National(2)];
    assert_eq!(c.record(&f), Ok(Credit::OtherTeam));
    assert_eq!(c.progress(), signed().progress());
}

#[test]
fn ac04_3_exit_once_or_extend_and_fulfil() {
    let mut c = breached();
    let mut extended = c.clone();
    c.request_exit().unwrap();
    let once = c.clone();
    c.request_exit().unwrap();
    assert_eq!(c, once);
    assert_eq!(c.terms().club, trial::offer().club);
    assert_eq!(c.progress().unwrap().status, Status::ExitPending);
    assert_eq!(c.extend(), Err(Error::Unavailable));
    extended.extend().unwrap();
    extended.record(&trial::fixtures().nth(7).unwrap()).unwrap();
    let p = extended.progress().unwrap();
    assert_eq!((p.met, p.eligible, p.status), (3, 6, Status::Fulfilled));
    assert_eq!(extended.request_exit(), Err(Error::Unavailable));
}

#[test]
fn ac04_3_second_breach_preserves_exit_only_and_closure_is_final() {
    let mut c = breached();
    c.extend().unwrap();
    let mut f = trial::fixtures().nth(8).unwrap();
    c.record(&f).unwrap();
    f.id.number += 1;
    c.record(&f).unwrap();
    assert_eq!(c.extend(), Err(Error::Unavailable));
    c.request_exit().unwrap();
    for reason in [Closure::Transferred, Closure::Expired, Closure::Retired] {
        let mut closed = c.clone();
        closed.close(reason);
        assert_eq!(closed.progress().unwrap().status, Status::Closed(reason));
        assert_eq!(closed.request_exit(), Err(Error::Unavailable));
    }
}
