# WebOCU Shades

A dimming and tint layer over whatever a webOS TV shows, any app, video included, with a small panel
in the top-left corner after LG's Quick Settings to set it. The panel hides; the layer stays, and the
remote and the pointer keep working in the app below. A native webOS app in Rust and SDL2, on the kit
of [WebOCU Dock](https://github.com/webocu/webocu-dock).

| | |
|---|---|
| App id | `webocu.shades` |
| Package | ipk, `type: native`; the app runs in the Developer Mode jail |
| Root | optional: the TV's energy saving where the TV refuses the app, and Start with TV, through the Homebrew Channel (`luna://org.webosbrew.hbchannel.service/exec`) |
| Licence | MIT; SDL-webOS (zlib) is bundled, see [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) |

## Install

### From the Homebrew Channel (rooted TV)

1. Open the Homebrew Channel, then **Settings → Add repository**.
2. Enter `https://webocu.github.io/`
3. Open **WebOCU Shades** in the list and press **Install**.

The repository is the catalog of the WebOCU apps
([webocu/webocu.github.io](https://github.com/webocu/webocu.github.io)); the package itself is the
`.ipk` of the release, and the TV checks its hash.

### With the webOS CLI (Developer Mode or root)

Download `webocu.shades_<version>_arm.ipk` from
[Releases](https://github.com/webocu/webocu-shades/releases), then:

```sh
ares-install --device tv webocu.shades_<version>_arm.ipk
ares-launch  --device tv webocu.shades
```

On a rooted TV `make tv-install` installs it over ssh, once `make tv-add TV=<ip>` has bound the TV
(see [On the TV](#on-the-tv)).

## The panel

Launching the app shows the layer and the panel. At every start (the autostart too) a ring shows in the
top-left corner at once and shrinks into it: that is where the panel lives. The panel hides after
Back, a click beside it, or 20 s without a key (Settings → Appearance → Hide the panel after); the layer stays. It comes back when:

- the pointer rests in the top-left corner of the screen for 0.5 s (Settings → Tweaks → Corner delay;
  a ring grows there while it waits), or clicks there;
- the app is launched again (from the launcher, or a key bound to it, as Input Hook can).

| Tile | What it does |
|---|---|
| ⚙ | the Settings window: the app's language, theme, transparency, the panel's entrance and the tweaks (see [Settings](#settings)) |
| ⏻ | the layer on or off |
| ✕ | closes the app: the layer goes, and Start with TV leaves it closed until the next boot |
| Mode | Night (40 %, amber 30 %), Cinema (25 %), Reading (15 %, warm 20 %), Red night (55 %, red 45 %), Evening (25 %, orange 30 %), Dark room (60 %), Soft (10 %), Vintage (20 %, sepia 40 %), Cool (15 %, blue 15 %), Custom |
| Dimming | 0–90 %. A hand on it, Tint or Strength makes the mode Custom, starting from what is on the screen |
| Tint | None, Warm, Amber, Orange, Red, Crimson, Rose, Magenta, Purple, Blue, Cyan, Teal, Green, Lime, Yellow, Sepia |
| Tint strength | 0–80 % |
| Eco mode | the TV's own energy saving: Off, Minimum, Medium, Maximum. The tile shows what the TV says (read when the panel opens, faint until it answers; Auto on firmwares that have it) and ◀ ▶ set it on the TV at once, whether the layer is on or not; nothing is put back |
| Schedule | the layer off at End and back on at Start, every day (21:00–07:00 by default). A hand on ⏻ wins until the next boundary. If the layer was switched off with ⏻, Start only shows a toast and leaves it off, and the app's start never turns it on: the app can run just for the corner |
| Start with TV | root: the app opens at boot (without the panel), and again if it ends while the user had not closed it |
| Start, End | the schedule's times, 15-minute steps |

Remote: arrows move, OK presses a button or switches a toggle. OK on Mode, Tint, Eco or a level holds
the tile (an accent ring): ◀ ▶ change it, OK or Back let go, ▲ ▼ let go and move. Back closes the panel.
Pointer: hover moves the focus, a click is OK (on a bar it sets the level there), the wheel changes
what is under it.

## Settings

⚙ opens the Settings window over the layer, built as WebOCU Dock's: a rail of sections and the rows
of the open one.

| Section | Rows |
|---|---|
| General | Language: the TV's (the default) or English, Русский, Deutsch, Español, Français, Polski, Српски, Українська. App mode: Blacklist (the default: no layer while an app switched on in Applications is in the foreground) or Whitelist (the layer only while one is). Applications: Read the list again, then Live TV, the TV's inputs and the user apps, each with a switch, all off at first (a new app too). Reset app settings: back to the defaults after a confirmation; Start with TV and the TV's own settings stay |
| Appearance | Dark mode, Contrast theme (plain black or white, the focus in the accent), Accent colour (WebOCU Dock's 28; Amber by default), Transparency (0–70 %, as in WebOCU Settings: how much of the picture shows through the panel, the Settings window and the toast; the layer itself takes none), Entrance effect (as in WebOCU Dock: slide from the left (the default), the right, the top or the bottom, fade, pop, none), Hide the panel after (3, 5, 10, 20 (the default), 30 or 60 s without a key; the Settings window stays open until it is closed) |
| Tweaks | Window type (root): `defaultWindowType` in the installed `appinfo.json`: Popup, Overlay (the packaged one), Card, and Minimal, Home, System UI marked "danger!"; it applies when the app starts again, and reinstalling the ipk puts Overlay back. Corner delay: 0, 0.3, 0.5 (the default), 0.7, 1, 2 or 3 s. Restart check: how often Start with TV looks, Off, 1, 2, 3 (the default), 5 or 10 s |
| About | the version, the author, the licence, what the app uses |

The theme colours the panel, the toast, the corner's ring and the Settings window. Remote: on the
rail ▲ ▼ pick a section, ▶ or OK go into it; in a section ▲ ▼ move, OK switches a toggle, opens a
list (OK on a value picks it) or takes a slider (◀ ▶ move it, OK or Back let go), ◀ or Back go back
to the rail, and Back on the rail returns to the
panel. Pointer: hover, click, the wheel scrolls; a click beside the window closes it and the panel.
The Settings window does not close by itself; Back or a click beside it does.

## How it works

- **One window over everything.** A full-screen `_WEBOS_WINDOW_TYPE_OVERLAY` window with an alpha
  channel (`"transparent": true`, `"defaultWindowType": "overlay"`). The layer is the window's clear
  colour, premultiplied as the compositor blends it: dimming `d` and a tint `c` at strength `s` give
  alpha `1 − (1 − d)(1 − s)` and colour `c·s`, so the picture under it becomes
  `picture·(1 − d)(1 − s) + c·s`. Frames are drawn only when something changes.
- **The app mode.** While it can matter (Whitelist, or an app switched on) the app asks the app
  manager for the foreground app every 2 s (`getForegroundAppInfo`, as the app, else as root through
  the Homebrew Channel) and takes the layer away or brings it back. The panel and the corner work
  over every app. The list is the launch points and the TV's inputs (`eim/getAllInputStatus`), kept
  in the app's data folder (`apps.json`) between starts.
- **Input through the layer.** While the panel is hidden the window asks for no focus
  (`needFocus=false`) and takes input only in a 32 px corner (its input region): keys and clicks go to
  the app below. When the panel opens, the whole window takes input and the focus; when it closes,
  both go back. Some compositors give a new window the remote anyway; the app then sets `needFocus`
  again, which hands it back. Both are properties of the webOS shell surface that SDL did not expose:
  `tools/sdl-webos-shades.patch` adds the hints `SDL_WEBOS_SURFACE_PROPS` and
  `SDL_WEBOS_INPUT_REGION`, set before the window is mapped and changed while it is up.
- **An app that stays up.** The compositor's close shows the window again (once in 10 s; sooner, the
  app ends). SDL may let the TV's screen saver come (`SDL_VIDEO_ALLOW_SCREENSAVER`) and leaves the
  remote's pointer sleep time as the TV has it (`SDL_WEBOS_CURSOR_SLEEP_TIME=keep`, the patch). The
  patch also reports the TV's power state: while the screen is off or the screen saver is up nothing
  is painted, because a painted window keeps the backlight on.
- **Talking to the TV** (`src/tv.rs`): Eco is `picture` → `energySaving`, written with
  `energySavingModified: "true"` (what the TV's own picture menu reads), as WebOCU Settings writes it.
  Each request goes as the app first, then as root through the Homebrew Channel; without root a
  toast says "Root privileges required" and the tile goes back to what the TV keeps. The last value
  read is kept in the settings.
- **Start with TV** (`pkg/scripts/autostart.sh`, as root). `on` copies the script into the app's data
  folder and links it as `/var/lib/webosbrew/init.d/00_webocu_shades_autostart` (no dot: older BusyBox run-parts
  skip such names). At boot the link starts a daemon in the background and returns. The daemon waits
  for the app manager and launches the app with `{"boot":true}`, then launches it again if its process
  is gone, unless the user closed it with ✕ (`"running":false` in the settings) or the screen is dark.
  It looks every 3 s, or as Tweaks → Restart check says (`appWatchStep`, read from the settings on
  every round; Off leaves only the start at boot). The TV closes background apps when a full-screen
  app starts, and this brings the app back. When the app is uninstalled the daemon removes its link
  and its copy. After an update the app's `status` call puts the new script in place of the old copy.
- **Settings** are `/media/developer/apps/var/lib/webocu/webocu.shades/settings.json`; the log is
  `/tmp/webocu-shades.log` in the jail, the daemon's `autostart.log` next to the settings.
- **Strings** are `assets/strings.tsv` (en ru de es fr pl sr uk); the language is the one chosen in
  Settings, or the TV's, read once.

## Build (docker and make only)

```sh
make            # the targets
make build      # desktop binary + TV binary + ipk
make check      # lint (rustfmt, clippy for desktop and ARM, sh -n under sh and busybox) + tests + ARM build + ipk
make test       # unit tests and tools/test-autostart.sh under busybox sh and dash
make shot KEYS="D O"   # a simulator frame -> build/shot.png (PREFS=file.json, NOROOT=1)
make sim        # the app in a desktop window (WSLg/X11): arrows, Enter, Esc = Back, R = relaunch, P = screen off/on
make ipk        # -> dist/webocu.shades_<version>_arm.ipk
make glyphs     # assets/icon-*.png from assets/svg
make icons      # pkg/icon.png and pkg/largeIcon.png
make clean | distclean | purge
```

The simulator draws the layer over a made-up picture and plays a TV with root (`NOROOT=1`: without).
`make shot` opens the panel, then presses `KEYS`: `U D L R` arrows, `O` OK, `B` Back, `H` hide the
panel, `P` screen off/on, `W` wait for the TV's answers, `M<x>,<y>` the pointer, `C` a click, `T<ms>`
the capture time after the last key. `make tv-fixtures` pulls the TV's LG Smart UI fonts into
`fixtures/` (read only), so the simulator draws with them.

## On the TV

Bind the TV once; root's password is asked for and kept with it:

```sh
make tv-add TV=<ip>              # [TV_NAME=tv] [TV_USER=root] [TV_PORT=22]; it ends with a test login
make tv-info                     # every TV target uses the bound TV from now on
```

The binding is an ares-setup-device profile in this project's own Docker volume,
`webocu-shades-home`, which only the TV targets mount. `make tv-list` shows the bound TVs without
their passwords; `make tv-remove [TV_NAME=…]` forgets one, and `make purge` removes the volume.
`make tv-add` again replaces a binding; Ctrl-C at its question leaves the old one as it was. A
target whose login fails (the TV is off, the password is wrong) ends with an error. With several TVs bound, `TV_NAME=<name>` picks one, and the
last one added is used by default. `TV=<ip>` with `TV_PASS=…` still works without a binding; the
password goes to sshpass through the environment. With no password at all, the keys in `~/.ssh` are
used.

`tv-fixtures`, `tv-info`, `tv-log` and `tv-state` only read. The other targets change the TV.

| Target | What it does |
|---|---|
| `make tv-add TV=<ip>`, `make tv-list`, `make tv-remove` | the bound TV (see above) |
| `make tv-info` | read only: firmware, fonts, libraries, jail, window types and the compositor's properties, the app manager's config |
| `make tv-state` | read only: the foreground app, the power state, the app's memory |
| `make tv-log` | read only: the app's log and the autostart daemon's |
| `make deploy` | builds, installs and launches the ipk |
| `make tv-probe WT=overlay PROPS="needFocus=false" REGION=corner` | restarts the app with a red layer, a white corner and every SDL event in the log |
| `make tv-launch`, `make tv-close`, `make tv-install`, `make tv-uninstall` | the app on the TV |
| `make tv-shot`, `make tv-key K=DOWN` | a screenshot into `build/tv.jpg` (it writes a file in the TV's `/tmp`), or a remote key press |

Launch params (and environment variables, for a manual start):

| Param | Environment | Values |
|---|---|---|
| `boot` | | `true`: start without the panel (the autostart daemon) |
| `windowType` | `SHADES_WINDOW_TYPE` | `overlay`, `popup`, `card`, `floating` or a `_WEBOS_…` value; by default the installed `appinfo.json`'s `defaultWindowType` (Tweaks → Window type), else `overlay` |
| `props` | `SHADES_PROPS` | the shell surface's properties, `name=value;…`; `needFocus` is set to true while the panel is out (default `needFocus=false`) |
| `region` | `SHADES_REGION` | the input region while the panel is hidden: `corner` (the default), `none`, `full` |
| `focus` | `SHADES_FOCUS` | `toggle` (the default): set needFocus again when the hidden window gets the focus or a key; `none` |
| `reshow` | `SHADES_RESHOW` | when the compositor `close`s (the default) or `minimize`s the window, show it again; a list |
| `probe` | `SHADES_PROBE=1` | `true`: a red 30 % layer, a white corner, the renderer and every SDL event in the log |

## Verified

**In the desktop simulator** (`make shot`, unit tests): the panel and every tile, held levels, Mode
and Tint held, the layer in each preset over the made-up picture, the corner's wait, the panel
hidden; the Settings window (each section, the language and accent lists, Back to the panel) in the
dark, light and contrast themes and in Russian;
`autostart.sh` and `window-type.sh` against a made-up tree under busybox sh and dash.

**On the TV:** checked by hand before 0.1.0, and the 0.2 builds on a webOS Hub (webOS TV Lite 7.4).
