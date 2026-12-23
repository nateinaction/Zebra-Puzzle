#!/usr/bin/env bash
# Run every fuzz target for SECONDS (default 60) each. A crash fails the run
# and leaves its input under fuzz/artifacts. cargo-fuzz needs nightly compiler
# flags; RUSTC_BOOTSTRAP=1 lets the pinned compiler from the dev shell accept
# them, so no extra nightly toolchain is needed.
set -euo pipefail

seconds="${1:-60}"
cd "$(dirname "$0")/../fuzz"
export RUSTC_BOOTSTRAP=1
# The sanitizer is off (--sanitizer none below): the Nix compiler ships no ASan
# runtime, and the workspace forbids `unsafe`, so what is checked is panics and
# the asserts in each target.

for target in params_decode data_from_json terminal_parse; do
  cargo fuzz run --sanitizer none "$target" -- -max_total_time="$seconds"
done
