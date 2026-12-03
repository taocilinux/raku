//! End-to-end CLI tests for `raku-bench` (design §6.10).

use std::io::Write;
use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_raku-bench"))
}

struct Tmp(std::path::PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir =
            std::env::temp_dir().join(format!("raku-bench-test-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Tmp(dir)
    }

    fn path(&self, file: &str) -> std::path::PathBuf {
        self.0.join(file)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Write a scenario frames.jsonl with `n` frames of `cpu_ms`.
fn write_frames(path: &std::path::Path, scene: &str, n: u64, cpu_ms: f64) {
    let mut f = std::fs::File::create(path).unwrap();
    for i in 0..n {
        let t = i * 16_666_667;
        writeln!(
            f,
            r#"{{"seq":{i},"scene":"{scene}","target_vblank_ns":{t},"render_start_ns":{t},"cpu_ms":{cpu_ms},"gpu_ms":0.0,"presented_ns":{},"missed":false,"damage_px":100,"scanout":false,"tier":"T0"}}"#,
            t + 8_000_000
        )
        .unwrap();
    }
}

fn combined(out: std::process::Output) -> String {
    let mut s = String::from_utf8_lossy(&out.stdout).into_owned();
    s.push_str(&String::from_utf8_lossy(&out.stderr));
    s
}

#[test]
fn scenarios_lists_all_eight() {
    let out = bin().arg("scenarios").output().unwrap();
    assert!(out.status.success(), "{}", combined(out.clone()));
    let stdout = String::from_utf8_lossy(&out.stdout);
    for name in [
        "home-flick",
        "open-close",
        "switcher-scrub",
        "deck-pull",
        "search-type",
        "kbd-type",
        "rotate",
        "idle-60s",
    ] {
        assert!(stdout.contains(name), "missing {name} in {stdout}");
    }
}

#[test]
fn summarize_single_scenario_json() {
    let tmp = Tmp::new("summarize");
    let file = tmp.path("frames.jsonl");
    write_frames(&file, "rotate", 10, 4.0);
    let out = bin()
        .arg("summarize")
        .arg(&file)
        .arg("--scenario")
        .arg("rotate")
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", combined(out.clone()));
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("\"scenario\": \"rotate\""), "{stdout}");
    assert!(stdout.contains("\"frames\": 10"), "{stdout}");
    assert!(stdout.contains("\"p95_ms\": 4.0"), "{stdout}");
}

#[test]
fn summarize_bad_json_exits_65() {
    let tmp = Tmp::new("badjson");
    let file = tmp.path("frames.jsonl");
    std::fs::write(&file, "{not json}\n").unwrap();
    let out = bin().arg("summarize").arg(&file).output().unwrap();
    assert_eq!(out.status.code(), Some(65), "{}", combined(out));
}

#[test]
fn usage_error_exits_64() {
    let out = bin().arg("gate").output().unwrap(); // missing --runs
    assert_eq!(out.status.code(), Some(64), "{}", combined(out));
    let out = bin().arg("nope").output().unwrap();
    assert_eq!(out.status.code(), Some(64), "{}", combined(out));
}

#[test]
fn gate_pass_and_fail_codes() {
    let tmp = Tmp::new("gate");
    let good = tmp.path("good.jsonl");
    let bad = tmp.path("bad.jsonl");
    write_frames(&good, "rotate", 10, 4.0);
    write_frames(&bad, "rotate", 10, 40.0);

    let out = bin()
        .arg("gate")
        .arg("--runs")
        .arg(&good)
        .arg("--scenario")
        .arg("rotate")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", combined(out.clone()));

    let out = bin()
        .arg("gate")
        .arg("--runs")
        .arg(&bad)
        .arg("--scenario")
        .arg("rotate")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", combined(out.clone()));
    assert!(combined(out).contains("p95-over-budget"));
}

#[test]
fn gate_noisy_host_exits_2() {
    let tmp = Tmp::new("noisy");
    let good = tmp.path("good.jsonl");
    write_frames(&good, "rotate", 10, 4.0);
    let out = bin()
        .arg("gate")
        .arg("--runs")
        .arg(&good)
        .arg("--host-load")
        .arg("5.0")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2), "{}", combined(out.clone()));
    assert!(combined(out).contains("noisy-host"));
}

#[test]
fn baseline_save_then_gate_regression() {
    let tmp = Tmp::new("baseline");
    let run = tmp.path("run.jsonl");
    let baseline = tmp.path("baseline.json");
    write_frames(&run, "rotate", 10, 4.0);

    let out = bin()
        .arg("baseline")
        .arg("save")
        .arg("--device")
        .arg("vm-llvmpipe")
        .arg("--runs")
        .arg(&run)
        .arg("--out")
        .arg(&baseline)
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", combined(out));
    let saved = std::fs::read_to_string(&baseline).unwrap();
    assert!(saved.contains("\"device\": \"vm-llvmpipe\""), "{saved}");

    // same speed vs baseline → pass
    let out = bin()
        .arg("gate")
        .arg("--runs")
        .arg(&run)
        .arg("--baseline")
        .arg(&baseline)
        .arg("--scenario")
        .arg("rotate")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0), "{}", combined(out.clone()));

    // slower vs baseline (and still under 16.6 budget) → regression fail
    let slower = tmp.path("slower.jsonl");
    write_frames(&slower, "rotate", 10, 4.5);
    let out = bin()
        .arg("gate")
        .arg("--runs")
        .arg(&slower)
        .arg("--baseline")
        .arg(&baseline)
        .arg("--scenario")
        .arg("rotate")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1), "{}", combined(out.clone()));
    assert!(combined(out).contains("p95-regression"));
}

#[test]
fn scenario_check_accepts_canonical_toml() {
    let tmp = Tmp::new("scenario");
    let file = tmp.path("rotate.toml");
    std::fs::write(
        &file,
        "name = \"rotate\"\ndescription = \"10 rotations\"\nactions = 10\n",
    )
    .unwrap();
    let out = bin().arg("scenario-check").arg(&file).output().unwrap();
    assert!(out.status.success(), "{}", combined(out.clone()));
    assert!(combined(out).contains("\"name\": \"rotate\""));
}

#[test]
fn canonical_scenario_files_all_validate() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../bench/scenarios");
    let mut count = 0;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "toml") {
            let out = bin().arg("scenario-check").arg(&path).output().unwrap();
            assert!(
                out.status.success(),
                "{}: {}",
                path.display(),
                combined(out)
            );
            count += 1;
        }
    }
    assert_eq!(
        count,
        8,
        "expected 8 canonical scenarios in {}",
        dir.display()
    );
}
