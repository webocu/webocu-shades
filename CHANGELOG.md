# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.2.3] - 2026-12-20

### Changed

- Start with TV is now Autostart, and its toast no longer speaks of the TV's start.
- Settings → Tweaks → Restart check is now Shades check interval: 0.1, 0.2, 0.5, 1, 2 or 3 s, 1 s by
  default (Off, 5 and 10 s are gone; a saved one becomes 1 s).
- After a launch, and while there is nothing to launch (✕, a dark screen), the next check waits 3 s.
  While the app runs, a check only reads its process's name.

### Fixed

- When Autostart brings Shades back, the layer stays as it was set by hand; the schedule changes it
  only at its next Start or End.

## [0.2.2] - 2026-12-13

### Added

- Settings → General → App mode: Blacklist (the default) or Whitelist, and General → Applications:
  Read the list again, Live TV, the TV's inputs and the user apps with a switch each (all off at
  first). In a blacklist the layer goes away over the apps switched on; in a whitelist it shows only
  over them. The foreground app is asked for every 2 s while the mode can matter.
- Settings → General → Reset app settings, with a confirmation, as in WebOCU Dock. Everything goes
  back to the defaults, the app switches too; Start with TV and the TV's own settings stay.
- Settings → Appearance → Entrance effect, as in WebOCU Dock: slide from the left (the default), the
  right, the top or the bottom, fade, pop, none.
- Settings → Appearance → Hide the panel after: 3, 5, 10, 20, 30 or 60 s without a key (20 by
  default; was a fixed 15 s).
- Settings → Tweaks → Window type (root): writes `defaultWindowType` into the installed
  `appinfo.json` (`pkg/scripts/window-type.sh`): Popup, Overlay, Card, Minimal, Home, System UI.
  The app reads it at start; the `windowType` launch param still wins.
- Settings → Tweaks → Corner delay: 0, 0.3, 0.5, 0.7, 1, 2 or 3 s.
- Settings → Tweaks → Restart check: how often Start with TV looks for the app, Off, 1, 2, 3, 5 or
  10 s.

### Changed

- The window is an overlay (`"defaultWindowType": "overlay"`; was floating).
- The panel opens with the focus on ⏻ (was the preset); back from Settings it stays on ⚙.
- The corner opens the panel after 0.5 s by default (was 2 s); the panel's hint shows the delay set.
- The Settings window no longer closes by itself after 15 s.
- The schedule turns the layer back on at Start only if it turned it off itself. When the layer was
  switched off with ⏻, Start shows a toast and leaves it off, and the first check after the app starts
  never turns it on. So with Start with TV the app can run with the layer off, just for the corner.
- Start with TV looks every 3 s (was 30 s): the TV closes background apps when a full-screen app
  starts, and the app is back within seconds. `status` puts a newer daemon script in place of an older
  copy.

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

[Unreleased]: https://github.com/webocu/webocu-shades/compare/v0.2.3...HEAD
[0.2.3]: https://github.com/webocu/webocu-shades/compare/v0.2.2...v0.2.3
[0.2.2]: https://github.com/webocu/webocu-shades/compare/v0.1.0...v0.2.2
[0.1.0]: https://github.com/webocu/webocu-shades/releases/tag/v0.1.0
