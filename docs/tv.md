# On the TV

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
