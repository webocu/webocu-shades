# Build (docker and make only)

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
