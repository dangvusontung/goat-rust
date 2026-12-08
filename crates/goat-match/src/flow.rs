//! P0 in-memory, versioned trial. No career, save or scene library dependencies.
use crate::beats::{DisciplineEvent, HeadspaceDelta};
use crate::contest::resolve_contest;
use crate::discipline::RefPersonality;
use crate::headspace::Headspace;
use crate::passing::{Delivery, Gap};
use crate::reactions::{self, Clash, MarkerMemory, Outcome, Reaction};
use goat_core::{
    positions::PrimaryPosition,
    roles::RoleId,
    team::{ActorId, Assignment, FixtureId, Side, TeamId},
};
use goat_fixed::Fixed;
use goat_rng::{GoatRng, RngSource};

mod pitch;
#[cfg(test)]
mod tests;

pub const VERSION: u16 = 1;
pub const TICKS: u16 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Direct,
    Short,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Actor {
    pub id: ActorId,
    pub team: TeamId,
    pub assignment: Assignment,
    pub vision: u8,
    pub passing: u8,
    pub control: u8,
    pub finishing: u8,
    pub defence: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    pub version: u16,
    pub fixture: FixtureId,
    pub seed: u64,
    pub minutes: u8,
    pub player: Actor,
    pub partner: Actor,
    pub marker: Actor,
    pub style: Style,
    pub high_line: bool,
    pub pressure: u8,
    /// Home then away. Defence, midfield, attack.
    pub strengths: [[u8; 3]; 2],
    pub score: [u8; 2],
    pub men: [u8; 2],
    pub on_pitch: bool,
    pub hot: bool,
    pub protects: bool,
    pub composure: u8,
    pub frustration: u8,
    pub referee: RefPersonality,
}

impl Input {
    pub fn demo(seed: u64) -> Self {
        let actor = |id, team, position, role| Actor {
            id: ActorId(id),
            team: TeamId::Club(team),
            assignment: Assignment {
                position,
                role,
                side: Side::Centre,
            },
            vision: 72,
            passing: 68,
            control: 76,
            finishing: 75,
            defence: 62,
        };
        Self {
            version: VERSION,
            fixture: FixtureId {
                season: 1,
                competition: 1,
                number: 1,
            },
            seed,
            minutes: 15,
            player: actor(101, 1, PrimaryPosition::ST, RoleId::CompleteForward),
            partner: actor(102, 1, PrimaryPosition::CAM, RoleId::AttackingMid),
            marker: actor(201, 2, PrimaryPosition::CB, RoleId::CentreBack),
            style: Style::Direct,
            high_line: true,
            pressure: 35,
            strengths: [[65; 3]; 2],
            score: [0; 2],
            men: [11; 2],
            on_pitch: true,
            hot: false,
            protects: true,
            composure: 65,
            frustration: 25,
            referee: RefPersonality::Balanced,
        }
    }

