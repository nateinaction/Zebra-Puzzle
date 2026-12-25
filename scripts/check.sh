#!/usr/bin/env bash
# Single entry point for local verification and CI's `check` job so local and CI
# never drift.
#
# Usage: scripts/check.sh [mode] [options]
# Modes:
#   --fast          Format, native clippy, rustdoc, machete, native tests, doctests (default)
#   --ci            Full CI Rust check suite without short-circuiting
#   --wasm          Wasm32 clippy and wasm-bindgen tests
#   --site          Build site, check size budget, run Playwright E2E, visual, and Lighthouse tests
#   --all           prek (if installed), --ci, cargo deny, and --site
# Options:
#   --out-dir DIR   Directory for raw step logs and exit codes (default: ci-out/check)
#   --json          Print check-report.json to stdout (send progress logs to stderr)
#   -h, --help      Show this help message
set -euo pipefail

usage() {
  cat <<'EOF'
Usage: scripts/check.sh [mode] [options]

Modes:
  --fast          Format, native clippy, rustdoc, machete, native tests, doctests (default)
  --ci            Full CI Rust check suite without short-circuiting
  --wasm          Wasm32 clippy and wasm-bindgen tests
  --site          Build site, check size budget, run Playwright E2E, visual, and Lighthouse tests
  --all           prek (if installed), --ci, cargo deny, and --site

Options:
  --out-dir DIR   Directory for raw step logs and exit codes (default: ci-out/check)
  --json          Print check-report.json to stdout (send progress logs to stderr)
  -h, --help      Show this help message
EOF
}

mode=""
out_dir="ci-out/check"
json_mode=0

while [ "$#" -gt 0 ]; do
  case "$1" in
    --fast|--ci|--wasm|--site|--all)
      if [ -n "${mode}" ]; then
        echo "Error: multiple modes specified (${mode} and $1)" >&2
        exit 2
      fi
      mode="${1#--}"
      ;;
    --out-dir)
      shift
      if [ "$#" -eq 0 ] || [ -z "$1" ]; then
        echo "Error: --out-dir requires a directory path" >&2
        exit 2
      fi
      out_dir="$1"
      ;;
    --out-dir=*)
      out_dir="${1#--out-dir=}"
      if [ -z "${out_dir}" ]; then
        echo "Error: --out-dir requires a directory path" >&2
        exit 2
      fi
      ;;
    --json)
      json_mode=1
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Error: unknown option: $1" >&2
      usage >&2
      exit 2
      ;;
  esac
  shift
done

mode="${mode:-fast}"

