{
  description = "前端 / server-cli (x86_64/aarch64) / Tauri Linux x86 / Android APK 开发编译环境";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-26.05";
  };

  outputs =
    { nixpkgs, ... }:
    let
      env = import ./flake_pkgs_let.nix { inherit nixpkgs; };
      inherit (env)
        system
        pkgs
        basePackages
        rustPackages
        desktopPackages
        android
        jsPackages
        zigPackages
        ;
    in
    {
      devShells.${system}.default = pkgs.mkShell {
        packages =
          basePackages.all
          ++ rustPackages.packages
          ++ desktopPackages.packages
          ++ android.packages
          ++ jsPackages
          ++ zigPackages;

        env = rustPackages.env // desktopPackages.env // android.env;

        shellHook = ''
          export CC=gcc
          export CXX=g++
          export PATH="$HOME/.cargo/bin:/run/current-system/sw/bin:/etc/profiles/per-user/$USER/bin:$PATH"

          echo "==========================================================="
          echo "== FileUni devShell =="
          echo "  Rust 工具链由 rustup 管理，首次进入请执行："
          echo "    rustup toolchain install nightly-2027-01-01 && rustup default nightly-2027-01-01"
          echo "  编译统一用 ./script/build.sh（zig 交叉编译，Rust nightly-2027-01-01）"
          echo "  bun 依赖："
          echo "    bun install"
          echo "==========================================================="
          case "$-" in *i*) ;; *) export __FISH_DEVSHELL=skip ;; esac
          if [ -z "''${__FISH_DEVSHELL:-}" ] && [ -t 0 ] && command -v fish >/dev/null 2>&1; then
            export __FISH_DEVSHELL=1
            exec fish
          fi
        '';
      };
    };
}
