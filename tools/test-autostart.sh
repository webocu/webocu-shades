#!/bin/sh
# Tests pkg/scripts/autostart.sh without a TV, under the shell given as $1 (busybox sh, as on the TV,
# and dash; make test runs both). A made-up tree stands in for the app's folder, its data folder,
# init.d and /proc, and a luna-send stand-in answers the app manager and the power state and writes
# down every call. The daemon runs one round at a time (ONCE=1). Runs in the build container.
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

run() { # script, args...
    s=$1
    shift
    env PATH="$TOOLS_PATH" APP_ID= APPS="$APPS" DATA_ROOT="$T/data" INITD="$T/initd" PROC="$T/proc" \
        PIDF="$T/daemon.pid" LUNA_SEND="$T/bin/luna-send" GONE_WAIT=0 BOOT_STEP=0 ONCE=1 AUTOSTART_START=0 \
        $SHELL_UNDER_TEST "$s" "$@" | tail -n 1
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

# Tweaks -> Restart check: the step comes from the settings; off keeps only the start at boot.
check "the default step" "$(grep -c 'watchdog every 3s' "$DATA/autostart.log")" "$(grep -c 'daemon ' "$DATA/autostart.log")"
printf '{"running":true,"appWatchStep":"10"}' >"$DATA/settings.json"
run "$LINK" daemon >/dev/null
check "the step from the settings" "$(tail -n 2 "$DATA/autostart.log" | grep -c 'watchdog every 10s')" "1"
check "launched with a step of 10" "$(launches)" "3"
printf '{"running":true,"appWatchStep":"off"}' >"$DATA/settings.json"
run "$LINK" daemon >/dev/null
check "off: no launch" "$(launches)" "3"
check "off: said so" "$(tail -n 1 "$DATA/autostart.log" | grep -c 'watchdog off')" "1"
run "$LINK" daemon boot >/dev/null
check "off: still the start at boot" "$(launches)" "4"
printf '{"running":true,"appWatchStep":"7"}' >"$DATA/settings.json"
run "$LINK" daemon >/dev/null
check "a step not in the list: the default" "$(tail -n 2 "$DATA/autostart.log" | grep -c 'watchdog every 3s')" "1"
check "launched with the default" "$(launches)" "5"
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
check "a log" "$(grep -c 'launch (' "$DATA/autostart.log")" "5"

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
check "uninstalled: no launch" "$(launches)" "5"
check "not installed: no on" "$(run "$APP/scripts/autostart.sh" on)" "error webocu.shades is not installed"
for bad in 'a;b' '.x' '-x' 'a b' "\$(id)"; do
    check "refuses '$bad'" "$(env APP_ID="$bad" $SHELL_UNDER_TEST "$APP/scripts/autostart.sh" status)" "error bad id"
done

[ "$fails" -eq 0 ] || {
    echo "$fails failed ($SHELL_UNDER_TEST)"
    exit 1
}
echo "autostart.sh: all passed ($SHELL_UNDER_TEST)"
