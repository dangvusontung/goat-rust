//! Statistics from the committed incident stream. A resolution can precede the next control.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Delivery {
    Cross,
    Curved,
    Lofted,
    Through,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Incident {
    PassPlayed,
    PassCompleted,
    ShotTaken,
    ShotOnTarget,
    KeeperClaim,
    KeeperParry,
    Block,
    Woodwork,
    Miss,
    GoalAwarded,
    GoalOverturned,
    ShotCancelled,
    TargetCancelled,
    RestartRetaken,
    CornerAwarded,
    FoulConfirmed,
    AdvantagePlayed,
    AdvantageRecalled,
    AdvantageRealised,
    OffsideOffence,
    Caution,
    Dismissal,
    Possession { ticks: u32 },
    CarryStarted,
    CarryEnded { centimetres: u32 },
    HeavyTouch,
    FeintFailed,
    FeintSucceeded,
    TakeOnLost,
    TakeOnWon,
    TackleWon,
    Interception,
    PenaltyAwarded,
    PenaltyKick,
    KickOff,
    HalfTime,
    FullTime,
    Substitution { outgoing: usize, incoming: usize },
    ActionEnded,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Execution {
    pub intended: [f64; 2],
    pub destination: [f64; 2],
    pub receiver: Option<usize>,
    pub opponent_distance: f64,
    pub defensive_line: f64,
    pub direction: f64,
    pub fatigue: f64,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Record {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub execution: Option<Execution>,
    pub sub_tick_ms: u16,
    pub order: u64,
    pub tick: usize,
    pub action: u64,
    pub team: usize,
    pub actor: Option<usize>,
    pub controller: Option<usize>,
    pub position: [f64; 2],
    pub incident: Incident,
}

#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Totals {
    pub goals: u32,
    pub shots: u32,
    pub on_target: u32,
    pub attempts: u32,
    pub completions: u32,
    pub corners: u32,
    pub fouls: u32,
    pub offsides: u32,
    pub yellow: u32,
    pub red: u32,
    pub controlled_ticks: u32,
}

impl Totals {
    pub fn count(&mut self, incident: Incident) {
        use Incident::*;
        match incident {
            PassPlayed => self.attempts += 1,
            PassCompleted => self.completions += 1,
            ShotTaken => self.shots += 1,
            ShotOnTarget => self.on_target += 1,
            GoalAwarded => self.goals += 1,
            GoalOverturned => self.goals -= 1,
            ShotCancelled => self.shots -= 1,
            TargetCancelled => self.on_target -= 1,
            RestartRetaken => (),
            CornerAwarded => self.corners += 1,
            FoulConfirmed => self.fouls += 1,
            OffsideOffence => self.offsides += 1,
            Caution => self.yellow += 1,
            Dismissal => self.red += 1,
            Possession { ticks } => self.controlled_ticks += ticks,
            KeeperClaim
            | KeeperParry
            | Block
            | Woodwork
            | Miss
            | CarryStarted
            | CarryEnded { .. }
            | HeavyTouch
            | FeintFailed
            | FeintSucceeded
            | TakeOnLost
            | TakeOnWon
            | TackleWon
            | Interception
            | PenaltyAwarded
            | PenaltyKick
            | KickOff
            | HalfTime
            | AdvantagePlayed
            | AdvantageRecalled
            | AdvantageRealised
            | Substitution { .. }
            | FullTime
            | ActionEnded => (),
        }
    }
}
