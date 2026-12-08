# Verification tooling and cross-platform determinism for the core

Answers #10 (context: #4 requirements, #5 leaderboard constraints). Each claim cites the page that owns it. Items marked **Unverified** were not confirmed from a primary source during this research.

## Recommendation

1. **Pin the PRNG.** Use `rand_chacha::ChaCha8Rng` (or `ChaCha20Rng`) seeded with `from_seed([u8; 32])`, with the 32 bytes derived by us (e.g. a hash of the domain-tagged params). Do not use `StdRng` or `SmallRng`, and do not rely on `seed_from_u64`.
2. **Own the sampling code.** Write our own shuffle and bounded-integer routines on top of raw `next_u32`/`next_u64` output. Do not call `gen_range`, `shuffle` or `SliceRandom` from `rand` in generation.
3. **Integers only, ordered containers only.** No `f32`/`f64` in generation. Use `Vec`, `BTreeMap` and `BTreeSet`, never `HashMap`/`HashSet` iteration. Use fixed-width integers (`u32`/`u64`), never `usize` in anything hashed, seeded or serialized.
4. **Golden vectors** committed to the repo, run on native and wasm32 in CI.
5. **Verification stack.** Brute-force independent solver (plain Rust, shares only the types), proptest for property tests, Kani for small bounded proofs of the pure helpers (clue satisfaction, index arithmetic). Kani cannot prove the full generator.

## Determinism: what is and is not guaranteed

