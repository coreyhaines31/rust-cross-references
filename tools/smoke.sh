#!/bin/sh
# Smoke test for a built xref binary: checks output and exit status of the examples.
# Usage: sh tools/smoke.sh [path/to/xref]   (default ./target/release/xref; run from the repository root)
set -u
bin=${1:-./target/release/xref}
failures=0

# expect STATUS DESCRIPTION -- ARGS...: runs bin with ARGS and checks the exit status.
expect() {
    want=$1
    shift
    "$bin" "$@" >/tmp/xref-smoke.out 2>/tmp/xref-smoke.err
    got=$?
    if [ "$got" -ne "$want" ]; then
        echo "FAIL: xref $* exited $got, want $want"
        cat /tmp/xref-smoke.err
        failures=$((failures + 1))
    else
        echo "ok:   xref $* (exit $got)"
    fi
}

# contains TEXT: checks the last command's standard output.
contains() {
    if ! grep -qF -- "$1" /tmp/xref-smoke.out; then
        echo "FAIL: output lacks: $1"
        failures=$((failures + 1))
    fi
}

expect 0 "John 3:16"
contains "John 3:16: 17 cross references"
contains "  1: Luke 2:14; Romans 5:8"
expect 0 --json "Gen 1:1"
contains '"osis":"Prov.8.22-Prov.8.24"'
contains '"count":66'
expect 0 --limit 10 "Ps 23:1"
contains "Psalms 23:1: 10 cross references"
expect 0 --flat -n 3 1 John 4:8
contains "1 John 3:6"
expect 0 --help
contains "Usage: xref"
expect 1 "Ps 23:7"
expect 2 "Hezekiah 1:1"
expect 2 "John 3:16-17"
expect 2 --limit 0 "John 3:16"
expect 2 --limit abc "John 3:16"
expect 2
expect 3 --data does/not/exist.tsv.gz "John 3:16"

if [ "$failures" -ne 0 ]; then
    echo "$failures smoke check(s) failed"
    exit 1
fi
echo "all smoke checks passed"
