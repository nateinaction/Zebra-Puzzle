# Lint and format hooks

The checks that run before a commit are defined once, in `flake.nix`
(`hooksFor`), using [git-hooks.nix](https://github.com/cachix/git-hooks.nix).
Three things read that one definition:

- **The dev shell** installs them as Git hooks when you enter it (`direnv`
  does this on `cd`). Nothing to run by hand.
- **CI** runs `nix build .#checks.x86_64-linux.pre-commit`, the same hooks over
  the whole tree.
- **You**, by hand: `nix flake check` or `nix develop -c prek run --all-files`.

Every tool comes from this flake's pinned nixpkgs (and `rustfmt` from
`rust-toolchain.toml`), so a hook cannot disagree with the dev shell or CI.
The generated `.pre-commit-config.yaml` is ignored; edit `flake.nix` instead.

## What runs

| Hook | Checks |
|---|---|
| file hygiene | trailing whitespace, final newline, line endings, YAML and JSON syntax, merge-conflict markers, case conflicts, symlinks, destroyed symlinks, large files, private keys |
| `rustfmt`, `taplo` | Rust and TOML formatting, with the pinned toolchain and `taplo.toml` |
| `shellcheck`, `actionlint`, `zizmor` | shell scripts, workflow syntax, and workflow security |
| `nixfmt`, `statix`, `deadnix` | the flake |
| `typos` | spelling (`_typos.toml` lists what to skip) |
| `no-commit-to-branch`, `gitleaks`, `conventional-commit` | commit time only: no commits on `master`, no secrets in the staged diff, and conventional commit subjects via `cocogitto` (CI also runs `gitleaks` over PR/push commit ranges and `pr-title.yml` checks PR titles) |

Clippy and the tests stay in CI (`ci.yml`): they take too long for a commit.

## Worktrees

The hooks directory and `core.hooksPath` are shared by every worktree of a
clone, but `.pre-commit-config.yaml` is a link in each working tree. A worktree
whose `flake.nix` has no hooks (an old branch) has the shared hook with no
config beside it; rebase it, or commit there with `--no-verify`.
