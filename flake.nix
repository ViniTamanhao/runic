{
  description = "Runic development environment";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

    rust-overlay = {
      url = "github:oxalica/rust-overlay";
      inputs.nixpkgs.follows = "nixpkgs";
    };
  };

  outputs = { nixpkgs, rust-overlay, ... }:
    let
      systems = [
        "x86_64-linux"
        "aarch64-linux"
        "x86_64-darwin"
        "aarch64-darwin"
      ];

      forAllSystems = nixpkgs.lib.genAttrs systems;
    in {
      devShells = forAllSystems (system:
        let
          pkgs = import nixpkgs {
            inherit system;
            overlays = [ rust-overlay.overlays.default ];
          };

          lib = pkgs.lib;
          isLinux = pkgs.stdenv.isLinux;

          rust = pkgs.rust-bin.fromRustupToolchainFile
            ./rust-toolchain.toml;

          linuxLibs = with pkgs; [
            wayland
            libxkbcommon
            vulkan-loader
            libGL
            dbus
            stdenv.cc.cc.lib

            libx11
            libxcursor
            libxi
            libxrandr
            libxcb
          ];
        in {
          default = pkgs.mkShell {
            packages = with pkgs; [
              rust
              python314
              just
              git
              pkg-config
              curl
            ] ++ lib.optionals isLinux [
              vulkan-tools
              wayland-utils
              patchelf
              binutils
              time
            ];

            buildInputs = lib.optionals isLinux linuxLibs;

            RUST_BACKTRACE = "1";

            shellHook = lib.optionalString isLinux ''
              export LD_LIBRARY_PATH="${lib.makeLibraryPath linuxLibs}:/run/opengl-driver/lib''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
            '';
          } // { };
        } // lib.optionalAttrs isLinux {
          # Additional shells can be introduced here later.
        });
    };
}
