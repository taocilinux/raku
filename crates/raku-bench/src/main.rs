//! `raku-bench` — summarise + gate `frames.jsonl` bench logs (design §6.10).
//!
//! Portable replacement for `scripts/bench/summarize.py` + `gate.py`; all
//! logic is `raku-core::bench`. See `docs/external/bench.md`.
//!
//! ```text
//! raku-bench summarize FILE [--scenario NAME] [--wakeups N]
//! raku-bench gate --runs A[,B,C...] [--scenario NAME]... [--baseline F]
//!                 [--tolerance X] [--host-load X] [--kbd-preedit-p95-ms X]
//! raku-bench baseline save --device NAME --runs A[,B,C...] [--tolerance X]
//!                          [--unix-ns N] [--out FILE]
//! raku-bench scenarios [--dir DIR]
//! raku-bench scenario-check FILE.toml
//! ```
//!
//! Exit: `summarize`/`scenarios`/`scenario-check` 0 ok, 64 usage, 65 data.
//! `gate`: 0 pass, 1 fail, 2 noisy host, 64 usage, 65 data.

use std::process::ExitCode;

use raku_core::bench::{
    self, Baseline, BenchError, DEFAULT_TOLERANCE, FrameRecord, GateVerdict, Scenario,
    ScenarioFile, Summary,
};

const USAGE: &str = "raku-bench <command> [args]

commands:
  summarize FILE [--scenario NAME] [--wakeups N]
  gate --runs A[,B,C...] [--scenario NAME]... [--baseline FILE]
       [--tolerance X] [--host-load X] [--kbd-preedit-p95-ms X]
  baseline save --device NAME --runs A[,B,C...] [--tolerance X] [--unix-ns N] [--out FILE]
  scenarios [--dir DIR]
  scenario-check FILE.toml

exits: gate 0 pass / 1 fail / 2 noisy host / 64 usage / 65 data";

const EX_USAGE: u8 = 64;
const EX_DATAERR: u8 = 65;

/// CLI error with a process exit code.
struct CliError {
    code: u8,
    msg: String,
}

impl CliError {
    fn usage(msg: impl Into<String>) -> CliError {
        CliError {
            code: EX_USAGE,
            msg: msg.into(),
        }
    }

    fn data(msg: impl Into<String>) -> CliError {
        CliError {
            code: EX_DATAERR,
            msg: msg.into(),
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h")
        && args.first().map(String::as_str) != Some("help")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    match run(&args) {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("raku-bench: {}", e.msg);
            if e.code == EX_USAGE {
                eprintln!("\n{USAGE}");
            }
            ExitCode::from(e.code)
        }
    }
}

fn run(args: &[String]) -> Result<u8, CliError> {
    let Some(cmd) = args.first() else {
        return Err(CliError::usage("no command"));
    };
    let rest = &args[1..];
    match cmd.as_str() {
        "summarize" => cmd_summarize(rest),
        "gate" => cmd_gate(rest),
        "baseline" => cmd_baseline(rest),
        "scenarios" => cmd_scenarios(rest),
        "scenario-check" => cmd_scenario_check(rest),
        "--help" | "-h" | "help" => {
            println!("{USAGE}");
            Ok(0)
        }
        other => Err(CliError::usage(format!("unknown command '{other}'"))),
    }
}

// ---------------------------------------------------------------------------
// tiny arg parsing
// ---------------------------------------------------------------------------

struct Args {
    positional: Vec<String>,
    flags: Vec<(String, String)>,    // --key value
    repeated: Vec<(String, String)>, // repeatable --key value
}

fn parse_args(
    args: &[String],
    value_flags: &[&str],
    repeated_flags: &[&str],
) -> Result<Args, CliError> {
    let mut out = Args {
        positional: Vec::new(),
        flags: Vec::new(),
        repeated: Vec::new(),
    };
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(name) = a.strip_prefix("--") {
            let (name, inline_val) = match name.split_once('=') {
                Some((n, v)) => (n.to_string(), Some(v.to_string())),
                None => (name.to_string(), None),
            };
            if value_flags.contains(&name.as_str()) || repeated_flags.contains(&name.as_str()) {
                let val = match inline_val {
                    Some(v) => v,
                    None => {
                        i += 1;
                        args.get(i)
                            .cloned()
                            .ok_or_else(|| CliError::usage(format!("--{name} needs a value")))?
                    }
                };
                if repeated_flags.contains(&name.as_str()) {
                    out.repeated.push((name, val));
                } else {
                    out.flags.push((name, val));
                }
            } else {
                return Err(CliError::usage(format!("unknown flag --{name}")));
            }
        } else {
            out.positional.push(a.clone());
        }
        i += 1;
    }
    Ok(out)
}

