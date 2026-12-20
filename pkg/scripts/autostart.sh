#!/bin/sh
# WebOCU Shades autostart: opens the app when the TV starts, and again when it has ended while the user
# had not closed it (the panel's ✕ writes "running":false into the settings). Run as root: the app's
# "Autostart" tile calls it through the Homebrew Channel, and the Homebrew Channel runs its link at
# boot.
#
#   sh autostart.sh on | off | status    for the app; the last line says "ok on", "ok off" or "error <why>"
#   <link> (no argument)                 at boot (run-parts): starts the daemon in the background, returns
#   sh autostart.sh daemon [boot]        the daemon itself
#
# Lessons of the other webocu apps (webocu-dock DEBUG.md §6):
#   - the Homebrew Channel runs `run-parts /var/lib/webosbrew/init.d` at boot. BusyBox run-parts before
#     1.34 skips names with characters outside [A-Za-z0-9_-] (a dot too) and files without the x bit:
#     the link is 00_<id with every other character as _>_autostart, named as the other webocu apps
#     name theirs (00_webocu_dock_keepalive), and the copy it points at is 755;
#   - run-parts waits for each script: the daemon goes to the background and the link returns at once;
#   - the link must not point into the app's folder (it would hang there after an uninstall): `on`
#     copies this script into the app's data folder, /media/developer/apps/var/lib/webocu/<id>/, and
#     links that copy;
#   - an app being updated vanishes for a moment: it is gone only when appinfo.json is missing twice,
#     GONE_WAIT seconds apart. Then the daemon removes its link and its own copy (the settings stay).
#
# The daemon looks every 0.1 to 3 s, 1 by default (Settings -> Tweaks -> Shades check interval, saved
# as "appWatchStep"). If the app's process is gone, the user did not close it and the screen is on
# (an app started under a dark screen would light it), it launches the app with {"boot":true} (no
# panel). This matters because the TV closes background apps whenever a full-screen app starts.
# FAILS launches in a row that do not stay up slow it down to one try in ten minutes. At boot the
# user's ✕ does not count: Autostart opens it.
#
# A short step stays cheap: a look while the app runs reads only its /proc/<pid>/comm; the link, the
# install and the step are looked at about every 3 s; after a launch the next look waits LAUNCH_WAIT,
# and while there is nothing to launch (✕, a dark screen) IDLE_WAIT.
#
# `status` also puts a newer script in place of an older copy (after an update of the app) and starts
# the daemon again from it.
#
# Everything outside the TV's own paths can be set from the environment (tools/test-autostart.sh):
# APP_ID APPS DATA_ROOT INITD PROC PIDF LUNA_SEND STEP FAILS GONE_WAIT BOOT_TRIES BOOT_STEP LAUNCH_WAIT
# IDLE_WAIT ROUNDS (stop after so many rounds) AUTOSTART_START

SELF=$(readlink -f "$0" 2>/dev/null || echo "$0")
HERE=$(cd "$(dirname "$SELF")" && pwd)
# The app: the folder above scripts/ in the package, or the data folder the copy lives in.
if [ -z "${APP_ID:-}" ]; then
    case $(basename "$HERE") in
    scripts) APP_ID=$(basename "$(dirname "$HERE")") ;;
    *) APP_ID=$(basename "$HERE") ;;
    esac
fi
case $APP_ID in
"" | .* | -* | *[!A-Za-z0-9._-]*)
    echo "error bad id"
    exit 2
    ;;
esac
SAFE=$(printf '%s' "$APP_ID" | tr -c 'A-Za-z0-9_' '_')
APPS=${APPS:-/media/developer/apps/usr/palm/applications}
DATA=${DATA_ROOT:-/media/developer/apps/var/lib/webocu}/$APP_ID
INITD=${INITD:-/var/lib/webosbrew/init.d}
LINK=$INITD/00_${SAFE}_autostart
COPY=$DATA/autostart.sh
SETTINGS=$DATA/settings.json
LOGF=$DATA/autostart.log
PROC=${PROC:-/proc}
PIDF=${PIDF:-/tmp/${SAFE}_autostart.pid}
LUNA_SEND=${LUNA_SEND:-luna-send}
STEP=${STEP:-1}
FAILS=${FAILS:-10}
GONE_WAIT=${GONE_WAIT:-15}
BOOT_TRIES=${BOOT_TRIES:-60}
BOOT_STEP=${BOOT_STEP:-5}
LAUNCH_WAIT=${LAUNCH_WAIT:-3}
IDLE_WAIT=${IDLE_WAIT:-3}
SAM=luna://com.webos.service.applicationmanager

