{
  description = "RuVox — desktop app for fast and local TTS for Russian texts and articles";

  inputs = {
    nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";
    flake-utils.url = "github:numtide/flake-utils";
    # Toolchain source that does not depend on the nixpkgs pin: see the
    # rustToolchain comment below.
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

        # Release-branch nixpkgs (NixOS 25.11/26.05) still ships rustc 1.96,
        # while opus1 0.3 declares rust-version 1.98.  CI builds with
        # dtolnay/rust-toolchain@stable, so take the toolchain from
        # rust-overlay and pin it deliberately: bump together with CI.
        rustToolchain = pkgs.rust-bin.stable."1.99.1".default;
        rustPlatform = pkgs.makeRustPlatform {
          rustc = rustToolchain;
          cargo = rustToolchain;
        };

        lib = pkgs.lib;

        # Single source of truth for the app version: the Tauri config the
        # release guard checks. A copied literal here drifted to 0.2.0 while
        # the app was at 0.7.0, so derive it instead.
        appVersion = (builtins.fromJSON (builtins.readFile ./src-tauri/tauri.conf.json)).version;

        # Runtime libs not in buildInputs (and therefore not picked up by
        # wrapGAppsHook3): mpv audio backends.  webkitgtk_4_1 / glib etc.
        # come in via buildInputs and the wrapper handles them.
        extraRuntimeLibs = with pkgs; [
          libpulseaudio
          pipewire
          alsa-lib
          # libayatana-appindicator is in buildInputs for the build, but
          # tauri's libappindicator-sys dlopens libayatana-appindicator3.so.1
          # at runtime, so it must also be on the wrapper's LD_LIBRARY_PATH —
          # otherwise the app panics on startup with
          # "Failed to load ayatana-appindicator3 or appindicator3 dynamic library".
          libayatana-appindicator
        ];

        extraRuntimeLibPath = lib.makeLibraryPath extraRuntimeLibs;

        # ttsd — Python subprocess wrapping Silero TTS.
        ttsd = pkgs.python312Packages.buildPythonApplication {
          pname = "ruvox-ttsd";
          version = "0.1.0";
          pyproject = true;
          src = ./ttsd;

          nativeBuildInputs = [ pkgs.python312Packages.hatchling ];

          propagatedBuildInputs = with pkgs.python312Packages; [
            torch
            numpy
            scipy
            pydantic
            omegaconf
            torchaudio
          ];

          # Tests depend on network (Silero model download) — run separately.
          doCheck = false;

          meta = {
            description = "RuVox TTS daemon (Silero TTS subprocess)";
            mainProgram = "ttsd";
          };
        };

        # ruvox — Tauri binary built via cargo-tauri.hook.
        #
        # Front-end is NOT a separate derivation: cargo-tauri.hook calls
        # `cargo tauri build`, which in turn runs the `beforeBuildCommand`
        # from tauri.conf.json (`pnpm build`).  pnpmConfigHook prepares an
        # offline node_modules from pnpmDeps so that `pnpm build` works in
        # the hermetic Nix sandbox.
        #
        # What the hook brings:
        #   - buildPhase: `cargo tauri build --bundles <tauriBundleType>`
        #     with CARGO_TARGET_DIR injected into config.toml (workaround
        #     for tauri#10190, cargo tauri ignores env var).
        #   - installPhase (Linux): unpacks target/bundle/deb/*/data/usr/*
        #     into $out, so the binary lands in $out/bin.
        #   - fixupScript (Linux): extends gappsWrapperArgs with
        #     WEBKIT_GST_ALLOWED_URI_PROTOCOLS=asset,
        #     GST_PLUGIN_SYSTEM_PATH_1_0 for tauri asset-protocol,
        #     and __NV_DISABLE_EXPLICIT_SYNC=1 for NVIDIA+Wayland.
        #
        # What wrapGAppsHook3 brings:
        #   - XDG_DATA_DIRS + GIO_EXTRA_MODULES + GI_TYPELIB_PATH on the
        #     wrapper, so WebKit can read GSettings schemas on NixOS and
        #     devicePixelRatio reports a sane value (see issue #2).
        #
        # What we add on top:
        #   - mpv binary in PATH (player).
        #   - ttsd binary in PATH only when withSilero = true (the Silero
        #     subprocess is opt-in; with withSilero = false the runtime
        #     probe in tts::availability::probe_silero greys the option
        #     out in Settings, and the native in-process engines handle all
        #     narration).
        #   - mpv audio-backend libs in LD_LIBRARY_PATH (pulse/pipewire/alsa
        #     are not in buildInputs because Tauri itself doesn't need them).
        #   - WEBKIT_DISABLE_DMABUF_RENDERER=1 for KDE Plasma 6 Wayland
        #     (see issue #3).
        mkRuvox = { withSilero ? false }: rustPlatform.buildRustPackage (finalAttrs: {
          pname = if withSilero then "ruvox-with-silero" else "ruvox";
          version = appVersion;
          src = ./.;

          cargoLock = {
            lockFile = ./Cargo.lock;
          };

          # cargo-tauri.hook builds from `buildAndTestSubdir` (the Tauri app)
          # while keeping the target dir at the workspace root. `cargoRoot` stays
          # unset on purpose: nixpkgs' cargoSetupHook validates
          # `$cargoRoot/Cargo.lock` against the vendored lock, and the workspace
          # lockfile lives at the repository root.
          buildAndTestSubdir = "src-tauri";

          # Pin pname here independently of withSilero — the pnpm
          # lockfile and the on-disk content of fetched deps are
          # identical for slim and full, so we want a single shared
          # fixed-output derivation. Inheriting `pname` from finalAttrs
          # would make the full build's pname leak into the deps
          # derivation name, change its hash, and break the build.
          pnpmDeps = pkgs.fetchPnpmDeps {
            pname = "ruvox";
            inherit (finalAttrs) version src;
            fetcherVersion = 4;
            # 2026-12-20: хеш пересчитан под pnpm из nixpkgs 26.11
            # (добавлена зависимость katex)
            hash = "sha256-W0M+QJmJ6wwOrgBYIfrTo1CtO82He6/wvu2q3NyfdRw=";
          };

          nativeBuildInputs = with pkgs; [
            cargo-tauri.hook
            nodejs_24
            pnpm
            pnpmConfigHook
            pkg-config
            wrapGAppsHook3
            # bindgenHook: sets LIBCLANG_PATH and BINDGEN_EXTRA_CLANG_ARGS
            # (with the C system header search paths from stdenv.cc) so
            # bindgen invocations in ort-sys's build script can find
            # `<stdio.h>` etc. inside the hermetic sandbox.
            rustPlatform.bindgenHook
          ];

          # Transitive deps (gtk3, glib, libsoup_3, wayland, x11, libGL,
          # fontconfig, dbus, ...) come in through webkitgtk_4_1 +
          # wrapGAppsHook3 and are injected into the wrapper automatically.
          buildInputs = with pkgs; [
            webkitgtk_4_1
            glib-networking
            libayatana-appindicator
            librsvg
            openssl
            mpv-unwrapped
            # onnxruntime — shared by the native ONNX engines (teratts,
            # gigaedge, silero-native; see silero-native/docs/architecture.md).
            # libonnxruntime.so at runtime via ORT_DYLIB_PATH (set in
            # preFixup). At build time `ort-sys` probes pkg-config for
            # libonnxruntime; nixpkgs onnxruntime ships a .pc, so the probe
            # succeeds and the build script becomes a no-op (no prebuilt
            # download, which the offline Nix sandbox would block anyway).
            onnxruntime
          ];

          # Single target is enough for Nix — we only want a usable binary,
          # not an OS-native package.  "deb" is the cheapest Linux bundle.
          tauriBundleType = "deb";

          preFixup = ''
            gappsWrapperArgs+=(
              --prefix PATH : ${lib.makeBinPath ([ pkgs.mpv ] ++ lib.optional withSilero ttsd)}
              --prefix LD_LIBRARY_PATH : ${extraRuntimeLibPath}
              --set-default WEBKIT_DISABLE_DMABUF_RENDERER 1
              --set-default ORT_DYLIB_PATH ${pkgs.onnxruntime}/lib/libonnxruntime.so
            )
          '';

          meta = {
            description =
              if withSilero
              then "RuVox — desktop app for fast and local TTS for Russian texts and articles (with Silero/Python ttsd)"
              else "RuVox — desktop app for fast and local TTS for Russian texts and articles";
            mainProgram = "ruvox-tauri";
            platforms = lib.platforms.linux;
          };
        });

        ruvox = mkRuvox { };
        ruvox-with-silero = mkRuvox { withSilero = true; };
      in
      {
        packages = {
          default = ruvox;
          inherit ruvox ruvox-with-silero ttsd;
        };

        devShells.default = import ./nix/devshell.nix { inherit pkgs; };

        apps.default = {
          type = "app";
          program = "${ruvox}/bin/ruvox-tauri";
        };
      });
}
