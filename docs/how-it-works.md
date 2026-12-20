# How it works

A dimming and tint layer over whatever a webOS TV shows, any app, video included, with a small panel
in the top-left corner after LG's Quick Settings to set it. The panel hides; the layer stays, and the
remote and the pointer keep working in the app below. A native webOS app in Rust and SDL2, on the kit
of [WebOCU Dock](https://github.com/webocu/webocu-dock).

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
- **Autostart** (`pkg/scripts/autostart.sh`, as root). `on` copies the script into the app's data
  folder and links it as `/var/lib/webosbrew/init.d/00_webocu_shades_autostart` (no dot: older BusyBox run-parts
  skip such names). At boot the link starts a daemon in the background and returns. The daemon waits
  for the app manager and launches the app with `{"boot":true}`, then launches it again if its process
  is gone, unless the user closed it with ✕ (`"running":false` in the settings) or the screen is dark.
  It looks every 1 s, or as Tweaks → Shades check interval says (`appWatchStep`: 0.1 to 3 s, read
  from the settings about every 3 s). While the app runs a look only reads its `/proc/<pid>/comm`;
  after a launch, and while there is nothing to launch, the next look comes after 3 s. The TV closes
  background apps when a full-screen app starts, and this brings the app back. When the app is uninstalled the daemon removes its link
  and its copy. After an update the app's `status` call puts the new script in place of the old copy.
- **Settings** are `/media/developer/apps/var/lib/webocu/webocu.shades/settings.json`; the log is
  `/tmp/webocu-shades.log` in the jail, the daemon's `autostart.log` next to the settings.
- **Strings** are `assets/strings.tsv` (en ru de es fr pl sr uk); the language is the one chosen in
  Settings, or the TV's, read once.