# The binary's name as /proc/<pid>/comm shows it (15 characters at most).
BIN=$(sed -n 's/.*"main" *: *"\([^"]*\)".*/\1/p' "$APPS/$APP_ID/appinfo.json" 2>/dev/null | head -n 1)
BIN=$(printf '%s' "${BIN:-webocu-shades}" | cut -c1-15)

log() {
    [ -d "$DATA" ] || return 0
    echo "$(date '+%Y-%m-%d %H:%M:%S') up=$(cut -d. -f1 /proc/uptime 2>/dev/null)s $*" >>"$LOGF" 2>/dev/null
    if [ "$(wc -c <"$LOGF" 2>/dev/null || echo 0)" -gt 65536 ]; then
        tail -n 300 "$LOGF" >"$LOGF.new" 2>/dev/null && mv -f "$LOGF.new" "$LOGF"
    fi
}

# A luna call as root; its reply on one line (luna-send writes nothing into a pipe on some firmwares:
# a variable takes it).
luna() {
    r=$($LUNA_SEND -n 1 "$1" "$2" </dev/null 2>&1)
    printf '%s' "$r" | tr -d '\n'
}

ok_reply() {
    case $1 in *'"returnValue":true'* | *'"returnValue": true'*) return 0 ;; esac
    return 1
}

link_ours() {
    [ -L "$LINK" ] && [ "$(readlink -f "$LINK" 2>/dev/null)" = "$(readlink -f "$COPY" 2>/dev/null)" ]
}

gone() {
    [ -d "$APPS" ] || return 1
    [ -f "$APPS/$APP_ID/appinfo.json" ] && return 1
    sleep "$GONE_WAIT"
    [ -d "$APPS" ] && [ ! -f "$APPS/$APP_ID/appinfo.json" ]
}

cleanup() {
    log "the app is not installed: removing the link and this script"
    link_ours && rm -f "$LINK"
    rm -f "$COPY" "$COPY.new"
}

# The app runs: the pid found last still is it (a shell builtin, no process), else a look through
# /proc.
PID=
app_up() {
    if [ -n "$PID" ] && read -r c 2>/dev/null <"$PROC/$PID/comm" && [ "$c" = "$BIN" ]; then
        return 0
    fi
    f=$(grep -lsx "$BIN" "$PROC"/[0-9]*/comm | head -n 1)
    PID=${f%/comm}
    PID=${PID##*/}
    [ -n "$f" ]
}

# The user has not closed the app with ✕.
wanted() {
    ! grep -qs '"running":false' "$SETTINGS"
}

# Seconds between two looks: the settings' appWatchStep, else STEP.
watch_step() {
    v=$(sed -n 's/.*"appWatchStep" *: *"\([^"]*\)".*/\1/p' "$SETTINGS" 2>/dev/null | head -n 1)
    case $v in
    0.1 | 0.2 | 0.5 | 1 | 2 | 3) echo "$v" ;;
    *) echo "$STEP" ;;
    esac
}

# sleep, and a whole second where this sleep takes no fractions (no loop without a pause).
nap() {
    sleep "$1" 2>/dev/null || sleep 1
}

# The screen is on: a launch under a dark screen would paint the layer and light it. When the TV does
# not say, it is taken as on.
screen_on() {
    r=$(luna luna://com.webos.service.tvpower/power/getPowerState '{}')
    case $r in
    *'"state":"Active"'* | *'"state": "Active"'*) return 0 ;;
    *'"state"'*) return 1 ;;
    esac
    return 0
}

launch() {
    r=$(luna "$SAM/launch" "{\"id\":\"$APP_ID\",\"params\":{\"boot\":true}}")
    log "launch ($1): $(printf '%s' "$r" | cut -c1-200)"
}

# The pid of a daemon that runs now (its pid file, and that pid is still an autostart script).
other_daemon() {
    p=$(cat "$PIDF" 2>/dev/null)
    [ -n "$p" ] && [ "$p" != "$$" ] && kill -0 "$p" 2>/dev/null && grep -qs autostart "/proc/$p/cmdline" && echo "$p"
}

