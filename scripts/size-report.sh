#!/bin/sh
# Reports the size of the built site and fails if a file is over its budget.
# Usage: scripts/size-report.sh <site directory> [budget file]
# Optional env vars:
#   SIZE_JSON_OUT=<path>  write structured JSON report
#   SIZE_MD_OUT=<path>    write Markdown table report
# The budget file has lines of "<file> <max gzip bytes>"; '#' starts a comment.
set -eu

site="${1:?site directory}"
budget_file="${2:-size-budget.txt}"
json_out="${SIZE_JSON_OUT:-}"
md_out="${SIZE_MD_OUT:-}"

status=0
json_items=""
md_rows=""

printf '%-22s %10s %10s %10s\n' file raw gzip budget
for file in zebra-web_bg.wasm zebra-web.js style.css; do
  raw=$(wc -c < "${site}/${file}" | tr -d ' ')
  gz=$(gzip -9 -c "${site}/${file}" | wc -c | tr -d ' ')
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

if [ -n "${json_out}" ]; then
  mkdir -p "$(dirname "${json_out}")"
  ok_json="true"
  if [ "${status}" -ne 0 ]; then
    ok_json="false"
  fi
  printf '{"ok":%s,"files":[%s]}\n' "${ok_json}" "${json_items}" > "${json_out}"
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

exit "${status}"
