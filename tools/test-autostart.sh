#!/bin/sh
# Tests pkg/scripts/autostart.sh without a TV, under the shell given as $1 (busybox sh, as on the TV,
# and dash; make test runs both). A made-up tree stands in for the app's folder, its data folder,
# init.d and /proc, and a luna-send stand-in answers the app manager and the power state and writes
# down every call. The daemon runs one round at a time (ROUNDS=1) unless a test says otherwise. Runs
# in the build container.
#
#   sh tools/test-autostart.sh "busybox sh"
set -eu
SHELL_UNDER_TEST=${1:-sh}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
ID=webocu.shades
APPS=$T/apps
APP=$APPS/$ID
DATA=$T/data/$ID
mkdir -p "$APP/scripts" "$T/data" "$T/initd" "$T/proc/1" "$T/bin"
cp "$ROOT/pkg/scripts/autostart.sh" "$APP/scripts/"
printf '{\n  "id": "%s",\n  "type": "native",\n  "main": "webocu-shades"\n}\n' "$ID" >"$APP/appinfo.json"
printf 'init\n' >"$T/proc/1/comm"
printf 'Active' >"$T/power"

# luna-send: the call into calls.log; the power state from $T/power.
cat >"$T/bin/luna-send" <<EOF
#!/bin/sh
while [ \$# -gt 2 ]; do shift; done
echo "\$1 \$2" >>"$T/calls.log"
case "\$1" in
*applicationmanager/running) echo '{"returnValue":true,"running":[]}' ;;
*applicationmanager/launch) echo '{"returnValue":true,"processId":"1000"}' ;;
*/getPowerState) echo "{\"returnValue\":true,\"state\":\"\$(cat "$T/power")\"}" ;;
*) echo '{"returnValue":false,"errorText":"unknown"}' ;;
esac
EOF
chmod 755 "$T/bin/luna-send"

# Under busybox, the tools the script calls are busybox's applets too, as on the TV.
TOOLS_PATH=$PATH
case $SHELL_UNDER_TEST in
busybox*)
    mkdir -p "$T/applets"
    for a in basename cat cp cut date dirname grep head ln mkdir mv readlink rm sed sleep tail tr wc; do
        ln -s "$(command -v busybox)" "$T/applets/$a"
    done
    TOOLS_PATH=$T/applets:$PATH
    ;;
esac

# grep writes down each look through /proc (grep -l) into grep.log.
mkdir -p "$T/wrap"
cat >"$T/wrap/grep" <<EOF
#!/bin/sh
[ "\$1" = -lsx ] && echo "\$*" >>"$T/grep.log"
exec "$(PATH=$TOOLS_PATH command -v grep)" "\$@"
EOF
chmod 755 "$T/wrap/grep"
TOOLS_PATH=$T/wrap:$TOOLS_PATH

run() { # script, args...
    s=$1
    shift
    env PATH="$TOOLS_PATH" APP_ID= APPS="$APPS" DATA_ROOT="$T/data" INITD="$T/initd" PROC="$T/proc" \
        PIDF="$T/daemon.pid" LUNA_SEND="$T/bin/luna-send" GONE_WAIT=0 BOOT_STEP=0 AUTOSTART_START=0 \
        ROUNDS="${ROUNDS:-1}" $SHELL_UNDER_TEST "$s" "$@" | tail -n 1
}
looks() {
    cat "$T/grep.log" 2>/dev/null | wc -l | tr -d ' '
}
launches() {
    grep -c '/launch' "$T/calls.log" 2>/dev/null || true
}
fails=0
check() { # what, got, want
    if [ "$2" = "$3" ]; then
        echo "ok    $1"
    else
        echo "FAIL  $1: got '$2', want '$3'"
        fails=$((fails + 1))
    fi
}

LINK=$T/initd/00_webocu_shades_autostart
check "status before" "$(run "$APP/scripts/autostart.sh" status)" "ok off"
check "on" "$(run "$APP/scripts/autostart.sh" on)" "ok on"
check "the link's name has no dot" "$(ls "$T/initd")" "00_webocu_shades_autostart"
check "the link points at the copy" "$(readlink "$LINK")" "$DATA/autostart.sh"
check "the copy is executable" "$([ -x "$DATA/autostart.sh" ] && echo yes)" "yes"
check "status" "$(run "$APP/scripts/autostart.sh" status)" "ok on"
check "status through the link" "$(run "$LINK" status)" "ok on"
check "on again" "$(run "$APP/scripts/autostart.sh" on)" "ok on"