daemon() {
    other=$(other_daemon)
    if [ -n "$other" ]; then
        log "a daemon runs already ($other)"
        return 0
    fi
    echo $$ >"$PIDF"
    log "daemon $$ for $APP_ID ($BIN)${1:+, $1}"
    if gone; then
        cleanup
        return 0
    fi
    # At boot: until the app manager answers.
    if [ "$1" = boot ]; then
        n=0
        until ok_reply "$(luna "$SAM/running" '{}')"; do
            n=$((n + 1))
            [ "$n" -ge "$BOOT_TRIES" ] && break
            sleep "$BOOT_STEP"
        done
        log "the app manager answers (after $n tries)"
    fi
    boot=$1
    slow=0
    fails=0
    launched=0
    said=
    till_check=0
    round=0
    while :; do
        # The link, the install and the step: about every 3 s.
        if [ "$till_check" -le 0 ]; then
            if ! link_ours; then
                log "the link is gone: stopping"
                break
            fi
            if gone; then
                cleanup
                break
            fi
            every=$(watch_step)
            if [ "$every" != "$said" ]; then
                log "watchdog every ${every}s"
                said=$every
            fi
            case $every in
            0.1) till_check=30 ;;
            0.2) till_check=15 ;;
            0.5) till_check=6 ;;
            1) till_check=3 ;;
            *) till_check=1 ;;
            esac
        fi
        till_check=$((till_check - 1))
        pause=$every
        if app_up; then
            [ "$launched" = 1 ] && log "the app is up"
            launched=0
            fails=0
            slow=0
        elif { [ "$boot" = boot ] || wanted; } && screen_on; then
            if [ "$launched" = 1 ]; then
                fails=$((fails + 1))
                if [ "$fails" -ge "$FAILS" ] && [ "$slow" = 0 ]; then
                    slow=1
                    log "the app does not stay up: one try in ten minutes"
                fi
            fi
            launch "${boot:-watchdog}"
            launched=1
            boot=
            pause=$LAUNCH_WAIT
        else
            pause=$IDLE_WAIT
        fi
        round=$((round + 1))
        [ "$round" = "${ROUNDS:-0}" ] && break
        # A longer pause than the step: the next round looks at the link and the step again.
        [ "$pause" = "$every" ] && [ "$slow" = 0 ] || till_check=0
        if [ "$slow" = 1 ]; then
            sleep 600
        else
            nap "$pause"
        fi
    done
    [ "$(cat "$PIDF" 2>/dev/null)" = "$$" ] && rm -f "$PIDF"
    return 0
}

start_daemon() { # [boot]
    (nohup sh "$COPY" daemon "$@" >/dev/null 2>&1 </dev/null &)
}

do_on() {
    if [ ! -f "$APPS/$APP_ID/appinfo.json" ]; then
        echo "error $APP_ID is not installed"
        return 1
    fi
    if ! mkdir -p "$DATA" "$INITD"; then
        echo "error no $INITD"
        return 1
    fi
    if ! { cp "$SELF" "$COPY.new" && chmod 755 "$COPY.new" && mv -f "$COPY.new" "$COPY"; }; then
        echo "error no copy in $DATA"
        return 1
    fi
    if ! ln -sf "$COPY" "$LINK"; then
        echo "error no link in $INITD"
        return 1
    fi
    log "on: $LINK -> $COPY"
    # The watchdog from now on, not only from the next boot (the app runs: nothing to launch).
    [ "${AUTOSTART_START:-1}" = 1 ] && start_daemon
    echo "ok on"
}

do_off() {
    if [ -L "$LINK" ] && ! link_ours; then
        log "off: $LINK points elsewhere, left alone"
    else
        rm -f "$LINK"
    fi
    p=$(other_daemon)
    [ -n "$p" ] && kill "$p" 2>/dev/null
    rm -f "$PIDF" "$COPY" "$COPY.new"
    log "off"
    if link_ours; then
        echo "error the link stays"
        return 1
    fi
    echo "ok off"
}

# status: an older copy (the app was updated) is replaced by this script, and its daemon by a new one.
do_status() {
    if ! link_ours; then
        echo "ok off"
        return 0
    fi
    if [ "$(readlink -f "$SELF")" != "$(readlink -f "$COPY")" ] && [ "$(cat "$SELF")" != "$(cat "$COPY" 2>/dev/null)" ]; then
        if cp "$SELF" "$COPY.new" && chmod 755 "$COPY.new" && mv -f "$COPY.new" "$COPY"; then
            p=$(other_daemon)
            [ -n "$p" ] && kill "$p" 2>/dev/null
            rm -f "$PIDF"
            log "status: the copy updated"
            [ "${AUTOSTART_START:-1}" = 1 ] && start_daemon
        else
            log "status: the copy could not be updated"
        fi
    fi
    echo "ok on"
}

case ${1:-boot} in
on) do_on ;;
off) do_off ;;
status) do_status ;;
boot | start)
    start_daemon boot
    exit 0
    ;;
daemon) daemon "$2" ;;
*)
    echo "error usage: autostart.sh on|off|status"
    exit 2
    ;;
esac
