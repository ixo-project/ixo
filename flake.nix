{
  description = "Ixo Browser — ultra-lightweight, GPU-accelerated native Rust web browser";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
  };

  outputs = { self, nixpkgs }:
    let
      supportedSystems = [ "x86_64-linux" ];
      forAllSystems = f: nixpkgs.lib.genAttrs supportedSystems (system: f system);
      release = builtins.fromJSON (builtins.readFile ./packaging/nix/release.json);
    in
    {
      packages = forAllSystems (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          runtimeLibs = with pkgs; [
            stdenv.cc.cc.lib
            alsa-lib
            at-spi2-atk
            at-spi2-core
            atk
            cairo
            cups
            dbus
            expat
            fontconfig
            freetype
            gdk-pixbuf
            glib
            gtk3
            libdrm
            libgbm
            libGL
            libglvnd
            libxkbcommon
            mesa
            nspr
            nss
            pango
            systemd
            vulkan-loader
            wayland
            xorg.libX11
            xorg.libXcomposite
            xorg.libXcursor
            xorg.libXdamage
            xorg.libXext
            xorg.libXfixes
            xorg.libXi
            xorg.libXrandr
            xorg.libXrender
            xorg.libXtst
            xorg.libxcb
            zlib
          ];
          ixoPkg = pkgs.stdenv.mkDerivation {
            pname = "ixo";
            version = release.version;

            src = pkgs.fetchurl {
              url = release.url;
              hash = release.hash;
            };

            nativeBuildInputs = with pkgs; [
              autoPatchelfHook
              makeWrapper
            ];

            buildInputs = runtimeLibs;

            dontBuild = true;
            dontStrip = true;

            installPhase = ''
              runHook preInstall

              mkdir -p $out/opt/ixo $out/bin \
                       $out/share/applications \
                       $out/share/icons/hicolor/128x128/apps \
                       $out/share/pixmaps

              cp -a ./* $out/opt/ixo/
              rm -f $out/opt/ixo/install.sh $out/opt/ixo/uninstall.sh \
                    $out/opt/ixo/ixo.desktop $out/opt/ixo/ixo.png

              chmod 755 $out/opt/ixo/ixo
              cp ixo.png $out/share/icons/hicolor/128x128/apps/ixo.png
              cp ixo.png $out/share/pixmaps/ixo.png
              sed "s|^Exec=ixo|Exec=$out/bin/ixo|; s|^TryExec=ixo|TryExec=$out/bin/ixo|; s|^Icon=ixo$|Icon=$out/share/icons/hicolor/128x128/apps/ixo.png|" \
                ixo.desktop > $out/share/applications/ixo.desktop

              makeWrapper $out/opt/ixo/ixo $out/bin/ixo \
                --prefix LD_LIBRARY_PATH : "$out/opt/ixo:${pkgs.lib.makeLibraryPath runtimeLibs}"

              runHook postInstall
            '';

            meta = with pkgs.lib; {
              description = "Ultra-lightweight, privacy-first, GPU-accelerated native Rust web browser";
              homepage = "https://github.com/ixo-project/ixo";
              license = licenses.mit;
              platforms = [ "x86_64-linux" ];
              mainProgram = "ixo";
            };
          };
        in
        {
          default = ixoPkg;
          ixo = ixoPkg;
        }
      );

      apps = forAllSystems (system: {
        default = {
          type = "app";
          program = "${self.packages.${system}.default}/bin/ixo";
        };
      });
    };
}
