//! Private app storage, one atomically replaced report per played match.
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

pub fn save(dir: &str, id: &str, report: &Value) -> Result<(), String> {
    let path = report_path(dir, id)?.with_extension("pitch");
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("tmp");
    let mut file = fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let raw = serde_json::to_vec(report).map_err(|e| e.to_string())?;
    file.write_all(b"GP02")
        .and_then(|_| file.write_all(&miniz_oxide::deflate::compress_to_vec_zlib(&raw, 3)))
        .map_err(|e| e.to_string())?;
    file.flush()
        .and_then(|_| file.sync_all())
        .map_err(|e| e.to_string())?;
    fs::rename(tmp, path).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    fs::File::open(dir)
        .and_then(|d| d.sync_all())
        .map_err(|e| e.to_string())?;
    Ok(())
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

/// Re-run the committed commands against the original kick-off checkpoint.
/// Batch boundaries mirror the version-two bridge so stoppage commands use the same cursor.
pub fn replay(
    report: &Value,
) -> Result<
    (
        Vec<goat_match::pitch2d::report::Record>,
        [goat_match::pitch2d::report::Totals; 2],
    ),
    String,
> {
    use goat_match::pitch2d::Match;
    if report["version"] != 2 {
        return Err("Unsupported replay version".into());
    }
    let mut game: Match =
        serde_json::from_value(report["initial"].clone()).map_err(|e| e.to_string())?;
    let commands = report["commands"].as_array().ok_or("Missing commands")?;
    let mut cursor = 0;
    let mut state = game.headless_batch(None)?;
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
            state = game.headless_batch(Some(command.get("pick").ok_or("Missing pick")?))?;
        } else {
            if !game.can_continue() {
                return Err(format!("Missing decision at tick {tick}"));
            }
            state = game.headless_batch(None)?;
        }
    }
    if cursor != commands.len() {
        return Err("Commands after full time".into());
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
    Ok((game.records().to_vec(), game.totals().clone()))
}

pub fn retract(dir: &str, id: &str) -> Result<(), String> {
    let path = report_path(dir, id)?.with_extension("pitch");
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}