impl Args {
    fn get(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn all(&self, name: &str) -> Vec<&str> {
        self.repeated
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    fn f64(&self, name: &str) -> Result<Option<f64>, CliError> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => v
                .parse::<f64>()
                .map(Some)
                .map_err(|_| CliError::usage(format!("--{name}: not a number: {v}"))),
        }
    }

    fn u64(&self, name: &str) -> Result<Option<u64>, CliError> {
        match self.get(name) {
            None => Ok(None),
            Some(v) => v
                .parse::<u64>()
                .map(Some)
                .map_err(|_| CliError::usage(format!("--{name}: not an integer: {v}"))),
        }
    }
}

// ---------------------------------------------------------------------------
// io
// ---------------------------------------------------------------------------

fn read_frames(path: &str) -> Result<Vec<FrameRecord>, CliError> {
    let text =
        std::fs::read_to_string(path).map_err(|e| CliError::data(format!("read {path}: {e}")))?;
    bench::parse_frames_jsonl(&text).map_err(|e| CliError::data(format!("{path}: {e}")))
}

fn read_text(path: &str) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| CliError::data(format!("read {path}: {e}")))
}

/// Parse `--runs a.jsonl,b.jsonl,c.jsonl` (comma-split; repeatable).
fn read_runs(runs: &[&str]) -> Result<Vec<Vec<FrameRecord>>, CliError> {
    let mut out = Vec::new();
    for r in runs {
        for part in r.split(',').filter(|p| !p.is_empty()) {
            out.push(read_frames(part.trim())?);
        }
    }
    Ok(out)
}

fn print_json<T: serde::Serialize>(v: &T) -> Result<(), CliError> {
    let s = serde_json::to_string_pretty(v).map_err(|e| CliError::data(e.to_string()))?;
    println!("{s}");
    Ok(())
}

fn bench_err(path: &str, e: BenchError) -> CliError {
    CliError::data(format!("{path}: {e}"))
}

// ---------------------------------------------------------------------------
// commands
// ---------------------------------------------------------------------------

fn cmd_summarize(args: &[String]) -> Result<u8, CliError> {
    let a = parse_args(args, &["scenario", "wakeups"], &[])?;
    let Some(file) = a.positional.first() else {
        return Err(CliError::usage("summarize: FILE required"));
    };
    let frames = read_frames(file)?;
    let wakeups = a.u64("wakeups")?;

    match a.get("scenario") {
        Some(name) => {
            let mut s = bench::summarize(name, &frames);
            s.wakeups = wakeups;
            print_json(&s)?;
        }
        None => {
            let mut list: Vec<Summary> = bench::scenarios_in(&frames)
                .iter()
                .map(|n| bench::summarize(n, &frames))
                .collect();
            if let Some(w) = wakeups {
                // wakeups are per-window; attach to every scenario summary
                for s in &mut list {
                    s.wakeups = Some(w);
                }
            }
            print_json(&list)?;
        }
    }
    Ok(0)
}

