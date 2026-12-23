#!/usr/bin/env bash
# Run every fuzz target in parallel for SECONDS (default 60) each. A crash fails
# the run and leaves its input under fuzz/artifacts. cargo-fuzz needs nightly
# compiler flags; RUSTC_BOOTSTRAP=1 lets the pinned compiler from the dev shell
# accept them, so no extra nightly toolchain is needed.
#
# Usage: scripts/fuzz.sh [seconds]
# Optional env vars:
#   FUZZ_REPORT_OUT=<path>  write structured JSON report
set -euo pipefail

seconds="${1:-60}"
report_out="${FUZZ_REPORT_OUT:-}"

if [ -n "${report_out}" ]; then
  case "${report_out}" in
    /*) ;;
    *) report_out="${PWD}/${report_out}" ;;
  esac
fi

script_dir="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "${script_dir}/../fuzz"

export RUSTC_BOOTSTRAP=1
# The sanitizer is off (--sanitizer none below): the Nix compiler ships no ASan
# runtime, and the workspace forbids `unsafe`, so what is checked is panics and
# the asserts in each target.

targets=(
  params_decode
  data_from_json
  terminal_parse
  web_parse_query
  web_decode_steps
  web_parse_setup
)
tmp_dir="$(mktemp -d)"
trap 'rm -rf "${tmp_dir}"' EXIT

pids=()
for target in "${targets[@]}"; do
  cargo fuzz run --sanitizer none "${target}" -- -max_total_time="${seconds}" \
    >"${tmp_dir}/${target}.log" 2>&1 &
  pids+=("$!")
done

exit_codes=()
overall_status=0
for i in "${!targets[@]}"; do
  target="${targets[$i]}"
  status=0
  wait "${pids[$i]}" || status=$?
  exit_codes+=("${status}")
  if [ "${status}" -ne 0 ]; then
    overall_status=1
  fi
  printf '=== fuzz target: %s (exit %d) ===\n' "${target}" "${status}"
  if [ "${status}" -ne 0 ]; then
    tail -n 80 "${tmp_dir}/${target}.log"
  else
    tail -n 15 "${tmp_dir}/${target}.log"
  fi
done

if [ -n "${report_out}" ]; then
  pairs=()
  for i in "${!targets[@]}"; do
    pairs+=("${targets[$i]}:${exit_codes[$i]}")
  done
  node - "${report_out}" "${tmp_dir}" "${seconds}" "${pairs[@]}" <<'EOF'
const fs = require('node:fs');
const path = require('node:path');
const ANSI_RE = /\u001b\[[0-9;?]*[ -/]*[@-~]/g;
const MAX_EXCERPT = 2000;
const MAX_ARTIFACTS = 20;

const [reportPath, tmpDir, secondsRaw, ...pairs] = process.argv.slice(2);
const durationSeconds = Number(secondsRaw) || 0;
const targets = pairs.map((entry) => {
  const sep = entry.indexOf(':');
  const name = entry.slice(0, sep);
  const exitCode = Number(entry.slice(sep + 1));
  const ok = exitCode === 0;
  const logPath = path.join(tmpDir, `${name}.log`);
  const rawLog = fs.existsSync(logPath) ? fs.readFileSync(logPath, 'utf8') : '';
  const clean = rawLog.replace(ANSI_RE, '').trim();
  const excerpt = clean.length > MAX_EXCERPT
    ? `...(truncated)\n${clean.slice(clean.length - MAX_EXCERPT)}`
    : clean;
  const artifactDir = path.join('artifacts', name);
  let artifacts = [];
  if (fs.existsSync(artifactDir)) {
    artifacts = fs.readdirSync(artifactDir)
      .filter((f) => !f.startsWith('.'))
      .sort()
      .slice(0, MAX_ARTIFACTS)
      .map((f) => `fuzz/artifacts/${name}/${f}`);
  }
  return {
    name,
    ok,
    exitCode,
    artifacts,
    excerpt,
    reproCommand: `cd fuzz && RUSTC_BOOTSTRAP=1 cargo fuzz run --sanitizer none ${name} -- -max_total_time=${durationSeconds}`,
  };
});

const report = {
  ok: targets.every((t) => t.ok),
  job: 'fuzz',
  durationSeconds,
  targets,
};
fs.mkdirSync(path.dirname(reportPath), { recursive: true });
fs.writeFileSync(reportPath, `${JSON.stringify(report, null, 2)}\n`);
EOF
fi

exit "${overall_status}"
