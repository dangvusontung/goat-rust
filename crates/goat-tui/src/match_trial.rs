//! Presentation only. All choices (including automatic ones) come from Rust match rules.
use goat_match::flow::{Input, Style, Trial};
use std::io::{self, Write};
use std::time::{Duration, Instant};

const HELP: &str = "goat-tui --match-trial [--seed N] [--short] [--deep] [--pressure 0..100]
    [--bench] [--fast] [--auto] [--trace] [--feedback]
Mặc định đá trực diện trước hàng thủ dâng cao. --short chọn phối hợp ngắn,
--deep cho đối thủ lùi sâu, --bench theo dõi từ ghế dự bị.
--fast tua thời gian chờ, --auto giao mọi lựa chọn cho máy.
--trace xuất nhật ký QA ra stderr, --feedback hỏi cảm nhận khi hết đoạn.";

fn read_line(prompt: &str) -> Result<Option<String>, String> {
    print!("{prompt} ");
    io::stdout().flush().map_err(|e| e.to_string())?;
    let mut line = String::new();
    let n = io::stdin()
        .read_line(&mut line)
        .map_err(|e| e.to_string())?;
    Ok((n != 0).then(|| line.trim().to_owned()))
}

pub fn run(mut args: impl Iterator<Item = String>) -> Result<(), String> {
    let (mut fast, mut auto, mut trace, mut feedback) = (false, false, false, false);
    let (mut short, mut deep, mut bench) = (false, false, false);
    let mut seed = 42;
    let mut pressure = None;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--help" => {
                println!("{HELP}");
                return Ok(());
            }
            "--fast" => fast = true,
            "--auto" => auto = true,
            "--trace" => trace = true,
            "--feedback" => feedback = true,
            "--short" => short = true,
            "--deep" => deep = true,
            "--bench" => bench = true,
            "--seed" => {
                seed = args
                    .next()
                    .and_then(|s| s.parse().ok())
                    .ok_or("Seed không hợp lệ")?
            }
            "--pressure" => {
                pressure = Some(
                    args.next()
                        .and_then(|s| s.parse::<u8>().ok())
                        .filter(|p| *p <= 100)
                        .ok_or("Sức ép phải từ 0 đến 100")?,
                )
            }
            _ => return Err(format!("Tham số không hợp lệ {arg}\n{HELP}")),
        }
    }
    let mut input = Input::demo(seed);
    input.style = if short { Style::Short } else { Style::Direct };
    input.high_line = !deep;
    input.on_pitch = !bench;
    if let Some(p) = pressure {
        input.pressure = p;
    }
    println!(
        "Thử 15 phút · {} · seed {seed} · {} · hàng thủ {} · sức ép {}/100",
        if bench { "dự bị" } else { "tiền đạo" },
        if short {
            "phối hợp ngắn"
        } else {
            "trực diện"
        },
        if deep { "lùi sâu" } else { "dâng cao" },
        input.pressure
    );
    // Each trial is a separate process, with no externally queued intents.
    let mut trial = Trial::new(input, 1)?;
    if trace {
        eprintln!("INPUT {:?}", trial.input());
    }
    let mut cursor = 0;
    let mut previous = None;
    let mut minute = 0;
    let mut since = Instant::now();
    let mut waits = Vec::new();
    loop {
        for e in &trial.events()[cursor..] {
            if trace {
                eprintln!("EVENT {e:?}");
            }
            let visible = (e.message, e.score, e.men, e.stamina, e.actor);
            if fast && e.decision.is_none() && e.actor.is_none() && previous == Some(visible) {
                continue;
            }
            previous = Some(visible);
            let actor = match e.actor {
                Some(id) if id == trial.input().player.id => "Bạn · ",
                Some(id) if id == trial.input().partner.id => "Đồng đội · ",
                Some(id) if id == trial.input().marker.id => "Người kèm · ",
                _ => "",
            };
            println!(
                "{}' · {}–{} · sức {} · {actor}{}",
                e.minute, e.score[0], e.score[1], e.stamina, e.message
            );
        }
        cursor = trial.events().len();
        if trial.finished() {
            break;
        }
        if trial.minute() > minute {
            minute = trial.minute();
            if !fast {
                std::thread::sleep(Duration::from_millis(600));
                println!("── Phút {minute} ──");
            }
        }
        let token = trial.token();
        if let Some(d) = trial.waiting() {
            // The final event already contains the cue.
            for (i, a) in d.actions.iter().enumerate() {
                println!("  {}. {}", i + 1, a.label());
            }
            waits.push(since.elapsed().as_secs_f64());
            let selected = if auto {
                d.preferred
            } else {
                loop {
                    let Some(line) =
                        read_line("Chọn số · a tự chọn lượt này · f đổi tốc độ · q thoát >")?
                    else {
                        return Ok(());
                    };
                    match line.as_str() {
                        "q" => return Ok(()),
                        "a" => break d.preferred,
                        "f" => {
                            fast = !fast;
                            println!(
                                "{}",
                                if fast {
                                    "Tua nhanh"
                                } else {
                                    "Tốc độ thường"
                                }
                            );
                            continue;
                        }
                        _ => {}
                    }
                    if let Some(a) = line
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| i.checked_sub(1))
                        .and_then(|i| d.actions.get(i))
                    {
                        break *a;
                    }
                    println!("Lựa chọn không hợp lệ.");
                }
            };
            since = Instant::now();
            let index = d
                .actions
                .iter()
                .position(|a| *a == selected)
                .ok_or("Lượt không hợp lệ")?
                + 1;
            if trace {
                eprintln!(
                    "CHOICE {index} {:?} {:?} {:?} {}",
                    d.actions,
                    selected,
                    d.cue,
                    trial.rng_state()
                );
            }
            if !trial.choose(token, selected) {
                return Err("Lượt đã thay đổi".into());
            }
        } else if !trial.advance(token) {
            return Err("Không thể tiến trận".into());
        }
    }
    let tail = since.elapsed().as_secs_f64();
    let [home, away] = trial.score();
    println!(
        "Hết 15 phút · {home}–{away} · sức {} · {} lượt",
        trial.stamina(),
        waits.len()
    );
    if trace {
        eprintln!("END {home} {away} {}", trial.rng_state());
    }
    if let Some((first, gaps)) = waits.split_first_mut() {
        println!("Chờ lượt đầu {first:.2}s · từ lượt cuối đến hết đoạn {tail:.2}s");
        if !gaps.is_empty() {
            gaps.sort_by(f64::total_cmp);
            let n = gaps.len();
            let median = (gaps[(n - 1) / 2] + gaps[n / 2]) / 2.0;
            println!(
                "Giữa các lượt · trung vị {median:.2}s · lâu nhất {:.2}s",
                gaps[n - 1]
            );
        }
    } else {
        println!("Không có lượt · theo dõi {tail:.2}s");
    }
    if feedback {
        for question in [
            "Dấu hiệu nào giúp bạn hiểu vì sao trận dừng, hoặc khó nhận ra?",
            "Lựa chọn nào làm đổi pha tiếp theo? Bạn muốn thử lại nhánh nào?",
        ] {
            let Some(answer) = read_line(question)? else {
                break;
            };
            println!("Phản hồi · {answer}");
        }
    }
    Ok(())
}
