//! Private app storage, one immutable report per played match until undo.
use goat_match::pitch2d::{
    report::{Incident, Record, Totals},
    Batch, Match,
};
use serde_json::Value;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

fn report_path(dir: &str, id: &str) -> Result<PathBuf, String> {
    if id.is_empty() || id.len() > 80 || !id.bytes().all(|b| b.is_ascii_digit() || b == b'-') {
        return Err("Invalid match ID".into());
    }
    Ok(Path::new(dir).join(format!("{id}.json")))
}

// Newly generated IDs are two positive decimal numbers. Older archive names
// are accepted by report_path for reading only.
pub fn validate_resume_id(id: &str) -> Result<(), String> {
    let (time, session) = id.split_once('-').ok_or("Invalid resume match ID")?;
    if [time, session].iter().any(|part| {
        part.starts_with('0') || !part.bytes().all(|c| c.is_ascii_digit())
            || part.parse::<u64>().is_err()
    }) {
        return Err("Invalid resume match ID".into());
    }
    Ok(())
}

fn check_retry(dir: &str, id: &str, report: &Value) -> Result<String, String> {
    let raw = load(dir, id)?;
    let existing: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    let conflict = "Match ID already belongs to a different report";
    if existing["id"] != id || existing["version"] != report["version"] {
        return Err(conflict.into());
    }
    if existing == *report {
        return Ok(raw);
    }
    // A cross-platform retry can have different recorded coordinates and
    // state digest. Check *both* by full replay. Every other field, including
    // the complete input stream and kickoff, must already be identical.
    let saved = existing.as_object().ok_or(conflict)?;
    let current = report.as_object().ok_or(conflict)?;
    if existing["version"] != 2 || existing["initial"].get("portable_math").is_some()
        || !existing["details"].is_object()
        || !existing["actions"].is_array()
        || !existing["digest"].is_string()
        || saved.len() != current.len()
        || saved.iter().any(|(key, value)| match current.get(key) {
            None => true,
            Some(other) => {
                !matches!(key.as_str(), "actions" | "details" | "digest") && value != other
            }
        })
    {
        return Err(conflict.into());
    }
    // Restart spots in details also depend on the historical distance kernel.
    // Only accept exact output from one complete run for each report.
    replay(&existing, id).map_err(|e| format!("{conflict}: {e}"))?;
    replay(report, id).map_err(|e| format!("{conflict}: {e}"))?;
    Ok(raw)
}

// Keep the lock inode in place so waiters and new writers always lock the
// same file. Closing the handle also releases the lock after process death.
#[cfg(target_os = "android")]
fn lock_exclusive(file: &fs::File) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    loop {
        // SAFETY: file owns this descriptor throughout the blocking call.
        // Android std returns Unsupported for File::lock. Bionic exposes flock.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } == 0 {
            return Ok(());
        }
        let error = std::io::Error::last_os_error();
        if error.kind() != std::io::ErrorKind::Interrupted {
            return Err(error);
        }
    }
}

#[cfg(not(target_os = "android"))]
fn lock_exclusive(file: &fs::File) -> std::io::Result<()> {
    file.lock()
}

fn io_step(step: &'static str) -> impl FnOnce(std::io::Error) -> String {
    move |error| format!("Pitch history {step}: {error}")
}

fn lock_history(dir: &str) -> Result<fs::File, String> {
    fs::create_dir_all(dir).map_err(io_step("create directory"))?;
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(Path::new(dir).join(".history.lock"))
        .map_err(io_step("open lock file"))?;
    lock_exclusive(&lock).map_err(io_step("lock"))?;
    Ok(lock)
}

fn sync_history(_dir: &str) -> Result<(), String> {
    #[cfg(unix)]
    fs::File::open(_dir)
        .map_err(io_step("open directory"))?
        .sync_all()
        .map_err(io_step("sync directory"))?;
    Ok(())
}

