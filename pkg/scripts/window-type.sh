#!/bin/sh
# WebOCU Shades: sets defaultWindowType in the app's appinfo.json (Settings -> Tweaks -> Window type).
# Run as root: the app calls it through the Homebrew Channel. The app reads the type at start, so it
# takes effect when the app starts again; reinstalling the ipk puts back the packaged one (overlay).
#
#   sh window-type.sh <popup|overlay|card|minimal|home|system_ui>
#
# The last line is the answer: "ok <type>" or "error <why>". It always exits 0, so that the Homebrew
# Channel hands back what it printed. APP_DIR can be set from the environment (tools/test-window-type.sh).

APP_DIR=${APP_DIR:-$(cd "$(dirname "$0")/.." && pwd)}
APPINFO=$APP_DIR/appinfo.json
TYPE=${1:-}

answer() {
    echo "$*"
    exit 0
}

case $TYPE in
popup | overlay | card | minimal | home | system_ui) ;;
*) answer "error bad type '$TYPE'" ;;
esac
[ -f "$APPINFO" ] || answer "error no $APPINFO"
grep -q '"defaultWindowType"' "$APPINFO" || answer "error no defaultWindowType in $APPINFO"

OLD=$(sed -n 's/.*"defaultWindowType"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$APPINFO" | head -n 1)
if [ "$OLD" = "$TYPE" ]; then
    answer "ok $TYPE"
fi

# Through a temporary file, then written over the original: its owner and mode stay.
TMP=$APPINFO.new.$$
sed 's/\("defaultWindowType"[[:space:]]*:[[:space:]]*"\)[^"]*"/\1'"$TYPE"'"/' "$APPINFO" >"$TMP" ||
    { rm -f "$TMP"; answer "error sed"; }
grep -q "\"defaultWindowType\"[[:space:]]*:[[:space:]]*\"$TYPE\"" "$TMP" || { rm -f "$TMP"; answer "error not changed"; }
cat "$TMP" >"$APPINFO" || { rm -f "$TMP"; answer "error write $APPINFO"; }
rm -f "$TMP"
echo "defaultWindowType: $OLD -> $TYPE"
answer "ok $TYPE"
