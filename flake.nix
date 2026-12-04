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
          fonts = with pkgs; [
            dejavu_fonts
            noto-fonts
            noto-fonts-cjk-sans
            noto-fonts-color-emoji
          ];
          desktop = with pkgs; [
            adwaita-icon-theme
            dconf
            garcon
            hicolor-icon-theme
            thunar
            xfce4-appfinder
            xfce4-notifyd
            xfce4-panel
            xfce4-settings
            xfce4-terminal
            xfconf
            xfdesktop
            xfwm4
          ];
          development = pkgs.mkShell {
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
              openssl
              (python3.withPackages (ps: [ ps.dbus-python ps.pygobject3 ]))
              vulkan-loader
              xdotool
              xdpyinfo
              xorg-server
              xwd
            ];

            FONTCONFIG_FILE = pkgs.makeFontsConf {
              fontDirectories = fonts;
              includes = [ "${pkgs.fontconfig.out}/etc/fonts/conf.d" ];
            };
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
        in
        {
          default = development;
          xfce = pkgs.mkShell {
            inputsFrom = [ development ];
            packages = desktop ++ [ pkgs.xprop ];
            inherit (development) FONTCONFIG_FILE VK_DRIVER_FILES;

            shellHook = ''
              export PLICOWARDEN_XFCE_CONFIG_DIRS="${pkgs.lib.makeSearchPath "etc/xdg" desktop}"
              export PLICOWARDEN_XFCE_DATA_DIRS="${pkgs.lib.makeSearchPathOutput "share" "share" desktop}"
            '';
          };
        }
      );
    };
}
