//! The command line: options, help text and usage errors, worded the way clap 4 words them
//! (as blood-cross-references does).

use std::fmt;

/// The parsed command line of a run.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Args {
    /// The words of the verse reference.
    pub reference: Vec<String>,
    pub json: bool,
    pub limit: Option<u64>,
    pub flat: bool,
    pub osis: bool,
    pub data: Option<String>,
}

/// What the command line asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Run(Args),
    Help,
    Version,
}

/// A command line that cannot be run. Its text is the sentence after "error: ".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UsageError(pub String);

pub const USAGE: &str = "Usage: xref [OPTIONS] [REFERENCE]...";

impl fmt::Display for UsageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "error: {}\n\n{USAGE}\n\nFor more information, try '--help'.",
            self.0
        )
    }
}

pub const HELP: &str = "\
Look up Treasury of Scripture Knowledge cross references for a Bible verse. Prints references only.

Usage: xref [OPTIONS] [REFERENCE]...

Arguments:
  [REFERENCE]...  The verse, such as \"John 3:16\" or \"1 Jn 4:8\"

Options:
      --json         Print JSON instead of text
  -n, --limit <N>    Print at most N references, in TSK order
      --flat         Print one reference per line, without entry numbers
      --osis         Print OSIS references, such as Rom.5.8
      --data <PATH>  Read TSK data from PATH (.tsv or .tsv.gz)
  -h, --help         Print help
  -V, --version      Print version

Examples:
  xref \"John 3:16\"
  xref --json \"Gen 1:1\"
  xref --limit 10 \"Ps 23:1\"

Data file: --data PATH, else the XREF_DATA environment variable, else data/tsk.tsv.gz
in the current directory, beside the program, or one directory above it.

Exit status: 0 found, 1 none for that verse, 2 bad input, 3 data missing or damaged.
";

const LIMIT: &str = "--limit <N>";
const DATA: &str = "--data <PATH>";

// The long options a mistyped name may be corrected to, in the order they are declared.
const SUGGESTABLE: [&str; 5] = ["json", "limit", "flat", "osis", "data"];

/// Parses the arguments after the program name. Options and the reference's words may come in
/// any order; everything after `--` is part of the reference. `-h` and `-V` act as soon as
/// they are read, so later arguments are not checked; `--limit`'s number is checked last.
pub fn parse<I>(argv: I) -> Result<Command, UsageError>
where
    I: IntoIterator<Item = String>,
{
    let mut argv = argv.into_iter();
    let mut args = Args::default();
    let mut limit: Option<String> = None;
    let mut only_reference = false;
    while let Some(arg) = argv.next() {
        if only_reference || arg == "-" || !arg.starts_with('-') {
            args.reference.push(arg);
        } else if arg == "--" {
            only_reference = true;
        } else if let Some(body) = arg.strip_prefix("--") {
            let (flag, inline) = match body.find('=') {
                Some(eq) if eq > 0 => (&arg[..2 + eq], Some(&body[eq + 1..])),
                _ => (arg.as_str(), None),
            };
            let switch = match &flag[2..] {
                "json" => Some(&mut args.json),
                "flat" => Some(&mut args.flat),
                "osis" => Some(&mut args.osis),
                _ => None,
            };
            match (&flag[2..], switch) {
                (_, Some(on)) => {
                    no_value(flag, inline)?;
                    *on = true;
                }
                ("help", None) => return no_value(flag, inline).map(|()| Command::Help),
                ("version", None) => return no_value(flag, inline).map(|()| Command::Version),
                ("limit", None) => {
                    let value = value(inline, &mut argv, LIMIT)?;
                    set_once(&mut limit, value, LIMIT)?;
                }
                ("data", None) => {
                    let value = value(inline, &mut argv, DATA)?;
                    set_once(&mut args.data, value, DATA)?;
                }
                _ => return Err(unknown_long(flag)),
            }
        } else {
            let shorts = &arg[1..];
            let mut asked = None;
            for (i, c) in shorts.char_indices() {
                match c {
                    'h' => {
                        asked.get_or_insert(Command::Help);
                    }
                    'V' => {
                        asked.get_or_insert(Command::Version);
                    }
                    // Help or version wins over a value still to come.
                    'n' if asked.is_some() => break,
                    'n' => {
                        let rest = &shorts[i + 1..];
                        let inline = (!rest.is_empty()).then_some(rest);
                        let value = value(inline, &mut argv, LIMIT)?;
                        set_once(&mut limit, value, LIMIT)?;
                        break;
                    }
                    _ => return Err(unknown(&format!("-{c}"), None)),
                }
            }
            if let Some(command) = asked {
                return Ok(command);
            }
        }
    }
    if let Some(raw) = limit {
        let n = raw.parse().map_err(|e: std::num::ParseIntError| {
            let bound = match e.kind() {
                std::num::IntErrorKind::PosOverflow => format!(" at most {}", u64::MAX),
                _ => String::new(),
            };
            UsageError(format!(
                "invalid value '{raw}' for '{LIMIT}': expected a number{bound}"
            ))
        })?;
        args.limit = Some(n);
    }
    Ok(Command::Run(args))
}

