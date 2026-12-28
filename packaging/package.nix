{ lib, rustPlatform, pkg-config, patchelf, dbus, fontconfig, zstd, libGL, libxkbcommon, wayland, xorg, webkitgtk_4_1 }:

let
  # What the program opens while it runs: the window, and its own window for the pages of the Nexus.
  opened = [ libGL libxkbcommon wayland xorg.libX11 xorg.libXcursor xorg.libXi xorg.libXrandr xorg.libxcb webkitgtk_4_1 fontconfig ];
in
rustPlatform.buildRustPackage {
  pname = "linmods";
  version = (lib.importTOML ../Cargo.toml).package.version;

  src = lib.cleanSource ../.;
  cargoLock.lockFile = ../Cargo.lock;

  nativeBuildInputs = [ pkg-config patchelf ];
  buildInputs = [ dbus fontconfig zstd ];

  # The tests want programs and folders of a common system. They run in the CI.
  doCheck = false;

  postInstall = ''
    install -Dm644 packaging/linmods.desktop -t $out/share/applications
    install -Dm644 assets/linmods.svg -t $out/share/icons/hicolor/scalable/apps
  '';

  # In the program and not in LD_LIBRARY_PATH, which Steam and the tools that it starts would get too.
  postFixup = ''
    patchelf --add-rpath ${lib.makeLibraryPath opened} $out/bin/linmods
  '';

  meta = {
    description = "Native Linux mod manager for Steam, Heroic, Lutris and Bottles games";
    homepage = "https://github.com/LinCastr/linmods";
    license = lib.licenses.gpl3Plus;
    mainProgram = "linmods";
    platforms = [ "x86_64-linux" ];
  };
}
