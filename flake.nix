{
  description = "Zebra Puzzle: Rust core compiled to wasm";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
    git-hooks = {
      url = "github:cachix/git-hooks.nix";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs =
    {
      nixpkgs,
      flake-utils,
      rust-overlay,
      git-hooks,
      ...
    }:
    flake-utils.lib.eachDefaultSystem (
      system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        # Pinned by rust-toolchain.toml so CI and the dev shell agree.
        rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
        rustPlatform = pkgs.makeRustPlatform {
          cargo = rust;
          rustc = rust;
        };
        # Kani is not in nixpkgs. This unpacks the release bundle the way
        # `cargo kani setup` would, and links the nightly it was built against,
        # so nothing is downloaded or installed outside the store. Built on
        # aarch64-darwin and by CI on x86_64-linux.
        kani =
          let
            version = "0.68.0";
            bundles = {
              aarch64-darwin = {
                target = "aarch64-apple-darwin";
                hash = "sha256-pdOaXV50glOlU6pi8pXGw5coeSeijl4yaR1/8u2gw5g=";
              };
              x86_64-linux = {
                target = "x86_64-unknown-linux-gnu";
                hash = "sha256-MuK0hNc+3gu/ZKLPCHnEJZQiSX2K7E7mfUSN6a54Q9M=";
              };
            };
            bundle = bundles.${pkgs.stdenv.hostPlatform.system} or null;
            # The nightly named in the bundle's `rust-toolchain-version`.
            toolchain = pkgs.rust-bin.nightly."2026-08-21".default.override {
              extensions = [
                "rustc-dev"
                "llvm-tools"
                "rust-src"
              ];
            };
          in
          if bundle == null then
            null
          else
            pkgs.stdenv.mkDerivation {
              pname = "kani";
              inherit version;
              src = pkgs.fetchurl {
                url = "https://github.com/model-checking/kani/releases/download/kani-${version}/kani-${version}-${bundle.target}.tar.gz";
                inherit (bundle) hash;
              };
              sourceRoot = "kani-${version}";
              nativeBuildInputs = pkgs.lib.optional pkgs.stdenv.hostPlatform.isLinux pkgs.autoPatchelfHook;
              buildInputs = pkgs.lib.optionals pkgs.stdenv.hostPlatform.isLinux [
                pkgs.stdenv.cc.cc.lib
                pkgs.zlib
              ];
              dontFixup = pkgs.stdenv.hostPlatform.isDarwin;
              # kani-compiler links librustc_driver, which the nightly carries.
              preFixup = pkgs.lib.optionalString pkgs.stdenv.hostPlatform.isLinux ''
                addAutoPatchelfSearchPath ${toolchain}/lib
              '';
              installPhase = ''
                mkdir -p $out/bin $out/kani-${version}
                cp -r . $out/kani-${version}
                ln -s ${toolchain} $out/kani-${version}/toolchain
                # goto-cc preprocesses with a tool named gcc.
                ln -s ${pkgs.stdenv.cc}/bin/cc $out/kani-${version}/bin/gcc
                for name in cargo-kani kani; do
                  cat > $out/bin/$name <<EOF
                #!${pkgs.runtimeShell}
                export KANI_HOME=$out
                export PATH=$out/kani-${version}/bin:${toolchain}/bin:\$PATH
                exec -a $name $out/kani-${version}/bin/kani-driver "\$@"
                EOF
                  chmod +x $out/bin/$name
                done
              '';
            };
        # The repo's lint and format hooks, defined once. The dev shell installs
        # them as Git hooks and `checks.pre-commit` runs the same set over the
        # whole tree (CI and `nix flake check`). The hook framework writes
        # `.pre-commit-config.yaml` (ignored) and takes every tool from this
        # flake's nixpkgs, so the hooks and the dev shell cannot disagree.
        #
        # Hooks that read repository state have nothing to read inside the
        # sandbox `checks.pre-commit` runs in, so `withRepo` adds them to the
        # installed hook only.
        hooksFor =
          { withRepo }:
          let
            shared = {
              # These default to stages that include pre-push, where a fixer
              # would rewrite files mid-push; they run at commit only.
              trim-trailing-whitespace = {
                enable = true;
                stages = [ "pre-commit" ];
              };
              end-of-file-fixer.enable = true;
              mixed-line-endings.enable = true;
              check-yaml.enable = true;
              check-json.enable = true;
              check-merge-conflicts.enable = true;
              check-case-conflicts.enable = true;
              check-symlinks.enable = true;
              detect-private-keys.enable = true;
              check-added-large-files = {
                enable = true;
                stages = [ "pre-commit" ];
              };
              shellcheck = {
                enable = true;
                # direnv syntax, not shell.
                excludes = [ "^\\.envrc$" ];
              };
              actionlint.enable = true;
              zizmor = {
                enable = true;
                args = [ "--offline" ];
              };
              nixfmt.enable = true;
              statix.enable = true;
              deadnix.enable = true;
              # Spelling in code, comments and docs. _typos.toml holds the
              # allowed terms.
              typos.enable = true;
              taplo.enable = true;
              destroyed-symlinks = {
                enable = true;
                name = "detect destroyed symlinks";
                entry = "${pkgs.python3Packages.pre-commit-hooks}/bin/destroyed-symlinks";
                types = [ "file" ];
              };
              # The toolchain CI uses, from rust-toolchain.toml; the nixpkgs
              # one could format differently.
              rustfmt = {
                enable = true;
                packageOverrides = {
                  cargo = rust;
                  rustfmt = rust;
                };
              };
            };
            repoOnly = {
              # Work lands on main through a pull request.
              no-commit-to-branch = {
                enable = true;
                settings.branch = [ "main" ];
              };
              # Scans what is staged, so a secret is stopped before history.
              gitleaks.enable = true;
              # The release job reads conventional commit subjects, so a commit
              # whose subject is not one is stopped here, and by pr-title on PRs.
              conventional-commit = {
                enable = true;
                name = "conventional commit";
                entry = "${pkgs.cocogitto}/bin/cog verify --ignore-merge-commits --ignore-fixup-commits --file";
                stages = [ "commit-msg" ];
                always_run = true;
              };
            };
          in
          git-hooks.lib.${system}.run {
            src = ./.;
            default_stages = [ "pre-commit" ];
            hooks = shared // pkgs.lib.optionalAttrs withRepo repoOnly;
          };
        hooks = hooksFor { withRepo = true; };
        # The static site: built from the locked sources with no network, so
        # building twice gives the same bytes. Exposes a secondary `profile`
        # output holding the pre-wasm-opt binary (with Rust function names) for
        # twiggy size attribution without affecting shipped `$out` bytes.
        site = rustPlatform.buildRustPackage {
          pname = "zebra-site";
          version = "0.0.0";
          outputs = [
            "out"
            "profile"
          ];
          src = pkgs.lib.fileset.toSource {
            root = ./.;
            fileset = pkgs.lib.fileset.unions [
              ./Cargo.toml
              ./Cargo.lock
              ./clippy.toml
              ./rust-toolchain.toml
              ./crates
              ./site
            ];
          };
          cargoLock.lockFile = ./Cargo.lock;
          nativeBuildInputs = [
            pkgs.wasm-bindgen-cli
            pkgs.binaryen
            pkgs.perl
          ];
          doCheck = false;
          auditable = false;
          dontCargoInstall = true;
          buildPhase = ''
            runHook preBuild
            # cargo's source copy lives in a randomly named build directory, and
            # a dependency hashes its manifest path into the binary. Point cargo
            # at the immutable vendor directory in the store instead.
            mkdir -p "$NIX_BUILD_TOP/cargo-home"
            sed "s|$NIX_BUILD_TOP/cargo-vendor-dir|$cargoDeps|g" "$NIX_BUILD_TOP/.cargo/config.toml" \
              > "$NIX_BUILD_TOP/cargo-home/config.toml"
            export CARGO_HOME="$NIX_BUILD_TOP/cargo-home"
            # The sandbox's build directory has a random name; keep it out of
            # the binary's embedded source paths so two builds match.
            export RUSTFLAGS="--remap-path-prefix=$NIX_BUILD_TOP=/build"
            # Some dependencies draw random constants at compile time; a fixed
            # seed makes them the same every build.
            export CONST_RANDOM_SEED=zebra-puzzle-site
            # Build from the source's store path, whose name depends only on its
            # contents, so manifest paths (which a dependency hashes) are stable.
            cargo build --release --frozen --target wasm32-unknown-unknown \
              --manifest-path "$src/Cargo.toml" --target-dir target \
              -p zebra-web --bin zebra-web
            # A dependency names one export after a hash of a build path. It only
            # labels code for wasm splitting, which this site does not use, so
            # pin it to a constant and the output is the same on every machine.
            perl -pi -e 's/(_WASM_SPLIT_MARKER_)[0-9a-f]{16}/''${1}0000000000000000/g' \
              target/wasm32-unknown-unknown/release/zebra-web.wasm
            wasm-bindgen --target web --no-typescript --out-dir out \
              target/wasm32-unknown-unknown/release/zebra-web.wasm
            # Only the features rustc emits for wasm32, not every experimental one.
            # rustc places the wasm32 stack at 1 MiB and static data above it, so
            # addresses below 1024 are unused (`--low-memory-unused`).
            wasm-opt -Oz --converge --low-memory-unused \
              --strip-debug --strip-producers --strip-target-features \
              --enable-bulk-memory --enable-sign-ext --enable-nontrapping-float-to-int \
              --enable-reference-types --enable-multivalue --enable-mutable-globals \
              -o out/zebra-web_bg.opt.wasm out/zebra-web_bg.wasm
            mv out/zebra-web_bg.opt.wasm out/zebra-web_bg.wasm
            runHook postBuild
          '';
          installPhase = ''
            runHook preInstall
            mkdir -p $out/assets
            cp site/manifest.webmanifest site/favicon.svg site/_headers $out/
            style_hash=$(sha256sum crates/web/style.css | cut -c1-12)
            js_hash=$(sha256sum out/zebra-web.js | cut -c1-12)
            wasm_hash=$(sha256sum out/zebra-web_bg.wasm | cut -c1-12)
            style_name="style.''${style_hash}.css"
            js_name="zebra-web.''${js_hash}.js"
            wasm_name="zebra-web_bg.''${wasm_hash}.wasm"
            cp crates/web/style.css "$out/assets/$style_name"
            cp out/zebra-web.js "$out/assets/$js_name"
            cp out/zebra-web_bg.wasm "$out/assets/$wasm_name"
            sed \
              -e "s|__ZEBRA_WEB_JS__|assets/$js_name|g" \
              -e "s|__ZEBRA_WEB_WASM__|assets/$wasm_name|g" \
              site/start.js > out/start.js
            start_hash=$(sha256sum out/start.js | cut -c1-12)
            start_name="start.''${start_hash}.js"
            cp out/start.js "$out/assets/$start_name"
            sed \
              -e "s|__STYLE_CSS__|assets/$style_name|g" \
              -e "s|__START_JS__|assets/$start_name|g" \
              -e "s|__ZEBRA_WEB_JS__|assets/$js_name|g" \
              -e "s|__ZEBRA_WEB_WASM__|assets/$wasm_name|g" \
              site/index.html > $out/index.html
            version=$(cat "$out/index.html" "$out/manifest.webmanifest" "$out/favicon.svg" "$out/assets/$style_name" "$out/assets/$start_name" "$out/assets/$js_name" "$out/assets/$wasm_name" | sha256sum | cut -c1-16)
            sed \
              -e "s|__VERSION__|$version|g" \
              -e "s|__STYLE_CSS__|assets/$style_name|g" \
              -e "s|__START_JS__|assets/$start_name|g" \
              -e "s|__ZEBRA_WEB_JS__|assets/$js_name|g" \
              -e "s|__ZEBRA_WEB_WASM__|assets/$wasm_name|g" \
              site/sw.js > $out/sw.js
            mkdir -p $profile
            cp target/wasm32-unknown-unknown/release/zebra-web.wasm $profile/zebra-web.wasm
            runHook postInstall
          '';
        };
      in
      {
        checks.pre-commit = hooksFor { withRepo = false; };
        packages.site = site;
        packages.default = site;
        # Lightweight shell for CI `check` and `fuzz` jobs: excludes Kani (which
        # pulls a second nightly toolchain), coverage/mutation/dev-only tools,
        # and pre-commit hooks.
        devShells.ci = pkgs.mkShell {
          packages = [
            rust
            pkgs.wasm-bindgen-cli
            pkgs.cargo-machete
            pkgs.cargo-nextest
            pkgs.cargo-fuzz
            pkgs.binaryen
            pkgs.twiggy
            pkgs.nodejs
            pkgs.gh
          ];
        };
        devShells.default = pkgs.mkShell {
          packages = [
            rust
            pkgs.wasm-bindgen-cli
            pkgs.wasm-pack
            pkgs.cargo-deny
            pkgs.cargo-machete
            pkgs.cargo-fuzz
            pkgs.cargo-mutants
            pkgs.cargo-llvm-cov
            pkgs.cargo-nextest
            pkgs.cocogitto
            pkgs.gitleaks
            pkgs.taplo
            pkgs.trunk
            pkgs.binaryen
            pkgs.twiggy
            pkgs.nodejs
            pkgs.gh
          ]
          ++ pkgs.lib.optional (kani != null) kani
          ++ pkgs.lib.optional pkgs.stdenv.hostPlatform.isLinux pkgs.valgrind
          ++ hooks.enabledPackages;
          # Installs the hooks on entry; a no-op outside a checkout. CI runs
          # the checks itself, so it skips the install.
          shellHook = ''
            if [ -z "''${CI:-}" ]; then
              ${hooks.shellHook}
            fi
          '';
        };
      }
    );
}
