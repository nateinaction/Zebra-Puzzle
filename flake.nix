{
  description = "Zebra Puzzle: Rust core compiled to wasm";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { self, nixpkgs, flake-utils, rust-overlay }:
    flake-utils.lib.eachDefaultSystem (system:
      let
        pkgs = import nixpkgs {
          inherit system;
          overlays = [ (import rust-overlay) ];
        };
        # Pinned by rust-toolchain.toml so CI and the dev shell agree.
        rust = pkgs.rust-bin.fromRustupToolchainFile ./rust-toolchain.toml;
      in {
        devShells.default = pkgs.mkShell {
          packages = [
            rust
            pkgs.wasm-bindgen-cli
            pkgs.wasm-pack
            pkgs.cargo-deny
            pkgs.trunk
            pkgs.binaryen
            pkgs.nodejs
            pkgs.gh
          ];
        };
      });
}
