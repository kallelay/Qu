#!/usr/bin/env bash
# The code-block test: every fenced ```qu block in the course is known to run.
#
# Usage:  bash tools/check_course_blocks.sh [chapter-filter]
#   env:  QU=<path to qu>                (default engine/target/release/qu.exe)
#         QU_COURSE_DIRS=getting-started,course-dsp   (default; both)
#         CHAPTER_TIMEOUT=180            seconds per chapter script
#         BLOCK_TIMEOUT=60               seconds per block in the slow path
#         KEEP=1                         keep the temp directory and say where
#
# How it works. tools/extract_course_blocks.qu writes one file per block and
# a manifest. For each chapter the runnable blocks are joined IN ORDER into
# ONE script and run in a fresh temp directory, so a block can use what an
# earlier block made (variables, saved files). If that passes, every block
# passed. If it fails, the chapter is re-run block by block, each block with
# the already-passing blocks of the same chapter in front of it, so every
# broken block is found, not just the first. Blocks tagged `fails` are then
# run on their own and must error.
#
# Tag convention (full text in tools/extract_course_blocks.qu and the
# contributor note in book/src/getting-started/contributing-examples.md):
#   ```qu            runs          ```qu no-run   shown, never run
#   ```qu fails      must error    ```error       expected error text, after a fails block
#
# The exit code is 0 only if no runnable block failed, no `fails` block
# succeeded, and at least one block was run. A run that looked at nothing is
# a broken run, not a clean one.
set -uo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.." || exit 1
ROOT="$(pwd)"
QU="${QU:-$ROOT/engine/target/release/qu.exe}"
[ -x "$QU" ] || QU="$ROOT/engine/target/release/qu"
case "$QU" in /*|[A-Za-z]:*) ;; *) QU="$ROOT/$QU" ;; esac
if [ ! -x "$QU" ]; then
  echo "check_course_blocks: no qu binary at $QU (build the engine first)" >&2
  exit 2
fi
FILTER="${1:-}"
CT="${CHAPTER_TIMEOUT:-180}"
BT="${BLOCK_TIMEOUT:-60}"
WORK="$(mktemp -d)"
mkdir -p "$WORK/blocks"

echo "engine: $("$QU" --version 2>&1 | head -1)  ($QU, $(date -r "$QU" '+%F %T'))"
if ! QU_COURSE_OUT="$WORK/blocks" "$QU" run tools/extract_course_blocks.qu >"$WORK/extract.log" 2>&1; then
  cat "$WORK/extract.log" >&2
  echo "check_course_blocks: the extractor failed; nothing was checked." >&2
  exit 2
fi
MAN="$WORK/blocks/manifest.tsv"
[ -s "$MAN" ] || { echo "check_course_blocks: empty manifest" >&2; exit 2; }

first_err() { grep -m1 -E '^qu: ' "$1" | cut -c1-200; }

# run_script <script> <dir> <timeout> <log>  -> exit code
run_script() {
  ( cd "$2" && timeout "$3" "$QU" run "$1" >"$4" 2>&1 )
}

T_RUN=0; T_PASS=0; T_FAIL=0; T_SKIP=0; T_FAILS_OK=0; T_FAILS_BAD=0; T_OTHER=0
: > "$WORK/failures.txt"
printf '%-46s %5s %5s %5s %6s %6s %6s\n' chapter run pass fail no-run fails other > "$WORK/table.txt"

for ch in $(cut -f1 "$MAN" | sort -u); do
  case "$ch" in *"$FILTER"*) ;; *) continue ;; esac
  runs=$(awk -F'\t' -v c="$ch" '$1==c && $3=="run"{print $2}' "$MAN")
  fails=$(awk -F'\t' -v c="$ch" '$1==c && $3=="fails"{print $2}' "$MAN")
  n_skip=$(awk -F'\t' -v c="$ch" '$1==c && $3=="no-run"' "$MAN" | wc -l)
  n_other=$(awk -F'\t' -v c="$ch" '$1==c && $3=="other"' "$MAN" | wc -l)
  n_run=$(echo "$runs" | grep -c .)
  n_pass=0; n_fail=0; n_fails_ok=0
  cd_dir="$WORK/run_$ch"; mkdir -p "$cd_dir"
  line_of() { awk -F'\t' -v c="$ch" -v n="$1" '$1==c && $2==n{print $4}' "$MAN"; }

  if [ "$n_run" -gt 0 ]; then
    : > "$cd_dir/all.qu"
    for b in $runs; do cat "$WORK/blocks/${ch}__b$b.qu" >> "$cd_dir/all.qu"; echo >> "$cd_dir/all.qu"; done
    run_script all.qu "$cd_dir" "$CT" "$cd_dir/all.log"; rc=$?
    if [ $rc -eq 0 ]; then
      n_pass=$n_run
    else
      # Slow path: find every broken block.
      slow="$WORK/slow_$ch"; mkdir -p "$slow"; : > "$slow/prefix.qu"
      if [ $rc -eq 124 ]; then
        printf '%s\tchapter\t-\tTIMEOUT after %ss as one script (attributing per block)\n' "$ch" "$CT" >> "$WORK/failures.txt"
      fi
      for b in $runs; do
        cat "$slow/prefix.qu" "$WORK/blocks/${ch}__b$b.qu" > "$slow/cand.qu"
        rm -rf "$slow/w"; mkdir -p "$slow/w"; cp "$slow/cand.qu" "$slow/w/cand.qu"
        run_script cand.qu "$slow/w" "$BT" "$slow/log"; r=$?
        if [ $r -eq 0 ]; then
          n_pass=$((n_pass+1)); cp "$slow/cand.qu" "$slow/prefix.qu"; echo >> "$slow/prefix.qu"
        else
          n_fail=$((n_fail+1))
          msg=$(first_err "$slow/log"); [ $r -eq 124 ] && msg="TIMEOUT after ${BT}s"
          printf '%s\tblock %s\tline %s\t%s\n' "$ch" "$b" "$(line_of "$b")" "$msg" >> "$WORK/failures.txt"
        fi
      done
      cp "$slow/prefix.qu" "$cd_dir/prefix.qu"
    fi
  fi
  # `fails` blocks: run after the passing blocks, alone, and they must error.
  if [ -n "$fails" ]; then
    base="$cd_dir/prefix.qu"; [ -f "$base" ] || base="$cd_dir/all.qu"; [ -f "$base" ] || { base="$cd_dir/prefix.qu"; : > "$base"; }
    for b in $fails; do
      fw="$cd_dir/f$b"; rm -rf "$fw"; mkdir -p "$fw"
      cat "$base" "$WORK/blocks/${ch}__b$b.qu" > "$fw/f.qu"
      run_script f.qu "$fw" "$BT" "$fw/log"; r=$?
      if [ $r -eq 0 ] || [ $r -eq 124 ]; then
        T_FAILS_BAD=$((T_FAILS_BAD+1))
        printf '%s\tblock %s\tline %s\ttagged `fails` but %s\n' "$ch" "$b" "$(line_of "$b")" "$([ $r -eq 0 ] && echo 'it ran without error' || echo 'it timed out')" >> "$WORK/failures.txt"
        continue
      fi
      exp="$WORK/blocks/${ch}__b$b.expect"
      if [ -f "$exp" ]; then
        want=$(grep -m1 . "$exp" | sed 's/^[[:space:]]*//;s/[[:space:]]*$//')
        if ! grep -qF -- "$want" "$fw/log"; then
          T_FAILS_BAD=$((T_FAILS_BAD+1))
          printf '%s\tblock %s\tline %s\terror text differs: doc shows "%s", engine says "%s"\n' "$ch" "$b" "$(line_of "$b")" "$want" "$(first_err "$fw/log")" >> "$WORK/failures.txt"
          continue
        fi
      fi
      n_fails_ok=$((n_fails_ok+1))
    done
  fi
  printf '%-46s %5s %5s %5s %6s %6s %6s\n' "$ch" "$n_run" "$n_pass" "$n_fail" "$n_skip" "$n_fails_ok" "$n_other" >> "$WORK/table.txt"
  T_RUN=$((T_RUN+n_run)); T_PASS=$((T_PASS+n_pass)); T_FAIL=$((T_FAIL+n_fail))
  T_SKIP=$((T_SKIP+n_skip)); T_FAILS_OK=$((T_FAILS_OK+n_fails_ok)); T_OTHER=$((T_OTHER+n_other))
done

cat "$WORK/table.txt"
printf '%-46s %5s %5s %5s %6s %6s %6s\n' TOTAL "$T_RUN" "$T_PASS" "$T_FAIL" "$T_SKIP" "$T_FAILS_OK" "$T_OTHER"
echo "(run = runnable qu blocks; pass/fail of those; no-run = tagged qu blocks never run; fails = expected-error blocks that errored as tagged; other = non-qu fences)"
if [ -s "$WORK/failures.txt" ]; then
  echo; echo "FAILURES (chapter, block, source line, first error line):"
  cut -f1- "$WORK/failures.txt" | sed 's/\t/  /g'
fi
[ -n "${KEEP:-}" ] && echo "kept: $WORK"
status=0
if [ $((T_RUN + T_FAILS_OK)) -eq 0 ]; then
  echo "check_course_blocks: no blocks were run. That is a broken run, not a clean one." >&2
  status=1
fi
[ "$T_FAIL" -gt 0 ] || [ "$T_FAILS_BAD" -gt 0 ] && status=1
[ -z "${KEEP:-}" ] && rm -rf "$WORK"
exit $status