fn cmd_gate(args: &[String]) -> Result<u8, CliError> {
    let a = parse_args(
        args,
        &["baseline", "tolerance", "host-load", "kbd-preedit-p95-ms"],
        &["runs", "scenario"],
    )?;
    let runs_arg = a.all("runs");
    if runs_arg.is_empty() {
        return Err(CliError::usage("gate: --runs A[,B,C...] required"));
    }
    let runs = read_runs(&runs_arg)?;
    let scenario_filter: Vec<String> = a.all("scenario").iter().map(|s| s.to_string()).collect();

    let baseline = match a.get("baseline") {
        Some(path) => Some(Baseline::parse(&read_text(path)?).map_err(|e| bench_err(path, e))?),
        None => None,
    };

    let verdict: GateVerdict = bench::check_gate_runs(
        &runs,
        baseline.as_ref(),
        a.f64("tolerance")?,
        a.f64("host-load")?,
        a.f64("kbd-preedit-p95-ms")?,
        &scenario_filter,
    );
    let code = verdict.exit.code();
    print_json(&verdict)?;
    Ok(code)
}

fn cmd_baseline(args: &[String]) -> Result<u8, CliError> {
    if args.first().map(String::as_str) != Some("save") {
        return Err(CliError::usage("baseline: expected `baseline save ...`"));
    }
    let a = parse_args(
        &args[1..],
        &["device", "tolerance", "unix-ns", "out"],
        &["runs"],
    )?;
    let device = a
        .get("device")
        .ok_or_else(|| CliError::usage("baseline save: --device required"))?
        .to_string();
    let runs_arg = a.all("runs");
    if runs_arg.is_empty() {
        return Err(CliError::usage("baseline save: --runs required"));
    }
    let runs = read_runs(&runs_arg)?;
    let tolerance = a.f64("tolerance")?.unwrap_or(DEFAULT_TOLERANCE);
    let unix_ns = a.u64("unix-ns")?.unwrap_or(0);

    let baseline = Baseline::from_runs(&device, unix_ns, &runs, tolerance);
    let json = baseline
        .to_json()
        .map_err(|e| CliError::data(e.to_string()))?;
    match a.get("out") {
        Some(path) => {
            if let Some(parent) = std::path::Path::new(path)
                .parent()
                .filter(|p| !p.as_os_str().is_empty())
            {
                std::fs::create_dir_all(parent)
                    .map_err(|e| CliError::data(format!("mkdir {}: {e}", parent.display())))?;
            }
            std::fs::write(path, format!("{json}\n"))
                .map_err(|e| CliError::data(format!("write {path}: {e}")))?;
            eprintln!("wrote {path}");
        }
        None => println!("{json}"),
    }
    Ok(0)
}

fn cmd_scenarios(args: &[String]) -> Result<u8, CliError> {
    let a = parse_args(args, &["dir"], &[])?;
    // canonical list from raku-core, always available
    let mut names: Vec<String> = Scenario::ALL.iter().map(|s| s.name().to_string()).collect();
    // or scenario files found on disk
    if let Some(dir) = a.get("dir") {
        let mut found = Vec::new();
        for entry in
            std::fs::read_dir(dir).map_err(|e| CliError::data(format!("read_dir {dir}: {e}")))?
        {
            let entry = entry.map_err(|e| CliError::data(e.to_string()))?;
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "toml")
                && let Some(stem) = path.file_stem().and_then(|s| s.to_str())
            {
                found.push(stem.to_string());
            }
        }
        found.sort();
        names = found;
    }
    print_json(&names)?;
    Ok(0)
}

fn cmd_scenario_check(args: &[String]) -> Result<u8, CliError> {
    let a = parse_args(args, &[], &[])?;
    let Some(file) = a.positional.first() else {
        return Err(CliError::usage("scenario-check: FILE.toml required"));
    };
    let text = read_text(file)?;
    let parsed = ScenarioFile::parse(&text).map_err(|e| bench_err(file, e))?;
    print_json(&parsed)?;
    Ok(0)
}
