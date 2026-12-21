#!/usr/bin/env bash
# Runs the automated switch preview to Minecraft 1.21.1 and prints the summary of its change
# report. Nothing is switched in this checkout: everything happens in
# target/version/1.21.1/tree, where the report is target/version/1.21.1/change-report.md.
#
# Needs JDK 21 (1.21.1 data generator), JDK 25 (26.4.1 data generator), network on the first run.
# See docs/PORTING_1.21.1.md.
set -euo pipefail
cd "$(dirname "$0")/.."

cargo xtask version update 1.21.1 --no-test || true
report=target/version/1.21.1/change-report.md
if [[ ! -f "$report" ]]; then
  echo "no change report was written: $report" >&2
  exit 1
fi
echo
echo "== pipeline steps =="
awk '/^## Pipeline steps/{flag=1;next}/^## /{flag=0}flag && /^- /{print}' "$report"
echo
echo "== affected code areas =="
awk '/^## Affected code areas/{flag=1;next}/^## /{flag=0}flag && /^\| (crates|soulshale|tools)/{print}' "$report" | cut -c1-140