/// A retry returns the original validated report, without rewriting its bytes.
pub fn save(dir: &str, id: &str, report: &Value) -> Result<Option<String>, String> {
    let legacy = report_path(dir, id)?;
    let path = legacy.with_extension("pitch");
    let _lock = lock_history(dir)?;
    // Only one writer can own this temporary path. Remove interrupted writes.
    let tmp = path.with_extension("tmp");
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_step("remove stale temporary file")(e)),
    }
    if path.try_exists().map_err(io_step("check report"))?
        || legacy.try_exists().map_err(io_step("check legacy report"))?
    {
        let original = check_retry(dir, id, report)?;
        sync_history(dir)?;
        return Ok(Some(original));
    }
    let raw = serde_json::to_vec(report).map_err(|e| e.to_string())?;
    let publish = || -> Result<(), String> {
        let mut file = fs::File::create_new(&tmp).map_err(io_step("create temporary file"))?;
        file.write_all(b"GP02").map_err(io_step("write header"))?;
        file.write_all(&miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3)).map_err(io_step("write report"))?;
        file.flush().map_err(io_step("flush report"))?;
        file.sync_all().map_err(io_step("sync report"))?;
        drop(file);
        fs::rename(&tmp, &path).map_err(io_step("rename report"))
    };
    if let Err(e) = publish() {
        let _ = fs::remove_file(&tmp);
        return Err(e);
    }
    sync_history(dir)?;
    Ok(None)
}

pub fn load(dir: &str, id: &str) -> Result<String, String> {
    let legacy = report_path(dir, id)?;
    match fs::read(legacy.with_extension("pitch")) {
        Ok(bytes) => {
            let compressed = bytes
                .strip_prefix(b"GP02")
                .ok_or("Unsupported pitch history encoding")?;
            let raw = miniz_oxide::inflate::decompress_to_vec_zlib(compressed)
                .map_err(|_| "Invalid compressed history")?;
            String::from_utf8(raw).map_err(|e| e.to_string())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::read_to_string(legacy).map_err(|e| e.to_string())
        }
        Err(e) => Err(e.to_string()),
    }
}

/// Reject inconsistent display data before Flutter opens the saved report.
/// Read-only archives predate replay checkpoints and remain viewable.
pub fn load_verified(dir: &str, id: &str) -> Result<String, String> {
    let raw = load(dir, id)?;
    let mut report: Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;
    match report["version"].as_u64() {
        Some(2..=4) => {
            replay(&report, id)?;
            Ok(raw)
        }
        Some(1) => {
            // A relabelled replay must not take the unverified archive path.
            if ["digest", "initial", "commands"].iter().any(|k| report.get(k).is_some()) {
                return Err("Replay fields in legacy archive".into());
            }
            prepare_archive(&mut report)?;
            Ok(report.to_string())
        }
        _ => Err("Unsupported report version".into()),
    }
}

fn validate_names(report: &Value) -> Result<usize, String> {
    let names = report["names"].as_array().ok_or("Missing report names")?;
    if !(22..=52).contains(&names.len()) || !names.iter().all(Value::is_string) {
        return Err("Invalid report names".into());
    }
    Ok(names.len())
}

// Some read-only v1 files contain just totals and actions. Supply the display
// fields that the Flutter timeline reads, without rewriting the archive.
fn prepare_archive(report: &mut Value) -> Result<(), String> {
    serde_json::from_value::<[Totals; 2]>(report["teams"].clone())
        .map_err(|_| "Invalid archive totals")?;
    if report.get("names").is_none() {
        report["names"] = (1..=36).map(|i| Value::String(format!("Player {i}"))).collect();
    }
    let count = validate_names(report)?;
    let mut half = 13500;
    for value in report["actions"].as_array().ok_or("Missing archive actions")? {
        let r: Record = serde_json::from_value(value.clone()).map_err(|_| "Invalid archive action")?;
        let receiver = r.execution.and_then(|e| e.receiver);
        if r.team > 1 || [r.actor, r.controller, receiver].into_iter().flatten().any(|id| id >= count) {
            return Err("Invalid archive player".into());
        }
        match r.incident {
            Incident::HalfTime => half = r.tick,
            Incident::Substitution { outgoing, incoming } if outgoing >= count || incoming >= count => {
                return Err("Invalid archive substitution".into());
            }
            Incident::PassCompleted if r.actor.is_none() => return Err("Missing passer".into()),
            _ => {}
        }
    }
    if report.get("firstHalfTicks").is_none() {
        report["firstHalfTicks"] = half.into();
    }
    if !report["firstHalfTicks"].as_u64().is_some_and(|n| n > 0)
        || report.get("clockScale").is_some_and(|v| !matches!(v.as_u64(), Some(1 | 30)))
        || report.get("deadSpans").is_some_and(|v| serde_json::from_value::<Vec<[usize; 2]>>(v.clone()).is_err())
    {
        return Err("Invalid archive clock".into());
    }
    // Auxiliary delivery and restart metadata is only verified by v2 replay.
    report.as_object_mut().unwrap().remove("details");
    Ok(())
}

