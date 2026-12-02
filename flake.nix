{
  description = "Plicowarden Linux development and GUI testing environment";

  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs =
    { nixpkgs, ... }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
    in
    {
      devShells = nixpkgs.lib.genAttrs systems (
        system:
        let
          pkgs = import nixpkgs { inherit system; };
        in
        {
          default = pkgs.mkShell {
            nativeBuildInputs = with pkgs; [
              bun
              cargo
              clippy
              git
              pkg-config
              rustc
              rustfmt
            ];

            buildInputs = with pkgs; [
              fontconfig
              gtk4
              libx11
              libxcursor
              libxi
              libxinerama
              libxkbcommon
              libxrandr
              pango
              wayland
            ];

            packages = with pkgs; [
              curl
              dbus
              dejavu_fonts
              openssl
              (python3.withPackages (ps: [ ps.dbus-python ps.pygobject3 ]))
              vulkan-loader
              xdotool
              xdpyinfo
              xorg-server
              xwd
            ];

            FONTCONFIG_FILE = pkgs.makeFontsConf { fontDirectories = [ pkgs.dejavu_fonts ]; };
            VK_DRIVER_FILES = "${pkgs.mesa}/share/vulkan/icd.d/lvp_icd.${pkgs.stdenv.hostPlatform.parsed.cpu.name}.json";

            shellHook = ''
              export LD_LIBRARY_PATH="${pkgs.lib.makeLibraryPath [
                pkgs.libgbm
                pkgs.libdrm
                pkgs.pixman
                pkgs.stdenv.cc.cc.lib
                pkgs.libxkbcommon
                pkgs.vulkan-loader
                pkgs.libGL
              ]}''${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
            '';
          };
        }
      );
    };
}