fn no_value(flag: &str, inline: Option<&str>) -> Result<(), UsageError> {
    match inline {
        Some(v) => Err(UsageError(format!(
            "unexpected value '{v}' for '{flag}' found; no more were expected"
        ))),
        None => Ok(()),
    }
}

fn value(
    inline: Option<&str>,
    argv: &mut impl Iterator<Item = String>,
    shown: &str,
) -> Result<String, UsageError> {
    match inline {
        Some(v) => Ok(v.to_string()),
        None => argv.next().ok_or_else(|| {
            UsageError(format!(
                "a value is required for '{shown}' but none was supplied"
            ))
        }),
    }
}

fn set_once(slot: &mut Option<String>, value: String, shown: &str) -> Result<(), UsageError> {
    if slot.is_some() {
        return Err(UsageError(format!(
            "the argument '{shown}' cannot be used multiple times"
        )));
    }
    *slot = Some(value);
    Ok(())
}

fn unknown(flag: &str, suggestion: Option<&str>) -> UsageError {
    let tip = match suggestion {
        Some(name) => format!("a similar argument exists: '--{name}'"),
        None => format!("to pass '{flag}' as a value, use '-- {flag}'"),
    };
    UsageError(format!(
        "unexpected argument '{flag}' found\n\n  tip: {tip}"
    ))
}

// An unknown long option, with the closest known name when one is close enough. A name written
// with the wrong number of dashes (`---json`) suggests itself.
fn unknown_long(flag: &str) -> UsageError {
    let bare = flag.trim_start_matches('-');
    let allow_exact = flag.len() - bare.len() != 2;
    let cap = match bare.len() {
        0..=2 => 0,
        3..=6 => 2,
        _ => 3,
    };
    let mut best: Option<(usize, &str)> = None;
    if !bare.is_empty() && bare.len() <= 64 && (allow_exact || cap > 0) {
        for name in SUGGESTABLE {
            if name == bare && !allow_exact {
                continue;
            }
            let d = edit_distance(name.as_bytes(), bare.as_bytes());
            if d <= cap && best.is_none_or(|(b, _)| d < b) {
                best = Some((d, name));
            }
        }
    }
    unknown(flag, best.map(|(_, name)| name))
}

