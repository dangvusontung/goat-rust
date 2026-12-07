//! Isolated RAM trial. Never enters the career loop or opens save slots.
use goat_core::promise::{trial, Package, Status};
use std::io::{self, BufRead, Write};

pub fn run() {
    if let Err(error) = play(&mut io::stdin().lock(), &mut io::stdout().lock()) {
        eprintln!("{error}");
    }
}

fn ask(input: &mut impl BufRead, out: &mut impl Write, prompt: &str) -> io::Result<String> {
    writeln!(out, "{prompt}")?;
    out.flush()?;
    let mut line = String::new();
    if input.read_line(&mut line)? == 0 {
        return Ok("q".into());
    }
    Ok(line.trim().to_lowercase())
}

fn play(input: &mut impl BufRead, out: &mut impl Write) -> io::Result<()> {
    let offer = trial::offer();
    writeln!(out, "{}", trial::preview(&offer))?;
    let package = loop {
        match ask(input, out, trial::SIGN_PROMPT)?.as_str() {
            "1" => break Package::Flexible,
            "2" => break Package::Promised,
            "q" | "0" => return writeln!(out, "{}", trial::CANCEL),
            _ => writeln!(out, "{}", trial::INVALID)?,
        }
    };
    let mut contract = offer.sign(package).expect("valid trial offer");
    writeln!(out, "{}", trial::signed(&contract))?;
    if contract.progress().is_none() {
        return writeln!(out, "{}", trial::FLEXIBLE);
    }
    for fixture in trial::fixtures() {
        let credit = contract.record(&fixture).expect("valid trial fixture");
        let progress = contract.progress().expect("signed promise");
        writeln!(
            out,
            "{}",
            trial::receipt(fixture.id.number, credit, progress)
        )?;
        match progress.status {
            Status::Fulfilled => return writeln!(out, "{}", trial::FULFILLED),
            Status::Breached => loop {
                match ask(input, out, &trial::breach_prompt(progress))?.as_str() {
                    "1" => {
                        contract.request_exit().expect("breach");
                        return writeln!(out, "{}", trial::EXIT);
                    }
                    "2" if progress.can_extend() => {
                        contract.extend().expect("extension available");
                        break;
                    }
                    "q" | "0" => return writeln!(out, "{}", trial::QUIT),
                    _ => writeln!(out, "{}", trial::INVALID)?,
                }
            },
            _ => (),
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn c02_all_branches_and_eof() {
        for (commands, expected) in [
            ("q", trial::CANCEL),
            ("", trial::CANCEL),
            ("1", trial::FLEXIBLE),
            ("2\n", trial::QUIT),
            ("2\n1", trial::EXIT),
            ("bad\n2\n?\n2", trial::FULFILLED),
        ] {
            let mut out = vec![];
            play(&mut commands.as_bytes(), &mut out).unwrap();
            let view = String::from_utf8(out).unwrap();
            assert!(view.contains(expected));
            if expected == trial::FULFILLED || expected == trial::EXIT {
                assert!(view.contains("2/5"));
            }
        }
    }
}