    fn validate(&self) -> Result<(), &'static str> {
        let [a, b, c] = [self.player, self.partner, self.marker];
        if a.id == b.id || b.id == c.id || a.id == c.id || a.team != b.team || a.team == c.team {
            return Err("Đội hình trùng người hoặc sai đội.");
        }
        let demo = Self::demo(0);
        if [a.assignment, b.assignment, c.assignment]
            != [
                demo.player.assignment,
                demo.partner.assignment,
                demo.marker.assignment,
            ]
        {
            return Err("Bản thử chỉ hỗ trợ bộ vai ST, CAM, CB ở giữa.");
        }
        if self.version != VERSION
            || !(1..=15).contains(&self.minutes)
            || self.pressure > 100
            || self.composure > 100
            || self.frustration > 100
            || self.strengths.iter().flatten().any(|&v| v > 100)
            || self.score.iter().any(|&v| v > 99)
            || self.men.iter().any(|v| !(9..=11).contains(v))
            || [a, b, c].iter().any(|p| {
                [p.vision, p.passing, p.control, p.finishing, p.defence]
                    .iter()
                    .any(|&v| v > 100)
            })
        {
            return Err("Thông số ngoài phạm vi bản thử.");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Run,
    Support,
    Press,
    Cover,
    Cut,
    Flank,
    Shoot,
    Reset,
    Through,
    Hold,
    React(Reaction),
}

impl Action {
    pub fn label(self) -> &'static str {
        match self {
            Self::Run => "Chạy sâu · tốn sức, có thể không nhận được bóng",
            Self::Support => "Lùi làm tường · gần người chuyền, xa khung thành",
            Self::Press => "Áp sát · có thể đoạt bóng cao, để hở phía sau",
            Self::Cover => "Bọc lót · nhường khoảng trống trước mặt",
            Self::Cut => "Ngoặt vào trong · tiến gần cầu môn, dễ bị bắt bài",
            Self::Flank => "Xuống biên · ít bị kèm, góc sút hẹp",
            Self::Shoot => "Sút ngay · kết thúc đợt bóng",
            Self::Reset => "Trả về tuyến sau · giữ bóng, mất đà tấn công",
            Self::Through => "Chọc khe · mở cơ hội, có thể bị cắt",
            Self::Hold => "Che bóng · thêm thời gian quan sát, có thể mất khe",
            Self::React(r) => r.label(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    pub cue: &'static str,
    pub actions: Vec<Action>,
    pub preferred: Action,
}

/// Session nonce is allocated by the caller, never derived from the simulation seed.
/// A new session must use a fresh nonce even for the same input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    session: u64,
    fixture: FixtureId,
    revision: u16,
}

/// Full QA snapshot; only message, actor, time, score and stamina are display data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub ordinal: usize,
    pub minute: u8,
    pub tick: u8,
    pub possession: u16,
    pub home_ball: bool,
    pub zone: u8,
    pub lane: Side,
    pub actor: Option<ActorId>,
    pub score: [u8; 2],
    pub men: [u8; 2],
    pub stamina: u8,
    pub mind: [i32; 4],
    pub rng: u64,
    pub message: &'static str,
    pub decision: Option<Decision>,
    pub action: Option<Action>,
    phase: Phase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Build,
    Movement,
    Defend,
    AwaitPass(Gap, bool),
    Ball(Option<Gap>),
    Clash(Clash),
}

pub struct Trial {
    input: Input,
    token: Token,
    rng: GoatRng,
    now: u16,
    phase: Phase,
    waiting: Option<Decision>,
    events: Vec<Event>,
    possession: u16,
    home: bool,
    zone: u8,
    lane: Side,
    score: [u8; 2],
    men: [u8; 2],
    active: [bool; 2],
    yellows: [u8; 2],
    stamina: u8,
    mind: Headspace,
    memory: MarkerMemory<ActorId>,
}

impl Trial {
    pub fn new(input: Input, session: u64) -> Result<Self, &'static str> {
        input.validate()?;
        Ok(Self {
            token: Token {
                session,
                fixture: input.fixture,
                revision: 0,
            },
            rng: GoatRng::new(input.seed),
            now: 0,
            phase: Phase::Build,
            waiting: None,
            events: Vec::new(),
            possession: 1,
            home: true,
            zone: 2,
            lane: Side::Centre,
            score: input.score,
            men: input.men,
            active: [input.on_pitch, true],
            yellows: [0; 2],
            stamina: 100,
            mind: Headspace {
                frustration: input.frustration.into(),
                ..Headspace::new()
            },
            memory: MarkerMemory::default(),
            input,
        })
    }
    pub fn input(&self) -> &Input {
        &self.input
    }
    pub fn token(&self) -> Token {
        self.token
    }
    pub fn minute(&self) -> u8 {
        ((self.now / TICKS + 1) as u8).min(self.input.minutes)
    }
    pub fn score(&self) -> [u8; 2] {
        self.score
    }
    pub fn stamina(&self) -> u8 {
        self.stamina
    }
    pub fn events(&self) -> &[Event] {
        &self.events
    }
    pub fn rng_state(&self) -> u64 {
        self.rng.state()
    }
    pub fn waiting(&self) -> Option<&Decision> {
        self.waiting.as_ref()
    }
    pub fn finished(&self) -> bool {
        self.now == u16::from(self.input.minutes) * TICKS
    }

    /// Exclusive ownership spans the token check, state update and revision bump.
    pub fn advance(&mut self, token: Token) -> bool {
        if token != self.token || self.finished() || self.waiting.is_some() {
            return false;
        }
        self.token.revision += 1;
        loop {
            self.step();
            if self.waiting.is_some() {
                break;
            }
            self.complete_tick();
            if self.now.is_multiple_of(TICKS) {
                break;
            }
        }
        true
    }

    pub fn choose(&mut self, token: Token, action: Action) -> bool {
        if token != self.token
            || !self
                .waiting
                .as_ref()
                .is_some_and(|d| d.actions.contains(&action))
        {
            return false;
        }
        self.token.revision += 1;
        self.waiting = None;
        self.resolve(action);
        self.complete_tick();
        true
    }

    fn complete_tick(&mut self) {
        if self.now % TICKS == TICKS - 1 {
            self.mind.tick(Fixed::from_int(self.input.composure.into()));
            if self.minute() == self.input.minutes {
                self.log(None, "Hết đoạn thử.");
            }
        }
        self.now += 1;
    }

    fn log(&mut self, actor: Option<ActorId>, message: &'static str) {
        self.events.push(Event {
            ordinal: self.events.len() + 1,
            minute: self.minute(),
            tick: (self.now % TICKS + 1) as u8,
            possession: self.possession,
            home_ball: self.home,
            zone: self.zone,
            lane: self.lane,
            actor,
            score: self.score,
            men: self.men,
            stamina: self.stamina,
            mind: [
                self.mind.confidence,
                self.mind.nerves,
                self.mind.frustration,
                self.mind.flow,
            ],
            rng: self.rng.state(),
            message,
            decision: self.waiting.clone(),
            action: None,
            phase: self.phase,
        });
    }

    fn offer(&mut self, cue: &'static str, actions: Vec<Action>, preferred: Action) {
        // Labels encode distinct costs or tactical effects. Compare IDs, never button offsets.
        if !self.active[0] || actions.is_empty() {
            self.phase = Phase::Build;
            self.log(None, "Không có hành động khả thi.");
        } else if cue.is_empty() || actions.iter().all(|a| *a == actions[0]) {
            self.log(None, "Thiếu dấu hiệu hoặc chỉ còn một cách xử lý.");
            self.resolve(preferred);
        } else {
            debug_assert!(actions.contains(&preferred));
            self.waiting = Some(Decision {
                cue,
                actions,
                preferred,
            });
            self.log(Some(self.input.player.id), cue);
        }
    }
}
