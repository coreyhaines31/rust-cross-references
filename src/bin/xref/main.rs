//! The `xref` command: prints the TSK cross references for one verse.

mod args;

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use args::{Args, Command};
use xref::{Entry, Index, LoadError, Reference, Verse, flatten, reference_count};

/// Found cross references.
const EXIT_OK: u8 = 0;
/// The reference is valid, but TSK lists nothing for it (or the verse does not exist).
const EXIT_NONE: u8 = 1;
/// Bad input: an unknown book, a malformed reference, or a bad option.
const EXIT_USAGE: u8 = 2;
/// The data file is missing or damaged.
const EXIT_DATA: u8 = 3;

/// The file name of the bundled data, looked for under `data/`.
const DATA_FILE: &str = "tsk.tsv.gz";

const SOURCE: &str = "Treasury of Scripture Knowledge";

fn main() -> ExitCode {
    let argv = std::env::args_os()
        .skip(1)
        .map(|a| a.to_string_lossy().into_owned());
    let mut stdout = io::stdout().lock();
    let mut stderr = io::stderr().lock();
    // A closed output pipe is not worth a different status, so write errors are ignored.
    let status = match args::parse(argv) {
        Ok(Command::Run(args)) => run(&args, &mut stdout, &mut stderr),
        Ok(Command::Help) => {
            let _ = stdout.write_all(args::HELP.as_bytes());
            EXIT_OK
        }
        Ok(Command::Version) => {
            let _ = writeln!(stdout, "{}", env!("CARGO_PKG_VERSION"));
            EXIT_OK
        }
        Err(e) => {
            let _ = writeln!(stderr, "{e}");
            EXIT_USAGE
        }
    };
    let _ = stdout.flush();
    ExitCode::from(status)
}

/// Runs `xref` with parsed arguments, writing to `out` and `err`, and returns the exit status.
fn run(args: &Args, out: &mut impl Write, err: &mut impl Write) -> u8 {
    let mut refuse = |code: &str, message: &str, status: u8| {
        let _ = writeln!(err, "xref: {message}");
        if args.json {
            let _ = writeln!(
                out,
                "{{\"error\":{{\"code\":{},\"message\":{}}}}}",
                json_string(code),
                json_string(message)
            );
        }
        status
    };
    let joined = args.reference.join(" ");
    let query = joined.trim_ascii();
    if query.is_empty() {
        return refuse(
            "bad_reference",
            "give a verse reference, such as \"John 3:16\"",
            EXIT_USAGE,
        );
    }
    if args.limit == Some(0) {
        return refuse("bad_limit", "--limit must be at least 1", EXIT_USAGE);
    }
    let v = match Verse::parse(query) {
        Ok(v) => v,
        Err(e) => return refuse("bad_reference", &e.to_string(), EXIT_USAGE),
    };
    let Some(path) = data_path(args.data.as_deref()) else {
        let message = format!("cannot find data/{DATA_FILE}; pass --data PATH or set XREF_DATA");
        return refuse("no_data", &message, EXIT_DATA);
    };
    let shown = path.display();
    let idx = match Index::load(&path) {
        Ok(idx) => idx,
        Err(LoadError::Io(_)) => {
            return refuse("no_data", &format!("cannot read {shown}"), EXIT_DATA);
        }
        Err(LoadError::BadData(e)) => {
            let message = format!("{shown}:{}: {}", e.line, e.reason);
            return refuse("bad_data", &message, EXIT_DATA);
        }
    };
    let limit = args.limit.map(|n| usize::try_from(n).unwrap_or(usize::MAX));
    let entries = match idx.lookup(v, limit) {
        Ok(entries) => entries,
        Err(e) => {
            let message = format!("{shown}:{}: {}", e.line, e.reason);
            return refuse("bad_data", &message, EXIT_DATA);
        }
    };
    let text = if args.json {
        format!("{}\n", json_result(query, v, &entries))
    } else if entries.is_empty() {
        String::new()
    } else if args.flat {
        flat_text(&entries, args.osis)
    } else {
        grouped_text(v, &entries, args.osis)
    };
    if entries.is_empty() {
        let _ = writeln!(err, "xref: TSK lists no cross references for {v}");
    }
    let _ = out.write_all(text.as_bytes());
    if entries.is_empty() {
        EXIT_NONE
    } else {
        EXIT_OK
    }
}