# Resolve out_dir relative to caller's cwd before changing to repo root.
case "${out_dir}" in
  /*) ;;
  *) out_dir="${PWD}/${out_dir}" ;;
esac

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "${repo_root}"

report_parent="$(dirname "${out_dir}")"
report_json="${report_parent}/check-report.json"
summary_md="${report_parent}/check-summary.md"

failed=0

log_msg() {
  if [ "${json_mode}" -eq 1 ]; then
    printf '%s\n' "$*" >&2
  else
    printf '%s\n' "$*"
  fi
}

now_ms() {
  node -e 'process.stdout.write(String(Date.now()))'
}

render_cargo_json() {
  local jsonl_file="$1"
  node -e '
    const fs = require("node:fs");
    const file = process.argv[1];
    if (!fs.existsSync(file)) process.exit(0);
    for (const line of fs.readFileSync(file, "utf8").split("\n")) {
      if (!line.startsWith("{")) continue;
      try {
        const m = JSON.parse(line);
        if (m.reason === "compiler-message" && m.message && m.message.rendered) {
          process.stderr.write(m.message.rendered);
        }
      } catch {
        // Ignore malformed lines; stderr capture handles non-JSON failures.
      }
    }
  ' "${jsonl_file}"
}

run_json() {
  local id="$1"
  shift
  local jsonl_file="${out_dir}/${id}.jsonl"
  local stderr_file="${out_dir}/${id}.stderr"
  local status=0
  local start_ms=0
  local end_ms=0
  local duration_ms=0

  log_msg "==> [${id}] $*"
  start_ms="$(now_ms)"
  set +e
  "$@" >"${jsonl_file}" 2>"${stderr_file}"
  status=$?
  set -e
  end_ms="$(now_ms)"
  duration_ms=$((end_ms - start_ms))
  if [ "${duration_ms}" -lt 0 ]; then
    duration_ms=0
  fi

  printf '%s\n' "${status}" > "${out_dir}/${id}.exit"
  printf '%s\n' "${duration_ms}" > "${out_dir}/${id}.duration"
  if [ "${status}" -ne 0 ]; then
    failed=1
    if [ "${json_mode}" -eq 0 ]; then
      render_cargo_json "${jsonl_file}" >&2
      if [ -s "${stderr_file}" ]; then
        cat "${stderr_file}" >&2
      fi
    fi
  fi
}

run_log() {
  local id="$1"
  shift
  local log_file="${out_dir}/${id}.log"
  local status=0
  local start_ms=0
  local end_ms=0
  local duration_ms=0

  log_msg "==> [${id}] $*"
  start_ms="$(now_ms)"
  set +e
  if [ "${json_mode}" -eq 1 ]; then
    "$@" >"${log_file}" 2>&1
    status=$?
  else
    "$@" 2>&1 | tee "${log_file}"
    status="${PIPESTATUS[0]}"
  fi
  set -e
  end_ms="$(now_ms)"
  duration_ms=$((end_ms - start_ms))
  if [ "${duration_ms}" -lt 0 ]; then
    duration_ms=0
  fi

  printf '%s\n' "${status}" > "${out_dir}/${id}.exit"
  printf '%s\n' "${duration_ms}" > "${out_dir}/${id}.duration"
  if [ "${status}" -ne 0 ]; then
    failed=1
  fi
}

prepare_out_dir() {
  mkdir -p "${out_dir}"
  rm -f "${out_dir}"/*.exit "${out_dir}"/*.duration "${out_dir}"/*.log "${out_dir}"/*.jsonl "${out_dir}"/*.stderr
}

step_fmt() {
  run_log fmt cargo fmt --all -- --check
}

step_clippy_native() {
  if [ "$(uname -s)" = "Linux" ] && [ "$(uname -m)" = "x86_64" ]; then
    run_json clippy_native cargo clippy --workspace --all-targets --target x86_64-unknown-linux-gnu --message-format=json -- -D warnings
  else
    run_json clippy_native cargo clippy --workspace --all-targets --message-format=json -- -D warnings
  fi
}

step_clippy_wasm32() {
  run_json clippy_wasm32 cargo clippy -p zebra-core -p zebra-text -p zebra-data -p zebra-web --target wasm32-unknown-unknown --message-format=json -- -D warnings
}

step_rustdoc() {
  run_json rustdoc env RUSTDOCFLAGS=-Dwarnings cargo doc --workspace --no-deps --message-format=json
}

step_machete() {
  run_log machete cargo machete
}

step_test_native() {
  if command -v cargo-nextest >/dev/null 2>&1; then
    run_log test_native cargo nextest run --workspace --no-fail-fast
  else
    run_log test_native cargo test --workspace --no-fail-fast
  fi
}

step_doctests() {
  run_log doctests cargo test --workspace --doc
}

step_benches() {
  run_log benches cargo test -p zebra-core -p zebra-text -p zebra-data --benches
}

step_test_wasm32() {
  local runner="${CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER:-wasm-bindgen-test-runner}"
  run_log test_wasm32 env "CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=${runner}" \
    cargo test -p zebra-core -p zebra-text -p zebra-data --target wasm32-unknown-unknown
}

finalize_rust_report() {
  node scripts/ci/parse-cargo.mjs "${out_dir}" "${report_json}" "${summary_md}"
  if [ "${json_mode}" -eq 1 ]; then
    cat "${report_json}"
  else
    log_msg "Wrote ${report_json} and ${summary_md}"
  fi
}

run_ci_suite() {
  prepare_out_dir
  step_clippy_native
  step_clippy_wasm32
  step_rustdoc
  step_machete
  step_test_native
  step_doctests
  step_benches
  step_test_wasm32
  finalize_rust_report
}

run_fast_suite() {
  prepare_out_dir
  step_fmt
  step_clippy_native
  step_rustdoc
  step_machete
  step_test_native
  step_doctests
  finalize_rust_report
}

run_wasm_suite() {
  prepare_out_dir
  step_clippy_wasm32
  step_test_wasm32
  finalize_rust_report
}

run_site_suite() {
  local cmd_out_fd=1
  if [ "${json_mode}" -eq 1 ]; then
    cmd_out_fd=2
  fi
  log_msg "==> [site] nix build .#site -L"
  nix build .#site -L >&"${cmd_out_fd}" || failed=1
  if [ "${failed}" -eq 0 ]; then
    log_msg "==> [site] ./scripts/size-report.sh result size-budget.txt"
    ./scripts/size-report.sh result size-budget.txt >&"${cmd_out_fd}" || failed=1
    log_msg "==> [site] (cd e2e && npm test && npm run visual && npm run lighthouse)"
    (cd e2e && npm test && npm run visual && npm run lighthouse) >&"${cmd_out_fd}" || failed=1
  fi
}

case "${mode}" in
  ci)
    run_ci_suite
    ;;
  fast)
    run_fast_suite
    ;;
  wasm)
    run_wasm_suite
    ;;
  site)
    run_site_suite
    ;;
  all)
    if command -v prek >/dev/null 2>&1; then
      log_msg "==> [prek] prek run --all-files"
      if [ "${json_mode}" -eq 1 ]; then
        prek run --all-files >&2 || failed=1
      else
        prek run --all-files || failed=1
      fi
    fi
    run_ci_suite
    log_msg "==> [deny] cargo deny check licenses bans sources"
    if [ "${json_mode}" -eq 1 ]; then
      cargo deny check licenses bans sources >&2 || failed=1
    else
      cargo deny check licenses bans sources || failed=1
    fi
    run_site_suite
    ;;
esac

exit "${failed}"
