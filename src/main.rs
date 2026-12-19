// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
#![deny(clippy::all)]
//! sigmaos-grub-configurator — /etc/default/grub parser, validator, and atomic editor.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: sigmaos-grub-configurator <command> [args]\n\
commands:\n\
  parse <file>                 print parsed KEY=VALUE pairs\n\
  get <file> <key>             read one key (exits 1 if missing)\n\
  set <file> <key> <value>     atomically set KEY=\"value\"\n\
  validate <file>              validate timeout, default entry, and quote balance\n\
  render-default               print default SigmaOS /etc/default/grub";

fn strip_quotes(v: &str) -> &str {
    let t = v.trim();
    if t.len() >= 2
        && ((t.starts_with('"') && t.ends_with('"')) || (t.starts_with('\'') && t.ends_with('\'')))
    {
        &t[1..t.len() - 1]
    } else {
        t
    }
}

fn parse_grub_default(text: &str) -> Result<BTreeMap<String, String>, String> {
    let mut map = BTreeMap::new();
    for (idx, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, v)) = line.split_once('=') else {
            return Err(format!(
                "line {}: expected KEY=VALUE, got '{line}'",
                idx + 1
            ));
        };
        let key = k.trim();
        if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return Err(format!("line {}: invalid key '{key}'", idx + 1));
        }
        let vt = v.trim();
        if (vt.starts_with('"') && !vt.ends_with('"'))
            || (vt.starts_with('\'') && !vt.ends_with('\''))
        {
            return Err(format!("line {}: unterminated quote for {key}", idx + 1));
        }
        map.insert(key.to_string(), strip_quotes(vt).to_string());
    }
    Ok(map)
}

fn validate_map(map: &BTreeMap<String, String>) -> Result<(), String> {
    if let Some(timeout) = map.get("GRUB_TIMEOUT") {
        let t: i32 = timeout
            .parse()
            .map_err(|_| format!("invalid GRUB_TIMEOUT '{timeout}'"))?;
        if t < -1 {
            return Err(format!("GRUB_TIMEOUT {t} must be >= -1"));
        }
    }
    if let Some(def) = map.get("GRUB_DEFAULT") {
        if def.trim().is_empty() {
            return Err("GRUB_DEFAULT must not be empty".to_string());
        }
    }
    Ok(())
}

fn atomic_write(path: &Path, content: &str) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let tmp = parent.join(format!(
        ".{}.tmp.{}",
        path.file_name().and_then(|s| s.to_str()).unwrap_or("grub"),
        std::process::id()
    ));
    fs::write(&tmp, content).map_err(|e| format!("{}: {e}", tmp.display()))?;
    fs::rename(&tmp, path).map_err(|e| format!("rename to {}: {e}", path.display()))?;
    Ok(())
}

fn set_key(path: &Path, key: &str, value: &str) -> Result<(), String> {
    if key.is_empty() || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("invalid key '{key}'"));
    }
    let existing = if path.exists() {
        fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?
    } else {
        String::new()
    };
    let escaped = value.replace('"', "\\\"");
    let mut lines = Vec::new();
    let mut replaced = false;
    for raw in existing.lines() {
        if let Some((k, _)) = raw.trim().split_once('=') {
            if k.trim() == key {
                lines.push(format!("{key}=\"{escaped}\""));
                replaced = true;
                continue;
            }
        }
        lines.push(raw.to_string());
    }
    if !replaced {
        lines.push(format!("{key}=\"{escaped}\""));
    }
    let out = format!("{}\n", lines.join("\n"));
    atomic_write(path, &out)
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    }
    match args[0].as_str() {
        "-h" | "--help" => {
            println!("{USAGE}");
            ExitCode::SUCCESS
        }
        "render-default" => {
            println!("GRUB_DEFAULT=\"0\"");
            println!("GRUB_TIMEOUT=\"5\"");
            println!("GRUB_TIMEOUT_STYLE=\"menu\"");
            println!("GRUB_DISTRIBUTOR=\"SigmaOS\"");
            println!("GRUB_CMDLINE_LINUX_DEFAULT=\"quiet splash\"");
            println!("GRUB_CMDLINE_LINUX=\"\"");
            ExitCode::SUCCESS
        }
        "parse" => {
            let Some(file) = args.get(1) else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            let text = match fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {file}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match parse_grub_default(&text) {
                Ok(map) => {
                    for (k, v) in map {
                        println!("{k}={v}");
                    }
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "get" => {
            if args.len() != 3 {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            let text = match fs::read_to_string(&args[1]) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {}: {e}", args[1]);
                    return ExitCode::FAILURE;
                }
            };
            match parse_grub_default(&text) {
                Ok(map) => match map.get(&args[2]) {
                    Some(v) => {
                        println!("{v}");
                        ExitCode::SUCCESS
                    }
                    None => ExitCode::FAILURE,
                },
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "set" => {
            if args.len() != 4 {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            }
            match set_key(Path::new(&args[1]), &args[2], &args[3]) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        "validate" => {
            let Some(file) = args.get(1) else {
                eprintln!("{USAGE}");
                return ExitCode::from(2);
            };
            let text = match fs::read_to_string(file) {
                Ok(t) => t,
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {file}: {e}");
                    return ExitCode::FAILURE;
                }
            };
            match parse_grub_default(&text).and_then(|m| validate_map(&m)) {
                Ok(()) => {
                    println!("valid: {file}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("sigmaos-grub-configurator: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        other => {
            eprintln!("sigmaos-grub-configurator: unknown command: {other}");
            eprintln!("{USAGE}");
            ExitCode::from(2)
        }
    }
}