pub fn list(dir: &str) -> Result<String, String> {
    if !Path::new(dir).exists() {
        return Ok("[]".to_owned());
    }
    let mut ids = Vec::new();
    for entry in fs::read_dir(dir).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if matches!(
            path.extension().and_then(|v| v.to_str()),
            Some("pitch" | "json")
        ) {
            if let Some(id) = path.file_stem().and_then(|v| v.to_str()) {
                if report_path(dir, id).is_ok() {
                    ids.push(id.to_owned());
                }
            }
        }
    }
    ids.sort_by(|a, b| b.cmp(a));
    ids.dedup();
    serde_json::to_string(&ids).map_err(|e| e.to_string())
}

/// Only manual inputs accepted at a guarded cursor enter the live journal.
pub(crate) fn live_command(tick: usize, seq: usize, tap: &Value) -> Value {
    serde_json::json!({
        "tick":tick, "effectiveTick":tick + 1, "seq":seq, "source":"manual", "tap":tap
    })
}

/// Replay each live sample, letting the engine resolve its own decisions.
/// Stoppages can span multiple frames but advance the guarded turn only once.
/// A journal may end on a returned cursor, never inside one of those spans.
pub(crate) fn replay_live(
    game: &mut Match,
    commands: &[Value],
    stop: Option<usize>,
) -> Result<(Batch, u64), String> {
    let mut batch = game.advance_live_tap(None)?;
    let mut turn = 0;
    let mut cursor = 0;
    loop {
        let tick = batch.end_tick.ok_or("Missing live cursor")?;
        if stop == Some(tick) || (batch.finished && stop.is_none()) {
            if cursor != commands.len() {
                return Err("Unconsumed live commands".into());
            }
            return Ok((batch, turn));
        }
        if batch.finished || stop.is_some_and(|end| tick > end) {
            return Err("Invalid live restore cursor".into());
        }
        let tap = match commands.get(cursor) {
            Some(command) if command["tick"] == tick => {
                let tap = command.get("tap").ok_or("Missing replay tap")?;
                if *command != live_command(tick, cursor + 1, tap) {
                    return Err("Invalid live command".into());
                }
                cursor += 1;
                Some(tap)
            }
            Some(command) if command["tick"].as_u64().is_none_or(|t| t < tick as u64) => {
                return Err("Invalid live command order".into());
            }
            _ => None,
        };
        batch = game.advance_live_tap(tap)?;
        if batch.end_tick.is_none_or(|next| next <= tick)
            || (tap.is_some() && batch.tap_accepted != Some(true))
        {
            return Err("Live replay diverged".into());
        }
        turn += 1;
    }
}

/// Re-run the committed commands against the original kick-off checkpoint.
/// Batch boundaries mirror the version-two bridge so stoppage commands use the same cursor.
pub fn replay(report: &Value, id: &str) -> Result<Match, String> {
    let version = report["version"].as_u64();
    if !matches!(version, Some(2..=4)) {
        return Err("Unsupported replay version".into());
    }
    if report["id"] != id {
        return Err("Replay match ID mismatch".into());
    }
    if version == Some(4) {
        return replay_once(report);
    }
    let commands = report["commands"].as_array().ok_or("Missing commands")?;
    for cmd in commands {
        let fields = cmd.as_object().ok_or("Invalid replay command")?;
        let pick = fields.len() == 2 && fields.contains_key("pick");
        let sub = fields.len() == 3 && cmd["substitute"].is_u64() && cmd["reserve"].is_u64();
        let moment = version == Some(3) && fields.len() == 3
            && cmd["moment"].is_object() && cmd["digest"].is_string();
        if !cmd["tick"].is_u64() || !(pick || sub || moment) {
            return Err("Invalid replay command".into());
        }
    }
    let native = replay_once(report);
    if native.is_ok() || version == Some(3) || report["initial"].get("portable_math").is_some() {
        return native;
    }
    // GP02 predates the arithmetic marker. Replay a fresh copy for each
    // historical norm. Never mix a digest from one run with another's events.
    for android in [true, false] {
        let result = goat_match::pitch2d::with_legacy_hypot(android, || replay_once(report));
        if result.is_ok() {
            return result;
        }
    }
    native
}