/// Where to read the data: `explicit` when given, else `$XREF_DATA`, else the first
/// `data/tsk.tsv.gz` that exists in the current directory, beside the program, or one
/// directory above it. `None` when there is none.
fn data_path(explicit: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = explicit {
        return Some(PathBuf::from(p));
    }
    if let Some(p) = std::env::var_os("XREF_DATA").filter(|p| !p.is_empty()) {
        return Some(PathBuf::from(p));
    }
    let mut candidates = vec![Path::new("data").join(DATA_FILE)];
    if let Ok(exe) = std::env::current_exe() {
        let dir = exe.parent().unwrap_or(Path::new("."));
        candidates.push(dir.join("data").join(DATA_FILE));
        let up = dir.parent().unwrap_or(Path::new("."));
        candidates.push(up.join("data").join(DATA_FILE));
    }
    candidates.into_iter().find(|c| c.exists())
}

/// The default text output: a heading, then one line per TSK entry.
fn grouped_text(v: Verse, entries: &[Entry], osis: bool) -> String {
    let n = reference_count(entries);
    let noun = if n == 1 {
        "cross reference"
    } else {
        "cross references"
    };
    let mut out = format!("{v}: {n} {noun} ({SOURCE})\n");
    for e in entries {
        let names: Vec<String> = e.references.iter().map(|r| show(r, osis)).collect();
        out.push_str(&format!("  {}: {}\n", e.entry, names.join("; ")));
    }
    out
}

/// One reference per line.
fn flat_text(entries: &[Entry], osis: bool) -> String {
    flatten(entries)
        .iter()
        .map(|r| show(r, osis) + "\n")
        .collect()
}

fn show(r: &Reference, osis: bool) -> String {
    if osis { r.osis() } else { r.to_string() }
}

// The JSON result, with the same keys in the same order as blood-cross-references.
fn json_result(query: &str, v: Verse, entries: &[Entry]) -> String {
    let items: Vec<String> = entries
        .iter()
        .map(|e| {
            let refs: Vec<String> = e.references.iter().map(json_reference).collect();
            format!(
                "{{\"entry\":{},\"references\":[{}]}}",
                e.entry,
                refs.join(",")
            )
        })
        .collect();
    format!(
        "{{\"query\":{},\"verse\":{{\"display\":{},\"osis\":{},\"book\":{},\"chapter\":{},\"verse\":{}}},\"source\":{},\"count\":{},\"entries\":[{}]}}",
        json_string(query),
        json_string(&v.to_string()),
        json_string(&v.osis()),
        v.book,
        v.chapter,
        v.verse,
        json_string(SOURCE),
        reference_count(entries),
        items.join(",")
    )
}

fn json_reference(r: &Reference) -> String {
    format!(
        "{{\"display\":{},\"osis\":{},\"book\":{},\"chapter\":{},\"verse\":{},\"end_chapter\":{},\"end_verse\":{}}}",
        json_string(&r.to_string()),
        json_string(&r.osis()),
        r.book,
        r.chapter,
        r.verse,
        r.end_chapter,
        r.end_verse
    )
}