### PRNG
- The Rand book says PRNGs and other stochastic algorithms are expected to be portable and reproducible across platforms and patch releases, tested against reference vectors. Minor releases may still make value-breaking changes if well motivated and noted in the CHANGELOG. `StdRng` and `SmallRng` are explicitly non-portable and may change output in any release. ([Rand book: reproducibility](https://rust-random.github.io/book/crate-reprod.html))
- Consequence: pin the exact `rand_chacha`/`rand_core` versions in `Cargo.lock` and treat any bump as a `generatorVersion` bump unless the golden vectors still pass.
- `rand_chacha` describes its generators as "deterministic and portable" and tested against reference vectors. ([rand_chacha docs](https://docs.rs/rand_chacha/latest/rand_chacha/))
- `SeedableRng::seed_from_u64` does not name its algorithm in the docs, and the docs say changing it is a value-breaking change. ([rand_core SeedableRng](https://docs.rs/rand_core/latest/rand_core/trait.SeedableRng.html)) Use `from_seed` with an explicit 32-byte seed instead. This also fits #5's seed derivation (`H(canonicalEncode(params) ...)` or VRF output).
- The Rand book notes portable code should never sample `usize`/`isize` directly, since width differs between native 64-bit and wasm32. Sample `u32`/`u64`.
- Whether `rand`'s `gen_range`/`shuffle` are value-stable across versions is **not addressed** by the reproducibility page. Avoid them. Hand-written Fisher-Yates and rejection sampling over `next_u32` are about 20 lines and fully in our control.
- Do not use OS entropy (`getrandom`) inside the core. The seed is an input. (Design rule following from #4's "no I/O".)

### Floats
- Rust's float RFC 3514 specifies `+ - * / % abs copysign mul_add sqrt` and casts as IEEE 754 with round-to-nearest-even, no flush-to-zero. NaN sign and payload are non-deterministic, may differ between const-eval and runtime, and wasm is listed as a target where payloads can vary. ([RFC 3514](https://rust-lang.github.io/rfcs/3514-float-semantics.html))
- The std docs state `sin`, `cos`, `exp`, `ln`, `powf` have "non-deterministic" precision that "varies by platform, Rust version, and can even differ within the same execution". `sqrt` and `mul_add` are guaranteed correctly rounded. ([std f64](https://doc.rust-lang.org/std/primitive.f64.html))
- The WebAssembly spec says NaN results have non-deterministic sign and payload; integer add/sub/mul are modulo 2^N and deterministic; div/rem by zero are partial. ([Wasm spec, numerics](https://webassembly.github.io/spec/core/exec/numerics.html))
- Conclusion: basic IEEE ops are deterministic apart from NaN bits, but transcendentals are not, and auditing is costlier than avoiding floats. The rule "no float math in generation" is correct and cheap. Floats are fine in UI code that never feeds back into the puzzle.

### Hash-map order
- `HashMap` iteration is "arbitrary", and the default hasher is randomly seeded per instance (SipHash 1-3 today, "subject to change at any point"). ([std HashMap](https://doc.rust-lang.org/std/collections/struct.HashMap.html)) So even native-to-native runs differ. Use `BTreeMap`/`BTreeSet` or sorted `Vec`s. A `HashMap` is acceptable only for lookups whose iteration never affects output. Enforcing this with a clippy `disallowed_types` lint on the core crate is **unverified**.

### Other portability hazards (derived, not separately cited)
- `usize` is 32 bits on wasm32 and 64 on native. Overflowing `usize` arithmetic or casts can differ. Use explicit widths.
- Integer overflow panics in debug but wraps in release unless `overflow-checks` is set. Use `checked_*`/`wrapping_*` explicitly.
- Serialization of the canonical params and records must be byte-defined (length-prefixed, little-endian), not `Debug` or serde-default formats.

### Golden vectors
- Commit tables of `(params, seed) -> puzzle (grid + clue list)` plus raw first-N PRNG outputs for a pinned seed. Run the same test file natively and under wasm32 (e.g. `wasm-pack test --node`; exact runner **unverified**). Any diff fails CI and requires a `generatorVersion` bump (matches #5 principle 4).
- Also hash a large batch (e.g. 1000 seeds across sizes) into one committed digest to catch drift cheaply.

## Verification tooling

### Independent brute-force solver
- Plain Rust, sharing only data types and the clue-satisfaction predicate with the generator. Enumerate permutations per category with backtracking, count solutions, stop at 2. Used for: uniqueness, per-clue necessity (remove each clue, expect count >= 2), and the exhaustive minimum-clue search on small boards (#4 open question on the cutoff). Run in CI on a fixed seed corpus plus proptest-generated seeds.
- The verifier from #5 principle 6 (clue satisfaction against a grid) should be the single shared function and the solver's oracle, with hand-written golden cases testing it.

### proptest
- Proptest persists failing seeds in `proptest-regressions` files, replays them first, and recommends committing them. ([proptest: failure persistence](https://proptest-rs.github.io/proptest/proptest/failure-persistence.html))
- Suggested properties: generated puzzle has exactly one solution (via brute force); every clue is necessary; generation is pure (same params gives equal output twice); the solution satisfies all clues; canonical encoding round-trips; the verifier accepts the true grid and rejects any single-cell mutation.
- Deterministic RNG configuration (`rng_algorithm`, env var) was not confirmed from the pages read. **Unverified**. Our generator takes an explicit seed, so proptest only needs to generate `(params, seed)`.

### Kani: what it can and cannot check
Facts from the docs:
- Proof harnesses are `#[kani::proof]` functions with no parameters, using symbolic inputs from `kani::any()`; the engine is CBMC. ([attributes](https://model-checking.github.io/kani/reference/attributes.html))
- Loops need a bound via `#[kani::unwind(n)]`. Too low gives unwinding-assertion failures. Proofs cover only inputs up to the bound, so larger-size bugs can be missed, and cost grows quickly with the bound. ([loop unwinding](https://model-checking.github.io/kani/tutorial-loop-unwinding.html))
- Floats are supported but some operations are over-approximated, causing spurious failures. Concurrency is out of scope (compiled as sequential). Stack unwinding on panic is not supported. Trait objects and other advanced features are partial. ([feature support](https://model-checking.github.io/kani/rust-feature-support.html))
- Function contracts (`requires`/`ensures`, `proof_for_contract`, `stub_verified`) are experimental behind `-Z function-contracts`. ([contracts](https://model-checking.github.io/kani/reference/experimental/contracts.html))
- Official install targets are x86_64 Linux, x86_64 macOS and aarch64 macOS, via `cargo install --locked kani-verifier` and `cargo kani setup`. ([install guide](https://model-checking.github.io/kani/install-guide.html)) Wasm is not mentioned, so Kani analyses the host build, not the wasm build.

Implications for this core (our inference):
- **Good fits**: clue-satisfaction predicates for each clue type on small fixed boards with symbolic grids; index/offset arithmetic (between, near, directional) for no overflow, out-of-bounds or panic; canonical encoder/decoder round-trip for bounded length; shuffle and bounded-sampling helpers (output is a permutation, index in range); a tiny solver on a fixed small board.
- **Poor fits**: the full generator and minimality search (nested permutation loops, unwind blows up); anything running the ChaCha implementation (heavy, third-party); uniqueness for all board sizes (board sizes are parameters in #4, so a proof covers only the sizes harnessed).
- **Cannot check**: native/wasm equivalence (Kani sees one target), PRNG output stability, float behavior on real hardware, generator quality, or that a clue set is minimal in general.
- Treat Kani as complementary: it exhaustively proves small-board predicates that proptest only samples. Keep harnesses in `#[cfg(kani)]` modules and run `cargo kani` as a separate CI job.

## Open items for follow-up
- Confirm proptest deterministic-seed config and the wasm test runner commands.
- Decide the size cutoff for the exhaustive minimum search from measured brute-force timings.
- Confirm Kani CI action configuration and toolchain pinning (the install guide does not cover pinning).
