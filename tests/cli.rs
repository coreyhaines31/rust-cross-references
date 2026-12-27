//! Runs the built `xref` binary: help, usage errors and where it finds the data.

use std::path::Path;
use std::process::{Command, Output};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

fn xref(args: &[&str], cwd: &Path, data_env: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_xref"));
    cmd.args(args).current_dir(cwd).env_remove("XREF_DATA");
    if let Some(value) = data_env {
        cmd.env("XREF_DATA", value);
    }
    cmd.output().expect("xref runs")
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn help_and_version_print_to_stdout_and_exit_0() {
    let help = xref(&["--help"], Path::new(ROOT), None);
    assert_eq!(help.status.code(), Some(0));
    let out = text(&help.stdout);
    assert!(out.starts_with("Look up Treasury of Scripture Knowledge cross references"));
    assert!(out.contains("Usage: xref [OPTIONS] [REFERENCE]...\n"));
    assert!(out.ends_with("3 data missing or damaged.\n"));
    let version = xref(&["-V"], Path::new(ROOT), None);
    assert_eq!(text(&version.stdout), "0.1.0\n");
}

#[test]
fn usage_errors_go_to_stderr_with_status_2_even_with_json() {
    let out = xref(
        &["--json", "--lim", "3", "John 3:16"],
        Path::new(ROOT),
        None,
    );
    assert_eq!(out.status.code(), Some(2));
    assert_eq!(text(&out.stdout), "");
    assert_eq!(
        text(&out.stderr),
        "error: unexpected argument '--lim' found\n\n  tip: a similar argument exists: '--limit'\n\n\
         Usage: xref [OPTIONS] [REFERENCE]...\n\nFor more information, try '--help'.\n"
    );
}

#[test]
fn the_data_comes_from_xref_data_or_the_current_directory() {
    let elsewhere = std::env::temp_dir();
    let bundled = format!("{ROOT}/data/tsk.tsv.gz");
    let found = xref(&["-n", "1", "John 3:16"], &elsewhere, Some(&bundled));
    assert_eq!(found.status.code(), Some(0));
    assert_eq!(
        text(&found.stdout),
        "John 3:16: 1 cross reference (Treasury of Scripture Knowledge)\n  1: Luke 2:14\n"
    );
    // An empty XREF_DATA is ignored, so the current directory's data/ is used.
    let here = xref(&["--flat", "-n", "1", "Gen 1:1"], Path::new(ROOT), Some(""));
    assert_eq!(text(&here.stdout), "Proverbs 8:22-24\n");
    // The test binary's directories hold no data/ either.
    let missing = xref(&["John 3:16"], &elsewhere, None);
    assert_eq!(missing.status.code(), Some(3));
    assert_eq!(
        text(&missing.stderr),
        "xref: cannot find data/tsk.tsv.gz; pass --data PATH or set XREF_DATA\n"
    );
    let unreadable = xref(&["John 3:16"], Path::new(ROOT), Some("no/such/file"));
    assert_eq!(unreadable.status.code(), Some(3));
    assert_eq!(text(&unreadable.stderr), "xref: cannot read no/such/file\n");
}
