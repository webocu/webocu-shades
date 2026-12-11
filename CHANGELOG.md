# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.1.0] - 2026-12-11

The first version: a dimming and tint layer over any app, with a panel in the top-left corner.

### Added

- A full-screen layer over whatever the TV shows: dimming 0–90 %, and one of 15 tints (Warm, Amber,
  Orange, Red, Crimson, Rose, Magenta, Purple, Blue, Cyan, Teal, Green, Lime, Yellow, Sepia) at
  0–80 %. Nine presets (Night, Cinema, Reading, Red night, Evening, Dark room, Soft, Vintage, Cool)
  and Custom, which a hand on dimming, tint or strength switches to.
- The panel, after LG's Quick Settings: settings, on/off and close at the top, the preset, then
  tiles for dimming, tint, strength, Eco mode, the schedule, Start with TV, and the schedule's start
  and end. Remote: arrows, OK, Back; OK holds the preset, the tint, Eco or a level, and ◀ ▶ change
  it. Pointer: hover, click, the wheel.
- The Settings window (⚙), built as WebOCU Dock's: the app's language (the TV's or one of eight), its
  theme (dark or light, a contrast theme, 28 accent colours), the panels' transparency (0–70 %, as in
  WebOCU Settings), and About.
- At every start a ring shows in the top-left corner at once and shrinks into it, where the panel
  opens.
- While the panel is hidden the window takes no input outside a 32 px corner at the top left: the
  remote and the pointer reach the app below. The pointer resting there for 2 s, a click there, or
  launching the app again opens the panel. Back, a click beside it, or 15 s without input closes it.
- Eco mode: the TV's own energy saving (Off, Minimum, Medium, Maximum), shown as the TV says and set
  on it at once (`energySaving` with `energySavingModified`, as the app, else as root through the
  Homebrew Channel).
- Schedule: the layer comes on at Start and goes off at End, every day, overnight windows included.
  A hand on the on/off button wins until the next boundary.
- Start with TV (root): `pkg/scripts/autostart.sh` links a copy of itself into the Homebrew Channel's
  init.d. Its daemon opens the app at boot without the panel and opens it again when it has ended,
  unless the user closed it with ✕ or the screen is dark.
- The layer is taken away while the screen is off or the screen saver is up (a painted window keeps
  the backlight on).
- Eight languages (en ru de es fr pl sr uk), the TV's by default.
- `tools/sdl-webos-shades.patch`: SDL-webOS hints for the shell surface's properties
  (`SDL_WEBOS_SURFACE_PROPS`) and its input region (`SDL_WEBOS_INPUT_REGION`), `keep` for the
  remote's pointer sleep time, and an event for the TV's power state.
- `make tv-add TV=<address>` binds the TV once: its address and root's password are kept in an
  ares-setup-device profile, in the project's own Docker volume. The `tv-*` targets need no `TV=`
  after that. `make tv-list` and `make tv-remove` show and forget bound TVs.

[Unreleased]: https://github.com/webocu/webocu-shades/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/webocu/webocu-shades/releases/tag/v0.1.0