# The watchdog, one round each.
run "$LINK" daemon >/dev/null
check "the app is not running: launched" "$(launches)" "1"
check "with boot params" "$(grep '/launch' "$T/calls.log" | sed 's/.* //')" '{"id":"webocu.shades","params":{"boot":true}}'
printf 'webocu-shades\n' >"$T/proc/1/comm"
run "$LINK" daemon >/dev/null
check "the app runs: nothing" "$(launches)" "1"
printf 'init\n' >"$T/proc/1/comm"
printf '{"on":true,"running":false}' >"$DATA/settings.json"
run "$LINK" daemon >/dev/null
check "closed with the cross: nothing" "$(launches)" "1"
run "$LINK" daemon boot >/dev/null
check "at boot the cross does not count" "$(launches)" "2"
check "at boot it waits for the app manager" "$(grep -c '/running' "$T/calls.log")" "1"
printf '{"on":true,"running":true}' >"$DATA/settings.json"
printf 'Screen Off' >"$T/power"
run "$LINK" daemon >/dev/null
check "the screen is off: nothing" "$(launches)" "2"
printf 'Active Standby' >"$T/power"
run "$LINK" daemon >/dev/null
check "active standby is no screen on" "$(launches)" "2"
printf 'Active' >"$T/power"

# Tweaks -> Shades check interval: the step comes from the settings; a value not in the list (off, 5
# and 10 of 0.2.2 among them) is the default, 1 s.
check "the default step" "$(grep -c 'watchdog every 1s' "$DATA/autostart.log")" "$(grep -c 'daemon ' "$DATA/autostart.log")"
printf '{"running":true,"appWatchStep":"0.2"}' >"$DATA/settings.json"
run "$LINK" daemon >/dev/null
check "the step from the settings" "$(tail -n 2 "$DATA/autostart.log" | grep -c 'watchdog every 0.2s')" "1"
check "launched with a step of 0.2" "$(launches)" "3"
for old in off 5 7; do
    printf '{"running":true,"appWatchStep":"%s"}' "$old" >"$DATA/settings.json"
    run "$LINK" daemon >/dev/null
    check "$old is not in the list: the default" "$(tail -n 2 "$DATA/autostart.log" | grep -c 'watchdog every 1s')" "1"
done
check "launched with the default" "$(launches)" "6"

# A short step: while the app runs, a look reads its pid's comm, not all of /proc.
printf '{"running":true,"appWatchStep":"0.1"}' >"$DATA/settings.json"
printf 'webocu-shades\n' >"$T/proc/1/comm"
before=$(looks)
ROUNDS=4
run "$LINK" daemon >/dev/null
ROUNDS=
check "four rounds, the app runs: one look through /proc" "$(($(looks) - before))" "1"
check "four rounds, the app runs: no launch" "$(launches)" "6"
printf 'init\n' >"$T/proc/1/comm"
printf '{"on":true,"running":true}' >"$DATA/settings.json"

# status puts the newer script in place of an older copy.
echo "# an older copy" >>"$DATA/autostart.sh"
check "status with an older copy" "$(run "$APP/scripts/autostart.sh" status)" "ok on"
check "the copy is the package's again" "$(cmp "$DATA/autostart.sh" "$APP/scripts/autostart.sh" && echo same)" "same"
check "the copy is still executable" "$([ -x "$DATA/autostart.sh" ] && echo yes)" "yes"
check "logged" "$(grep -c 'the copy updated' "$DATA/autostart.log")" "1"
run "$APP/scripts/autostart.sh" status >/dev/null
check "the same copy: left alone" "$(grep -c 'the copy updated' "$DATA/autostart.log")" "1"
check "the boot link returns at once" "$(PIDF=x run "$LINK")" ""
check "a log" "$(grep -c 'launch (' "$DATA/autostart.log")" "6"

# Off, and the app gone.
check "off" "$(run "$APP/scripts/autostart.sh" off)" "ok off"
check "no link" "$(ls "$T/initd" | wc -l | tr -d ' ')" "0"
check "no copy" "$([ -f "$DATA/autostart.sh" ] && echo there || echo gone)" "gone"
check "the settings stay" "$(cat "$DATA/settings.json")" '{"on":true,"running":true}'
check "status after" "$(run "$APP/scripts/autostart.sh" status)" "ok off"
run "$APP/scripts/autostart.sh" on >/dev/null
rm "$APP/appinfo.json"
run "$LINK" daemon >/dev/null
check "uninstalled: the link removed" "$(ls "$T/initd" | wc -l | tr -d ' ')" "0"
check "uninstalled: the copy removed" "$([ -f "$DATA/autostart.sh" ] && echo there || echo gone)" "gone"
check "uninstalled: no launch" "$(launches)" "6"
check "not installed: no on" "$(run "$APP/scripts/autostart.sh" on)" "error webocu.shades is not installed"
for bad in 'a;b' '.x' '-x' 'a b' "\$(id)"; do
    check "refuses '$bad'" "$(env APP_ID="$bad" $SHELL_UNDER_TEST "$APP/scripts/autostart.sh" status)" "error bad id"
done

[ "$fails" -eq 0 ] || {
    echo "$fails failed ($SHELL_UNDER_TEST)"
    exit 1
}
echo "autostart.sh: all passed ($SHELL_UNDER_TEST)"
