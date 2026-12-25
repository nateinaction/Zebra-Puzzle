#!/bin/sh
# Reports the size of the built site and fails if a file is over its budget.
# Usage: scripts/size-report.sh <site directory> [budget file]
# Optional env vars:
#   SIZE_JSON_OUT=<path>           write structured JSON report
#   SIZE_MD_OUT=<path>             write Markdown table report
#   BASELINE_SIZE_JSON=<path>      baseline size-report.json from main for deltas
#   SIZE_COMMIT_SHA=<sha>          record commit SHA in size-report.json
#   TWIGGY_WASM_PATH=<path>        pre-wasm-opt wasm binary (preserves Rust symbol names)
#   BASELINE_WASM_PATH=<path>      baseline pre-wasm-opt wasm binary for twiggy diff
#   TWIGGY_DELTA_THRESHOLD=<bytes> gzip growth threshold for twiggy (default: 2048)
#   TWIGGY_TOP_N=<n>               number of twiggy items to report (default: 10)
#   TWIGGY_BIN=<cmd>               twiggy executable (default: twiggy)
#   TWIGGY_FORCE=1                 run twiggy even without exceeding threshold
# The budget file has lines of "<file> <max gzip bytes>"; '#' starts a comment.
set -eu

script_dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
site="${1:?site directory}"
budget_file="${2:-size-budget.txt}"
json_out="${SIZE_JSON_OUT:-}"
md_out="${SIZE_MD_OUT:-}"
baseline_json="${BASELINE_SIZE_JSON:-}"
twiggy_force="${TWIGGY_FORCE:-}"

tmp_json=""
trap '[ -z "${tmp_json}" ] || rm -f "${tmp_json}"' EXIT

status=0
json_items=""
md_rows=""

resolve_asset() {
  target_file="$1"
  if [ -f "${site}/${target_file}" ]; then
    printf '%s' "${site}/${target_file}"
    return 0
  fi
  stem="${target_file%.*}"
  ext="${target_file##*.}"
  for candidate in "${site}/assets/${stem}."*".${ext}"; do
    if [ -f "${candidate}" ]; then
      printf '%s' "${candidate}"
      return 0
    fi
  done
  printf 'Error: missing built asset %s in %s\n' "${target_file}" "${site}" >&2
  return 1
}

printf '%-22s %10s %10s %10s\n' file raw gzip budget
for file in zebra-web_bg.wasm zebra-web.js style.css; do
  asset_path=$(resolve_asset "${file}")
  raw=$(wc -c < "${asset_path}" | tr -d ' ')
  gz=$(gzip -9 -n -c "${asset_path}" | wc -c | tr -d ' ')
  limit=$(grep -v '^#' "${budget_file}" | awk -v f="${file}" '$1 == f { print $2 }')
  limit="${limit:-0}"
  mark=""
  over="false"
  md_status="ok"
  if [ "${limit}" -gt 0 ] && [ "${gz}" -gt "${limit}" ]; then
    mark="  OVER BUDGET"
    over="true"
    md_status="OVER BUDGET"
    status=1
  fi
  printf '%-22s %10d %10d %10d%s\n' "${file}" "${raw}" "${gz}" "${limit}" "${mark}"
  item=$(printf '{"file":"%s","raw":%d,"gzip":%d,"budget":%d,"over":%s}' "${file}" "${raw}" "${gz}" "${limit}" "${over}")
  if [ -n "${json_items}" ]; then
    json_items="${json_items},${item}"
  else
    json_items="${item}"
  fi
  md_rows="${md_rows}| \`${file}\` | ${raw} | ${gz} | ${limit} | ${md_status} |
"
done

effective_json="${json_out}"
if [ -z "${effective_json}" ] && [ -n "${baseline_json}${twiggy_force}${md_out}" ]; then
  tmp_json=$(mktemp)
  effective_json="${tmp_json}"
fi

if [ -n "${effective_json}" ]; then
  mkdir -p "$(dirname "${effective_json}")"
  ok_json="true"
  if [ "${status}" -ne 0 ]; then
    ok_json="false"
  fi
  printf '{"ok":%s,"files":[%s]}\n' "${ok_json}" "${json_items}" > "${effective_json}"
fi

if [ -n "${md_out}" ]; then
  mkdir -p "$(dirname "${md_out}")"
  {
    printf '### Site size\n\n'
    printf '| File | Raw (B) | Gzip (B) | Budget (B) | Status |\n'
    printf '|---|---:|---:|---:|---|\n'
    printf '%s' "${md_rows}"
  } > "${md_out}"
fi

if [ -n "${effective_json}" ] && command -v node >/dev/null 2>&1 && [ -f "${script_dir}/ci/enrich-size-report.mjs" ]; then
  SIZE_JSON_PATH="${effective_json}" \
    SIZE_MD_OUT="${md_out}" \
    SITE_DIR="${site}" \
    BASELINE_SIZE_JSON="${baseline_json}" \
    node "${script_dir}/ci/enrich-size-report.mjs"
fi

exit "${status}"