fn replay_once(report: &Value) -> Result<Match, String> {
    let count = validate_names(report)?;
    let initial = &report["initial"];
    let reserves = initial["bench"]["entries"].as_array().ok_or("Missing replay bench")?;
    if count != 22 + reserves.len()
        || initial["k"] != 0
        || initial.get("moment_spans").is_some()
        || initial["training"] != false
        || initial["team"].as_u64().is_none_or(|n| n > 1)
        || initial["controlled"].as_u64().is_none_or(|n| n >= 22)
        || (!initial["owner"].is_null() && initial["owner"].as_u64().is_none_or(|n| n >= 22))
        || initial["lost_ticks"] != serde_json::json!([0, 0])
    {
        return Err("Invalid replay kickoff".into());
    }
    let mut game: Match =
        serde_json::from_value(report["initial"].clone()).map_err(|e| e.to_string())?;
    if !matches!(game.clock_scale(), 1 | 30) {
        return Err("Invalid replay clock".into());
    }
    let commands = report["commands"].as_array().ok_or("Missing commands")?;
    if game.is_live_tap() != (report["version"] == 4) {
        return Err("Replay mode mismatch".into());
    }
    if game.is_live_tap() {
        if game.clock_scale() != 30 || initial["bounded"] != true
            || initial["portable_math"] != true || initial["mobile_rules"] != true
            || initial["controlled"] != 9 || initial["kickoff_pass_from"] != 0
            || !initial["live_tap"]["active"].is_null() || report.get("momentSpans").is_some()
            || !report["details"].is_object() || !report["deadSpans"].is_array()
        {
            return Err("Invalid live checkpoint".into());
        }
        replay_live(&mut game, commands, None)?;
    } else {
        replay_decisions(&mut game, commands)?;
    }
    verify_result(report, &mut game)?;
    Ok(game)
}

fn replay_decisions(game: &mut Match, commands: &[Value]) -> Result<(), String> {
    let mut cursor = 0;
    let next_tick = |index: usize| commands.get(index).and_then(|c| c["tick"].as_u64());
    let mut state = game.headless_batch_until(None, next_tick(cursor))?;
    while !state.1 {
        let tick = state.0;
        if let Some(command) = commands.get(cursor).filter(|c| c["tick"] == tick) {
            cursor += 1;
            if let Some(slot) = command["substitute"].as_u64() {
                game.substitute(
                    slot as usize,
                    command["reserve"].as_u64().ok_or("Missing reserve")? as usize,
                )?;
                continue;
            }
            if let Some(result) = command.get("moment") {
                game.begin_moment()?;
                let ack = game.resolve_moment(result)?;
                let end_tick = ack["endTick"].as_u64().ok_or("Missing replay moment end tick")?;
                if command["digest"] != game.state_digest().map_err(|e| e.to_string())? {
                    return Err("Replay moment checkpoint mismatch".into());
                }
                state = (end_tick as usize, ack["finished"] == true);
                continue;
            }
            let pick = command.get("pick").ok_or("Missing pick")?;
            state = game.headless_batch_until(Some(pick), next_tick(cursor))?;
        } else {
            if !game.can_continue() {
                return Err(format!("Missing decision at tick {tick}"));
            }
            state = game.headless_batch_until(None, next_tick(cursor))?;
        }
    }
    if cursor != commands.len() {
        return Err("Commands after full time".into());
    }
    Ok(())
}

