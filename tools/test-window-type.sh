#!/bin/sh
# Tests pkg/scripts/window-type.sh without a TV, under the shell given as $1 (busybox sh, as on the
# TV, and dash; make test runs both): a made-up app folder with the packaged appinfo.json.
#
#   sh tools/test-window-type.sh "busybox sh"
set -eu
SHELL_UNDER_TEST=${1:-sh}
ROOT=$(cd "$(dirname "$0")/.." && pwd)
T=$(mktemp -d)
trap 'rm -rf "$T"' EXIT
APP=$T/app
mkdir -p "$APP/scripts"
cp "$ROOT/pkg/scripts/window-type.sh" "$APP/scripts/"
sed 's/@VERSION@/1.0.0/' "$ROOT/pkg/appinfo.json" >"$APP/appinfo.json"
chmod 640 "$APP/appinfo.json"

TOOLS_PATH=$PATH
case $SHELL_UNDER_TEST in
busybox*)
    mkdir -p "$T/applets"
    for a in cat dirname grep head rm sed; do
        ln -s "$(command -v busybox)" "$T/applets/$a"
    done
    TOOLS_PATH=$T/applets:$PATH
    ;;
esac

run() { # args...
    env PATH="$TOOLS_PATH" $SHELL_UNDER_TEST "$APP/scripts/window-type.sh" "$@" | tail -n 1
}
type_now() {
    sed -n 's/.*"defaultWindowType"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$APP/appinfo.json"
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

check "packaged" "$(type_now)" "overlay"
check "popup" "$(run popup)" "ok popup"
check "written" "$(type_now)" "popup"
check "the rest kept" "$(grep -c '"transparent": true' "$APP/appinfo.json")" "1"
check "the mode kept" "$(stat -c %a "$APP/appinfo.json")" "640"
check "no temporary file left" "$(ls "$APP")" "appinfo.json
scripts"
check "the same again" "$(run popup)" "ok popup"
check "system_ui" "$(run system_ui)" "ok system_ui"
check "back to overlay" "$(run overlay)" "ok overlay"
check "floating is gone" "$(run floating)" "error bad type 'floating'"
check "a bad type" "$(run "x\"; rm -rf /")" "error bad type 'x\"; rm -rf /'"
check "no type" "$(run)" "error bad type ''"
check "unchanged by them" "$(type_now)" "overlay"
rm "$APP/appinfo.json"
check "no appinfo.json" "$(run card)" "error no $APP/appinfo.json"

if [ "$fails" -ne 0 ]; then
    echo "$fails failed ($SHELL_UNDER_TEST)"
    exit 1
fi
echo "window-type.sh: all passed ($SHELL_UNDER_TEST)"