// `s` as a JSON string: quotes, backslashes and control characters escaped, the rest as is.
fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => out.push_str(&format!("\\u{:04x}", u32::from(c))),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    // Runs with `args`, returning the status, standard output and standard error. Tests run
    // from the package root, so the bundled data/tsk.tsv.gz is found there.
    fn run_capture(args: Args) -> (u8, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(&args, &mut out, &mut err);
        let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
        (status, text(out), text(err))
    }

    fn args(reference: &str) -> Args {
        Args {
            reference: vec![reference.to_string()],
            data: Some("data/tsk.tsv.gz".into()),
            ..Args::default()
        }
    }

    #[test]
    fn run_prints_grouped_references_and_exits_0() {
        let (status, out, err) = run_capture(args("John 3:16"));
        assert_eq!(status, EXIT_OK);
        assert_eq!(err, "");
        let lines: Vec<&str> = out.lines().collect();
        assert_eq!(lines.len(), 4);
        assert_eq!(
            lines[0],
            "John 3:16: 17 cross references (Treasury of Scripture Knowledge)"
        );
        assert_eq!(
            lines[3],
            "  3: John 3:15; Matthew 9:13; 1 Timothy 1:15; 1 Timothy 1:16"
        );
        let (_, one, _) = run_capture(Args {
            limit: Some(1),
            osis: true,
            ..args("John 3:16")
        });
        assert_eq!(
            one,
            "John 3:16: 1 cross reference (Treasury of Scripture Knowledge)\n  1: Luke.2.14\n"
        );
    }

    #[test]
    fn run_prints_a_flat_limited_list() {
        let a = Args {
            limit: Some(3),
            flat: true,
            ..args("Ps 23:1")
        };
        assert_eq!(
            run_capture(a),
            (
                EXIT_OK,
                "Psalms 79:13\nPsalms 80:1\nIsaiah 40:11\n".into(),
                String::new()
            )
        );
        let o = Args {
            limit: Some(2),
            flat: true,
            osis: true,
            ..args("Gen 1:1")
        };
        let (status, out, _) = run_capture(o);
        assert_eq!(status, EXIT_OK);
        assert_eq!(out, "Prov.8.22-Prov.8.24\nProv.16.4\n");
    }

    #[test]
    fn run_prints_json() {
        let a = Args {
            json: true,
            limit: Some(2),
            ..args("Gen 1:1")
        };
        let (status, out, _) = run_capture(a);
        assert_eq!(status, EXIT_OK);
        assert_eq!(
            out,
            concat!(
                r#"{"query":"Gen 1:1","verse":{"display":"Genesis 1:1","osis":"Gen.1.1","book":1,"chapter":1,"verse":1},"#,
                r#""source":"Treasury of Scripture Knowledge","count":2,"entries":[{"entry":2,"references":["#,
                r#"{"display":"Proverbs 8:22-24","osis":"Prov.8.22-Prov.8.24","book":20,"chapter":8,"verse":22,"end_chapter":8,"end_verse":24},"#,
                r#"{"display":"Proverbs 16:4","osis":"Prov.16.4","book":20,"chapter":16,"verse":4,"end_chapter":16,"end_verse":4}]}]}"#,
                "\n"
            )
        );
    }

    #[test]
    fn run_refuses_bad_input_with_status_2() {
        let (status, out, err) = run_capture(args("Hezekiah 1:1"));
        assert_eq!(status, EXIT_USAGE);
        assert_eq!(out, "");
        assert_eq!(err, "xref: \"Hezekiah 1:1\": unknown book \"Hezekiah\"\n");
        assert_eq!(run_capture(args("   ")).0, EXIT_USAGE);
        assert_eq!(run_capture(args("John 3")).0, EXIT_USAGE);
        let zero = run_capture(Args {
            limit: Some(0),
            ..args("John 3:16")
        });
        assert_eq!(zero.0, EXIT_USAGE);
        assert_eq!(zero.2, "xref: --limit must be at least 1\n");
        let (status, out, _) = run_capture(Args {
            json: true,
            ..args("John 99:1")
        });
        assert_eq!(status, EXIT_USAGE);
        assert_eq!(
            out,
            "{\"error\":{\"code\":\"bad_reference\",\"message\":\"\\\"John 99:1\\\": John has 21 chapters, not 99\"}}\n"
        );
    }

    #[test]
    fn run_exits_1_when_tsk_lists_nothing() {
        let (status, out, err) = run_capture(args("Ps 23:7"));
        assert_eq!(status, EXIT_NONE);
        assert_eq!(out, "");
        assert_eq!(err, "xref: TSK lists no cross references for Psalms 23:7\n");
        // JSON still prints the empty result.
        let (status, out, _) = run_capture(Args {
            json: true,
            ..args("Ps 23:7")
        });
        assert_eq!(status, EXIT_NONE);
        assert!(out.ends_with("\"count\":0,\"entries\":[]}\n"), "{out}");
    }

    #[test]
    fn run_exits_3_when_the_data_file_is_missing() {
        let a = Args {
            data: Some("no/such/file.tsv.gz".into()),
            json: true,
            ..args("John 3:16")
        };
        let (status, out, err) = run_capture(a);
        assert_eq!(status, EXIT_DATA);
        assert_eq!(err, "xref: cannot read no/such/file.tsv.gz\n");
        assert_eq!(
            out,
            "{\"error\":{\"code\":\"no_data\",\"message\":\"cannot read no/such/file.tsv.gz\"}}\n"
        );
    }

    #[test]
    fn json_strings_escape_quotes_and_control_characters_only() {
        assert_eq!(
            json_string("a\"b\\c\n\r\t\u{8}\u{c}\u{1}\u{1f}/é\u{7f}"),
            "\"a\\\"b\\\\c\\n\\r\\t\\b\\f\\u0001\\u001f/é\u{7f}\""
        );
    }
}