fn verify_result(report: &Value, game: &mut Match) -> Result<(), String> {
    if report["firstHalfTicks"] != game.first_half_ticks()
        || report.get("clockScale").map_or(1, |v| v.as_u64().unwrap_or(0)) != game.clock_scale() as u64
        || report.get("deadSpans").is_some_and(|v| *v != serde_json::json!(game.dead_spans()))
    {
        return Err("Replay clock mismatch".into());
    }
    if report["version"] == 3
        && (game.moment_spans().is_empty() || report["momentSpans"] != serde_json::json!(game.moment_spans()))
    {
        return Err("Replay moment clock mismatch".into());
    }
    let digest = if let Some(details) = report.get("details") {
        if details != &game.report_details() {
            return Err("Replay action detail mismatch".into());
        }
        game.state_digest()
    } else {
        game.original_report_digest()
    }
    .map_err(|e| e.to_string())?;
    if report["digest"] != digest {
        return Err("Replay state digest mismatch".into());
    }
    // The digest covers the simulated state, not the separately stored UI fields.
    if report["teams"] != serde_json::json!(game.totals()) {
        return Err("Replay team totals mismatch".into());
    }
    let actions = report["actions"]
        .as_array()
        .ok_or("Missing replay actions")?;
    // Compare one action at a time to avoid a second full JSON timeline on mobile.
    if actions.len() != game.records().len()
        || actions
            .iter()
            .zip(game.records())
            .any(|(saved, record)| saved != &serde_json::json!(record))
    {
        return Err("Replay action mismatch".into());
    }
    Ok(())
}

pub fn retract(dir: &str, id: &str) -> Result<(), String> {
    let path = report_path(dir, id)?.with_extension("pitch");
    let _lock = lock_history(dir)?;
    match fs::remove_file(path) {
        Ok(()) => sync_history(dir),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod publication_tests {
    use super::*;
    use serde_json::json;
    use std::{process::Command, time::Duration};

    #[test]
    fn two_processes_publish_only_one_report() {
        const ID: &str = "42-1";
        let report = |tag: &str| {
            json!({"id":ID,"version":2,"digest":tag,"initial":{"seed":42},"names":[]})
        };
        if let Ok(dir) = std::env::var("GOAT_HISTORY_RACE_DIR") {
            let tag = std::env::var("GOAT_HISTORY_RACE_TAG").unwrap();
            let path = Path::new(&dir);
            fs::write(path.join(format!("{tag}.ready")), b"").unwrap();
            let result = save(&dir, ID, &report(&tag));
            fs::write(path.join(tag), result.err().unwrap_or_default()).unwrap();
            return;
        }

        let path = std::env::temp_dir().join(format!("goat-publish-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let dir = path.to_str().unwrap();
        let lock = lock_history(dir).unwrap();
        let tmp = path.join("42-1.tmp");
        fs::write(&tmp, b"unfinished").unwrap();
        let tags = ["left", "right"];
        let children = tags.map(|tag| {
            Command::new(std::env::current_exe().unwrap())
                .args(["--exact", "pitch_history::publication_tests::two_processes_publish_only_one_report"])
                .env("GOAT_HISTORY_RACE_DIR", dir)
                .env("GOAT_HISTORY_RACE_TAG", tag)
                .spawn().unwrap()
        });
        let ready = || tags.iter().all(|tag| path.join(format!("{tag}.ready")).exists());
        for _ in 0..500 {
            if ready() { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(ready());
        assert_eq!(fs::read(&tmp).unwrap(), b"unfinished");
        drop(lock);
        for mut child in children {
            assert!(child.wait().unwrap().success());
        }
        let saved: Value = serde_json::from_str(&load(dir, ID).unwrap()).unwrap();
        for tag in tags {
            let error = fs::read_to_string(path.join(tag)).unwrap();
            if saved["digest"] == tag {
                assert!(error.is_empty());
            } else {
                assert!(error.contains("different report"));
            }
        }
        assert!(!tmp.exists());
        let file = path.join("42-1.pitch");
        let bytes = fs::read(&file).unwrap();
        save(dir, ID, &saved).unwrap();
        assert_eq!(fs::read(file).unwrap(), bytes);
        assert_eq!(list(dir).unwrap(), json!([ID]).to_string());
        fs::remove_dir_all(path).unwrap();
    }
}
