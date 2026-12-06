//! AC10.1, AC10.3–5, AC-P01: exercise the shipped command in an empty directory.
use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

fn run(dir: &Path, args: &[&str], input: &str) -> (String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_goat-tui"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    let trace = String::from_utf8(out.stderr).unwrap();
    assert!(out.status.success(), "{trace}");
    assert!(std::fs::read_dir(dir).unwrap().next().is_none());
    (String::from_utf8(out.stdout).unwrap(), trace)
}

#[test]
fn replay_auto_choices_in_empty_directory() {
    let dir = std::env::temp_dir().join(format!("goat-p0-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    for variant in [
        vec![],
        vec!["--short", "--deep", "--pressure", "90"],
        vec!["--bench"],
    ] {
        let mut args = vec!["--match-trial", "--fast", "--trace"];
        args.extend(&variant);
        args.push("--auto");
        let (output, trace) = run(&dir, &args, "");
        assert_eq!(output.matches("Hết 15 phút ·").count(), 1);
        let mut choices = String::new();
        for line in trace.lines().filter_map(|l| l.strip_prefix("CHOICE ")) {
            choices.push_str("0\nf\nf\n");
            choices.push_str(line.split_whitespace().next().unwrap());
            choices.push('\n');
        }
        if variant.contains(&"--bench") {
            assert!(choices.is_empty() && output.contains("Không có lượt"));
        } else if variant.is_empty() {
            assert!(!choices.is_empty());
        }
        args.pop();
        let (_, replay) = run(&dir, &args, &choices);
        assert_eq!(trace, replay);
    }
    let (summary, _) = run(&dir, &["--promise-trial"], "2\n2\n");
    assert!(summary.contains("2/5"));
    std::fs::remove_dir(dir).unwrap();
}