// Insertions, deletions, substitutions and adjacent transpositions (optimal string alignment).
fn edit_distance(a: &[u8], b: &[u8]) -> usize {
    let mut rows = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, row) in rows.iter_mut().enumerate() {
        row[0] = i;
    }
    for j in 0..=b.len() {
        rows[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            let mut d = (rows[i - 1][j] + 1)
                .min(rows[i][j - 1] + 1)
                .min(rows[i - 1][j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d = d.min(rows[i - 2][j - 2] + 1);
            }
            rows[i][j] = d;
        }
    }
    rows[a.len()][b.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_strs(argv: &[&str]) -> Result<Command, UsageError> {
        parse(argv.iter().map(|s| s.to_string()))
    }

    fn run_args(argv: &[&str]) -> Args {
        match parse_strs(argv) {
            Ok(Command::Run(args)) => args,
            other => panic!("{argv:?}: {other:?}"),
        }
    }

    #[track_caller]
    fn error(argv: &[&str]) -> String {
        match parse_strs(argv) {
            Err(UsageError(text)) => text,
            other => panic!("{argv:?}: {other:?}"),
        }
    }

    #[test]
    fn the_command_line_parses_into_args() {
        let a = run_args(&["--json", "-n", "5", "1", "John", "4:8"]);
        assert!(a.json);
        assert_eq!(a.limit, Some(5));
        assert_eq!(a.reference.join(" "), "1 John 4:8");
        assert_eq!(a.data, None);
        let d = run_args(&["--data", "x.tsv", "--flat", "--osis", "Gen 1:1"]);
        assert_eq!(d.data.as_deref(), Some("x.tsv"));
        assert!(d.flat && d.osis);
    }

    #[test]
    fn values_can_be_attached_and_options_can_follow_the_reference() {
        assert_eq!(run_args(&["--limit=3", "x"]).limit, Some(3));
        assert_eq!(run_args(&["-n3", "x"]).limit, Some(3));
        assert_eq!(run_args(&["x", "-n", "+007"]).limit, Some(7));
        assert_eq!(
            run_args(&["--data", "--json"]).data.as_deref(),
            Some("--json")
        );
        assert_eq!(run_args(&["--data=", "x"]).data.as_deref(), Some(""));
        let a = run_args(&["--json", "--json", "John", "--", "-n", "3"]);
        assert_eq!(a.reference, ["John", "-n", "3"]);
        assert_eq!(a.limit, None);
        assert_eq!(run_args(&["-"]).reference, ["-"]);
    }

    #[test]
    fn help_and_version_act_when_read() {
        assert_eq!(parse_strs(&["-n", "abc", "--help"]), Ok(Command::Help));
        assert_eq!(parse_strs(&["-V", "--nope"]), Ok(Command::Version));
        assert_eq!(parse_strs(&["-hV"]), Ok(Command::Help));
        assert_eq!(parse_strs(&["-Vh"]), Ok(Command::Version));
        assert_eq!(parse_strs(&["-hn"]), Ok(Command::Help));
        assert_eq!(error(&["--nope", "-h"]), unknown("--nope", None).0);
        assert_eq!(error(&["-h3"]), unknown("-3", None).0);
        assert_eq!(
            error(&["--help=x"]),
            "unexpected value 'x' for '--help' found; no more were expected"
        );
    }

    #[test]
    fn bad_options_are_usage_errors() {
        assert_eq!(
            error(&["--limit", "ten", "John 3:16"]),
            "invalid value 'ten' for '--limit <N>': expected a number"
        );
        assert_eq!(
            error(&["-n", "-5"]),
            "invalid value '-5' for '--limit <N>': expected a number"
        );
        assert_eq!(
            error(&["-n=3"]),
            "invalid value '=3' for '--limit <N>': expected a number"
        );
        assert_eq!(
            error(&["-n", "18446744073709551616"]),
            "invalid value '18446744073709551616' for '--limit <N>': expected a number at most 18446744073709551615"
        );
        assert_eq!(
            error(&["--limit"]),
            "a value is required for '--limit <N>' but none was supplied"
        );
        assert_eq!(
            error(&["-n", "1", "-n", "2"]),
            "the argument '--limit <N>' cannot be used multiple times"
        );
        assert_eq!(
            error(&["--json=1"]),
            "unexpected value '1' for '--json' found; no more were expected"
        );
        // The number is checked after the other arguments.
        assert_eq!(error(&["-n", "x", "--nope"]), unknown("--nope", None).0);
        assert_eq!(
            error(&["--nope"]),
            "unexpected argument '--nope' found\n\n  tip: to pass '--nope' as a value, use '-- --nope'"
        );
        assert_eq!(
            error(&["-json"]),
            "unexpected argument '-j' found\n\n  tip: to pass '-j' as a value, use '-- -j'"
        );
    }

    #[test]
    fn a_mistyped_option_suggests_the_closest_name() {
        let tip = |argv: &[&str]| {
            let text = error(argv);
            text.split_once("tip: ")
                .map(|(_, t)| t.to_string())
                .unwrap()
        };
        let similar = |name: &str| format!("a similar argument exists: '--{name}'");
        assert_eq!(tip(&["--lim"]), similar("limit"));
        assert_eq!(tip(&["--lim=3"]), similar("limit"));
        assert_eq!(tip(&["--falt"]), similar("flat"));
        assert_eq!(tip(&["--sion"]), similar("json"));
        assert_eq!(tip(&["--jsonxyz"]), similar("json"));
        assert_eq!(tip(&["---json"]), similar("json"));
        assert_eq!(tip(&["--js"]), "to pass '--js' as a value, use '-- --js'");
        assert_eq!(
            tip(&["--limitxyzw"]),
            "to pass '--limitxyzw' as a value, use '-- --limitxyzw'"
        );
        // Help and version are never suggested.
        assert_eq!(
            tip(&["--helpme"]),
            "to pass '--helpme' as a value, use '-- --helpme'"
        );
        assert_eq!(tip(&["---"]), "to pass '---' as a value, use '-- ---'");
    }
}
