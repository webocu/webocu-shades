# Contributing to WebOCU Shades

Thanks for your interest. Bug reports, fixes, translations and new looks are welcome. This page explains how the project is built and checked, and what a change has to respect.

By contributing you agree that your contribution is licensed under the [MIT License](LICENSE) of this project.

## Ground rules

- Open an issue before a large change, so the direction can be agreed first.
- Keep a pull request to one topic. Describe *why* in the pull request, not only what.
- `make check` has to pass; CI runs it.
- Do not edit generated directories: `build/`, `target/` and `dist/` are made by `make` and not tracked.
- Never commit a TV address, a password or a key.

## Development environment

Docker and make are the only host requirements. Everything else (the webOS NDK, Rust, the SDL-webOS
build, busybox for the script tests) lives in the image `tools/Dockerfile` builds.

```sh
make                 # the targets
make check           # rustfmt, clippy (desktop + ARM), sh -n, unit tests, script tests, ARM build, ipk
make test            # unit tests, and tools/test-*.sh under busybox sh and dash
make shot KEYS="D O" # a simulator frame -> build/shot.png
make sim             # the app in a desktop window (WSLg/X11)
```

### Checking a change without a TV

`make shot` draws one frame of the simulator over a made-up picture: the panel opens, then `KEYS`
are pressed: `U D L R` arrows, `O` OK, `B` Back, `H` hide the panel, `P` screen off/on, `W` wait
for the workers, `M<x>,<y>` the pointer, `C` a click, `T<ms>` the capture time after the last key.
`PREFS=file.json` starts from those settings (the file is not written), `NOROOT=1` plays a TV
without root.

## Architecture in one page

| File | Role |
|---|---|
| `src/main.rs` | the loop: window, events, panel open/close, the start ring, the layer, Eco, schedule, autostart |
| `src/panel.rs` | the panel: layout, drawing, the remote's focus, the pointer |
| `src/menu.rs` | the Settings window (WebOCU Dock's): the rail, the rows, lists and sliders, About |
| `src/shade.rs` | tints, presets, the layer's colour (premultiplied for the compositor) |
| `src/prefs.rs` | every option (kind, range, default), the settings file, the palette |
| `src/corner.rs` | the hot corner: the 2 s rest, the input region |
| `src/schedule.rs`, `src/clock.rs` | the schedule's window and its boundaries; the wall clock |
| `src/tv.rs`, `src/luna.rs` | requests to the TV: as the app, then as root; the simulator's TV |
| `src/ui.rs`, `paint.rs`, `text.rs` | textures, rounded shapes, text, the toast |
| `pkg/scripts/autostart.sh` | Start with TV and the watchdog (root, busybox sh) |
| `tools/sdl-webos-shades.patch` | what SDL-webOS needed for a window that lets input through |

Window, input, drawing and the bus are WebOCU Dock's kit, copied rather than shared, as in WebOCU
Settings.

## Code conventions

- **Comments explain why**: firmware behaviour, the compositor's rules, why a check exists. Match the
  density and the register of the code around them.
- **Code and comments are in English.** Strings for the screen live in `assets/strings.tsv`: a header
  `key en ru de es fr pl sr uk`, one row per key, tab-separated. An empty cell reads as English. The
  tests check that every row has a cell per language.
- **Scripts that run on the TV** are POSIX sh for BusyBox: `make lint` runs `sh -n` under both, and
  their tests (`tools/test-*.sh`) run under busybox sh and dash.
- Keep line endings as the repository sets them (`.gitattributes`, `.editorconfig`).

## Releasing

1. Set the version in `Cargo.toml` and update [CHANGELOG.md](CHANGELOG.md).
2. `make check` writes `dist/webocu.shades_<version>_arm.ipk`.
3. Tag `v<version>` and attach the `.ipk` to a GitHub release.
4. Update the catalog ([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)) with
   that same file.
