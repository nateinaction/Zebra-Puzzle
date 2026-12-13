#!/bin/sh
# Reports the size of the built site and fails if a file is over its budget.
# Usage: scripts/size-report.sh <site directory> [budget file]
# The budget file has lines of "<file> <max gzip bytes>"; '#' starts a comment.
set -eu

site="${1:?site directory}"
budget_file="${2:-size-budget.txt}"

status=0
printf '%-22s %10s %10s %10s\n' file raw gzip budget
for file in zebra-web_bg.wasm zebra-web.js style.css; do
  raw=$(wc -c < "${site}/${file}" | tr -d ' ')
  gz=$(gzip -9 -c "${site}/${file}" | wc -c | tr -d ' ')
  limit=$(grep -v '^#' "${budget_file}" | awk -v f="${file}" '$1 == f { print $2 }')
  limit="${limit:-0}"
  mark=""
  if [ "${limit}" -gt 0 ] && [ "${gz}" -gt "${limit}" ]; then
    mark="  OVER BUDGET"
    status=1
  fi
  printf '%-22s %10d %10d %10d%s\n' "${file}" "${raw}" "${gz}" "${limit}" "${mark}"
done
exit "${status}"
