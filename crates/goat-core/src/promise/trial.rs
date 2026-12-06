//! Synthetic fixtures and player-facing text for the isolated C02 trial.
use super::*;
use crate::{
    positions::PrimaryPosition,
    team::{Assignment, FixtureId, Participant, Side, Stint},
};

pub fn offer() -> Offer {
    Offer {
        contract_id: 1,
        actor: ActorId(1),
        club: 1,
        years: 2,
        preferred: RoleId::CompleteForward,
        flexible_salary: 100_000,
        promised_salary: 90_000,
    }
}

pub fn fixtures() -> impl Iterator<Item = Summary> {
    let terms = offer();
    let team = TeamId::Club(terms.club);
    let forward = Assignment {
        position: PrimaryPosition::ST,
        side: Side::Centre,
        role: terms.preferred,
    };
    let wing = Assignment {
        position: PrimaryPosition::W,
        side: Side::Left,
        role: RoleId::Winger,
    };
    (1..=9).map(move |number| {
        let eligibility = match number {
            1 => Eligibility::Injured,
            3 => Eligibility::Suspended,
            _ => Eligibility::Available,
        };
        let stint = |from, until, assignment| Stint {
            from,
            until,
            assignment,
        };
        let played = match number {
            1 | 3 | 7 => vec![],
            2 => vec![
                stint(0, 20, forward),
                stint(20, 40, wing),
                stint(40, 90, forward),
            ],
            5 | 8 => vec![stint(89, 90, forward)],
            _ => vec![stint(0, 90, wing)],
        };
        Summary {
            id: FixtureId {
                season: 1,
                competition: 1,
                number,
            },
            official: true,
            teams: [team, TeamId::Club(2)],
            whistle: 90,
            roster: [(
                terms.actor,
                Participant {
                    team,
                    eligibility,
                    planned: Some(forward),
                    played,
                },
            )]
            .into(),
            contributions: vec![],
        }
    })
}

pub const CANCEL: &str = "Đã hủy. Chưa ký, không có cam kết.";
pub const INVALID: &str = "Lựa chọn không hợp lệ. Hãy chọn lại.";
pub const QUIT: &str = "Đã dừng bản thử. Không lưu dữ liệu.";
pub const SIGN_PROMPT: &str = "Ký gói [1] hoặc [2], [q] hủy";
pub const FULFILLED: &str = "Hoàn thành cam kết.";
pub const EXIT: &str = "Đã yêu cầu ra đi miễn phạt. Chưa có bên mua, bạn vẫn ở CLB.";
pub const FLEXIBLE: &str = "Gói linh hoạt không theo dõi cam kết.";

pub fn preview(o: &Offer) -> String {
    format!("Thử hợp đồng · CLB {} · {} năm · số liệu giả định, chỉ trong RAM\n\
        [1] Linh hoạt · {} €/năm · không cam kết vai\n\
        [2] Cam kết · {} €/năm · giảm {} €/năm · vai sở trường khi ký {}\n\
        Cần thực chơi đúng vai trong {TARGET}/{WINDOW} trận chính thức kế tiếp của CLB.\n\
        Bỏ trận chấn thương hoặc treo giò lúc chốt đội hình. Đủ sức nhưng ngồi ngoài vẫn tính.\n\
        Nếu thất hứa, xin đi miễn phạt hoặc gia hạn một lần thêm {EXTENSION} trận đủ điều kiện. Không bảo đảm có bên mua.",
        o.club, o.years, o.flexible_salary, o.promised_salary,
        o.flexible_salary.saturating_sub(o.promised_salary), o.preferred.name())
}

pub fn signed(c: &Contract) -> String {
    format!("Đã ký · {} €/năm", c.salary())
}

pub fn receipt(number: u32, credit: Credit, p: Progress) -> String {
    let reason = match credit {
        Credit::Inactive => "không có cam kết đang chạy",
        Credit::Unofficial => "bỏ qua trận không chính thức",
        Credit::OtherTeam => "bỏ qua trận của đội khác",
        Credit::Injured => "bỏ qua do chấn thương",
        Credit::Suspended => "bỏ qua do treo giò",
        Credit::Unused => "đủ điều kiện nhưng ngồi ngoài",
        Credit::OtherRole => "ra sân ở vai khác",
        Credit::CorrectRole => "đã chơi đúng vai",
        Credit::Duplicate => "đã ghi nhận trước đó",
    };
    format!(
        "Trận {number} · {reason} · {}/{} đúng vai/đủ điều kiện · cửa sổ {} trận",
        p.met,
        p.eligible,
        p.limit()
    )
}

pub fn breach_prompt(p: Progress) -> String {
    let extend = if p.can_extend() {
        format!(", [2] thêm {EXTENSION} trận")
    } else {
        String::new()
    };
    format!("CLB thất hứa. [1] xin đi miễn phạt{extend}, [q] dừng")
}
