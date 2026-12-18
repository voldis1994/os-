#!/usr/bin/env bash
# Re-run selected host reference experiments (not kernel claims).
# Copies each experiment to artifacts/ so references/ SHA-256 stays pristine.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
OUT="$ROOT/artifacts/host_reference_rerun"
mkdir -p "$OUT"
TS="$(date -u +%Y%m%dT%H%M%SZ)"
LOG="$OUT/rerun_$TS.log"
exec > >(tee "$LOG") 2>&1

echo "=== NEURO-X host reference re-run $TS ==="
echo "cwd=$ROOT"
python3 --version
uname -a

run_py() {
  local dir="$1"
  local script="$2"
  local name="$3"
  echo ""
  echo "--- $name ---"
  local work="$OUT/work_$name"
  rm -rf "$work"
  mkdir -p "$work"
  cp -a "$ROOT/references/$dir/." "$work/"
  echo "cmd: (cd $work && python3 $script)"
  local t0 t1
  t0=$(date +%s.%N)
  if (cd "$work" && python3 "$script") >"$OUT/${name}.stdout" 2>"$OUT/${name}.stderr"; then
    t1=$(date +%s.%N)
    echo "STATUS=PASS elapsed=$(python3 -c "print(round(float('$t1')-float('$t0'),3))")s"
    tail -8 "$OUT/${name}.stdout" || true
  else
    echo "STATUS=FAIL"
    tail -30 "$OUT/${name}.stderr" || true
  fi
}

run_py early neuro_x_impulse_isolation.py early_impulse_isolation
run_py NEURO-X_NX-UNIT_CURSOR_TEST nx_unit_test.py nx_unit
run_py NEURO-X_NEURAL_LANGUAGE_TEST test.py neural_language || true

if [[ -f "$ROOT/references/NEURO-X_NATIVE_LOGIC_V3/test_logic.py" ]]; then
  run_py NEURO-X_NATIVE_LOGIC_V3 test_logic.py native_logic_v3 || true
fi

echo ""
echo "=== also: cargo test -p nx ==="
(cd "$ROOT" && cargo test -p nx)

echo ""
echo "NOTE: HOST reference re-runs only — not bare-metal PASS."
echo "log: $LOG"
