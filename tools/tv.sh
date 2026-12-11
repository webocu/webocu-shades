#!/bin/sh
# Everything this project does on the TV, over ssh as root. Runs in the build container (the
# Makefile's deploy and tv-* targets).
#
#   read only:        info | log <path> | fixtures (the fonts) | state (foreground app, our process, power) | check
#   changes the TV:   install <ipk> <binary> | launch <params-json> | close | shot <out> | key <KEY> | uninstall
#   the binding:      bind (make tv-add: TV, TV_USER, TV_PORT as given, as TV_NAME; asks for the password)
#
# The TV is the one bound with make tv-add: ares-setup-device's profile in $HOME, which the Makefile
# mounts from the project's volume. TV_NAME picks a bound TV by name; else TV picks one by address;
# else the last one added is used. It gives the address, user, port and password. TV, TV_USER, TV_PORT
# and SSHPASS (a password for sshpass) from the environment work without a binding, and SSHPASS
# wins over the stored password. Without any password the keys in ~/.ssh are used. APP_ID and BIN
# come from the environment.
#
# luna-send on this firmware writes nothing into a pipe over ssh, so
# a call whose reply we read goes through a terminal (-tt) and loses the carriage returns after.
# Every luna-send gets </dev/null as well (over ssh it waits on stdin otherwise).
set -eu

TV=${TV:-}
TV_USER=${TV_USER:-root}
TV_PORT=${TV_PORT:-22}
APP_ID=${APP_ID:-webocu.shades}
BIN=${BIN:-webocu-shades}
APP_DIR=/media/developer/apps/usr/palm/applications/$APP_ID
ROOT=$(cd "$(dirname "$0")/.." && pwd)
mkdir -p "$ROOT/build"
SSH_OPTS="-o StrictHostKeyChecking=accept-new -o UserKnownHostsFile=$ROOT/build/known_hosts -o LogLevel=ERROR -o ConnectTimeout=10"

cmd=${1:-}
[ $# -gt 0 ] && shift
PROFILE=${HOME:-/tmp}/.webos/ose/novacom-devices.json

if [ "$cmd" = bind ]; then
    # make tv-add. The password is asked for first, without an echo, so that Ctrl-C leaves the old
    # binding as it was. Then the device is added again (a second tv-add replaces it), and the
    # password goes into its entry of the profile through stdin, never on a command line. An empty
    # one stores none: the keys in ~/.ssh then.
    name=${TV_NAME:-tv}
    [ -n "$TV" ] || { echo "usage: make tv-add TV=<address> [TV_NAME=tv] [TV_USER=root] [TV_PORT=22]" >&2; exit 2; }
    printf 'password for %s@%s (empty: the keys in ~/.ssh): ' "$TV_USER" "$TV" >&2
    trap 'stty echo 2>/dev/null; echo >&2; exit 130' INT TERM
    stty -echo 2>/dev/null || true
    pw=
    IFS= read -r pw || true
    stty echo 2>/dev/null || true
    trap - INT TERM
    echo >&2
    ares-setup-device --remove "$name" >/dev/null 2>&1 || true
    ares-setup-device --add "$name" \
        -i "{\"host\":\"$TV\",\"port\":$TV_PORT,\"username\":\"$TV_USER\",\"default\":true}" >/dev/null
    if [ -z "$pw" ]; then
        echo "bound $name: $TV_USER@$TV:$TV_PORT, no password (the keys in ~/.ssh)"
        exit 0
    fi
    printf '%s' "$pw" | python3 -I -c '
import json, os, sys
path, name = sys.argv[1], sys.argv[2]
with open(path) as f:
    devices = json.load(f)
found = [d for d in devices if isinstance(d, dict) and d.get("name") == name]
if not found:
    sys.exit(f"{name} is not in {path}")
for d in found:
    d["password"] = sys.stdin.read()
new = path + ".new"
with os.fdopen(os.open(new, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600), "w") as f:
    json.dump(devices, f, indent=2)
os.replace(new, path)
' "$PROFILE" "$name"
    echo "bound $name: $TV_USER@$TV:$TV_PORT, with its password"
    exit 0
fi

# The bound TV, as shell assignments (quoted; nothing is shown). Prints nothing when none matches.
DEVICE=
bound() {
    python3 -I - "$PROFILE" <<'EOF'
import json, os, shlex, sys
try:
    with open(sys.argv[1]) as f:
        devices = [d for d in json.load(f) if isinstance(d, dict)]
except (OSError, ValueError, TypeError):
    sys.exit()
name, host = os.environ.get("TV_NAME", ""), os.environ.get("TV", "")
if name:
    found = [d for d in devices if d.get("name") == name]
    if not found:
        print(f"no TV named {name} is bound (make tv-list)", file=sys.stderr)
elif host:
    found = [d for d in devices if d.get("host") == host]
else:
    found = [d for d in devices if d.get("default")] or devices
if found:
    # ares-setup-device appends, and leaves the older ones marked default too: the last one wins.
    d = found[-1]
    out = {"DEVICE": d.get("name", ""), "TV": d.get("host", ""),
           "TV_USER": d.get("username") or "root", "TV_PORT": d.get("port") or 22}
    if not os.environ.get("SSHPASS") and d.get("password"):
        out["SSHPASS"] = d["password"]
    for k, v in out.items():
        print(f"{k}={shlex.quote(str(v))}")
EOF
}
if [ -f "$PROFILE" ]; then
    eval "$(bound)"
fi
if [ -z "$TV" ]; then
    echo "No TV: bind it once with make tv-add TV=<address> (or give TV=... TV_PASS=...)" >&2
    exit 1
fi
if [ -n "${SSHPASS:-}" ]; then
    export SSHPASS
elif [ -n "$DEVICE" ]; then
    echo "note: no password is stored for $DEVICE: ssh tries the keys in ~/.ssh, then asks (make tv-add TV=$TV stores one)" >&2
fi

tv() {   # a plain session: binary-safe stdin/stdout
    if [ -n "${SSHPASS:-}" ]; then
        # shellcheck disable=SC2086
        sshpass -e ssh $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@"
    else
        # shellcheck disable=SC2086
        ssh $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@"
    fi
}

tvtt() {
    if [ -n "${SSHPASS:-}" ]; then
        # shellcheck disable=SC2086
        sshpass -e ssh -tt $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@"
    else
        # shellcheck disable=SC2086
        ssh -tt $SSH_OPTS -p "$TV_PORT" "$TV_USER@$TV" "$@"
    fi
}

tvt() {  # with a terminal, for luna-send replies, without the carriage returns
    # A pipe returns tr's status, so ssh's comes back on fd 3. Only a failed login fails here (ssh's
    # 255, sshpass's 5 and 6): what the commands on the TV return was never looked at.
    { st=$( { { rc=0; tvtt "$@" || rc=$?; echo "$rc" >&3; } | tr -d '\r' >&4; } 3>&1 ); } 4>&1
    case $st in
    255) return 255 ;;
    5) [ -z "${SSHPASS:-}" ] || { echo "the TV refused the password: make tv-add TV=$TV again" >&2; return 5; } ;;
    6) [ -z "${SSHPASS:-}" ] || { echo "the TV's host key is unknown (build/known_hosts)" >&2; return 6; } ;;
    esac
}

luna() { tvt "luna-send -n 1 '$1' '$2' </dev/null"; }

case "$cmd" in
info)
    # Read only: files, /proc and luna queries that only read.
    tvt "
echo '== system'; uname -a; cat /var/run/nyx/os_info.json 2>/dev/null | head -c 800; echo
echo '== cpu'; grep -m1 -iE 'model name|Processor' /proc/cpuinfo; grep -m1 Features /proc/cpuinfo
echo '== libraries'; ls -l /usr/lib/libhelpers.so* /usr/lib/libSDL2* /usr/lib/libwayland-client.so* /usr/lib/libwayland-egl.so* /usr/lib/libEGL.so* /usr/lib/libGLESv2.so* /usr/lib/libpbnjson_c.so* /usr/lib/libxkbcommon.so* 2>&1
echo '== glibc'; ls /lib/libc-* /lib/libc.so.6 2>&1
echo '== fonts'; ls /usr/share/fonts 2>&1 | head -120
echo '== homebrew channel'; ls -d /media/developer/apps/usr/palm/applications/org.webosbrew.hbchannel /media/developer/apps/usr/palm/services/org.webosbrew.hbchannel.service 2>&1
echo '== jail configs'; ls /etc/jail* 2>&1; for f in /etc/jail_native_devmode.conf; do [ -f \$f ] && { echo \"-- \$f\"; head -60 \$f; }; done
echo '== window types known to the compositor and WAM'
for f in /usr/sbin/surface-manager /usr/bin/surface-manager /usr/lib/libluna-surfacemanager*.so* /usr/lib/libWebAppMgr*.so* /usr/lib/libwebos-wayland*.so*; do
  [ -f \"\$f\" ] && { echo \"-- \$f\"; grep -ao '_WEBOS_WINDOW_TYPE_[A-Z_]*' \"\$f\" | sort -u | tr '\n' ' '; echo; }
done
echo '== surface properties the compositor reads (needFocus, keepWindowOnAppSwitch, ...)'
for f in /usr/sbin/surface-manager /usr/bin/surface-manager /usr/lib/libluna-surfacemanager*.so* /usr/lib/libWebAppMgr*.so*; do
  [ -f \"\$f\" ] && { echo \"-- \$f\"; grep -aoE 'needFocus|keepWindowOnAppSwitch|launchedHidden|_WEBOS_LAYER[A-Z_]*|keepAliveApps|keyFilters' \"\$f\" | sort -u | tr '\n' ' '; echo; }
done
echo '== compositor QML that names them'
for d in /usr/lib/qml /usr/share/qml /usr/palm/qml /usr/lib/qt5/qml /usr/lib/surface-manager* /usr/share/surface-manager*; do
  [ -d \"\$d\" ] && grep -rlE 'needFocus|keepWindowOnAppSwitch|WINDOW_TYPE_FLOATING' \"\$d\" 2>/dev/null | head -20
done
echo '== configd keys (read only)'
luna-send -n 1 luna://com.webos.service.config/getConfigs '{\"configNames\":[\"com.webos.applicationManager.keepAliveApps\",\"com.webos.surfacemanager.keyFilters\"]}' </dev/null
echo; echo '== memory'; grep -E 'MemTotal|MemAvailable' /proc/meminfo
echo '== luna services of interest'; ls /usr/share/luna-service2/services.d 2>/dev/null | grep -iE 'applicationmanager|capture|networkinput|hbchannel'
echo '== foreground app'; luna-send -n 1 luna://com.webos.service.applicationmanager/getForegroundAppInfo '{}' </dev/null
echo; echo '== listApps (first 600 bytes)'; luna-send -n 1 luna://com.webos.service.applicationmanager/listApps '{}' </dev/null | head -c 600
echo; echo '== this app'; ls -l $APP_DIR 2>&1 | head -20; ls -ld /var/palm/jail/$APP_ID /var/palm/jail/$APP_ID/tmp 2>&1
"
    ;;
log)
    # The app's own log (in its jail's /tmp), then the end of the autostart daemon's.
    path=${1:-/var/palm/jail/$APP_ID/tmp/$BIN.log}
    tv "cat '$path' 2>/dev/null || { echo 'no log at $path; found:'; find /var/palm/jail -maxdepth 4 -name '$BIN*.log' 2>/dev/null; }
        for c in /media/developer/apps/var/lib/webocu/$APP_ID/autostart.log; do
            [ -f \$c ] && { echo \"== \$c\"; tail -40 \$c; }
        done; true"
    ;;
fixtures)
    # Read only: LG's fonts, through a tar on stdout, for the simulator's text.
    out=$ROOT/fixtures
    mkdir -p "$out/fs"
    printf '%s\n' /usr/share/fonts/LG_Smart_UI-Regular.ttf /usr/share/fonts/LG_Smart_UI-SemiBold.ttf \
        /usr/share/fonts/LG_Smart_UI-Bold.ttf |
        tv "tar cf - -T - 2>/dev/null; true" | tar xf - -C "$out/fs" 2>/dev/null || true
    echo "fixtures/fs: $(find "$out/fs" -type f | wc -l) files"
    ;;
state)
    # Read only: what is in front, our process (memory), the power state.
    tvt "
echo '== foreground'; luna-send -n 1 luna://com.webos.service.applicationmanager/getForegroundAppInfo '{}' </dev/null
echo; echo '== power'; luna-send -n 1 luna://com.webos.service.tvpower/power/getPowerState '{}' </dev/null
echo; echo '== $BIN'; for p in \$(pidof $BIN); do grep -E 'VmRSS|VmHWM' /proc/\$p/status; done; true
"
    ;;
install)
    # Close the app first: an install while it runs leaves the old files in place ("app is locked").
    # Done when the installed binary and SDL are the package's (the version number alone is no proof,
    # and the binary alone is none either: a change to SDL only leaves it as it was).
    ipk=${1:?ipk}; bin=${2:?the packaged binary}
    files="$BIN lib/libSDL2-2.0.so.0"
    want=$(cd "$(dirname "$bin")" && md5sum $files | cut -d' ' -f1 | tr '\n' ' ')
    remote=/media/developer/temp/$(basename "$ipk")
    luna luna://com.webos.service.applicationmanager/closeByAppId "{\"id\":\"$APP_ID\"}" >/dev/null || true
    sleep 2
    # The app's own crash dumps (written to its folder, the process's working directory).
    tv "rm -f $APP_DIR/core.*"
    tv "mkdir -p /media/developer/temp && cat > '$remote'" < "$ipk"
    echo "uploaded $(basename "$ipk")"
    tvt "luna-send -n 1 -f luna://com.webos.appInstallService/dev/install '{\"id\":\"testApp\",\"ipkUrl\":\"$remote\",\"subscribe\":false}' </dev/null" >/dev/null
    i=0; got=
    while [ $i -lt 40 ]; do
        got=$(tv "cd $APP_DIR && md5sum $files 2>/dev/null | cut -d' ' -f1 | tr '\n' ' '" || true)
        if [ "$got" = "$want" ]; then
            tv "rm -f '$remote'" || true
            echo "$APP_ID is installed (binary, SDL: $want)"
            exit 0
        fi
        i=$((i + 1)); sleep 1
    done
    echo "install did not finish: the TV has ${got:-nothing}, not $want" >&2
    exit 1
    ;;
launch)
    # Right after an install the app manager answers "app is locked" for a moment.
    params=${1:-'{}'}
    i=0
    while :; do
        reply=$(luna luna://com.webos.applicationManager/launch "{\"id\":\"$APP_ID\",\"params\":$params}")
        echo "$reply"
        case "$reply" in *'app is locked'*) ;; *) break ;; esac
        i=$((i + 1)); [ $i -ge 10 ] && break
        sleep 1
    done
    ;;
close)
    luna luna://com.webos.service.applicationmanager/closeByAppId "{\"id\":\"$APP_ID\"}" ||
        luna luna://com.webos.applicationManager/closeByAppId "{\"id\":\"$APP_ID\"}"
    echo; sleep 1
    ;;
shot)
    out=${1:-build/tv.jpg}
    luna luna://com.webos.service.capture/executeOneShot \
        "{\"path\":\"/tmp/$BIN-shot.jpg\",\"method\":\"DISPLAY\",\"width\":1920,\"height\":1080,\"format\":\"JPEG\"}"
    echo
    tv "cat /tmp/$BIN-shot.jpg; rm -f /tmp/$BIN-shot.jpg" > "$ROOT/$out"
    echo "$out: $(wc -c < "$ROOT/$out") bytes"
    ;;
key)
    luna luna://com.webos.service.networkinput/sendSpecialKey "{\"key\":\"${1:?key}\"}"
    echo
    ;;
uninstall)
    luna luna://com.webos.appInstallService/dev/remove "{\"id\":\"$APP_ID\"}"
    echo
    ;;
check)
    # Read only: a login and nothing else. The first one records the TV's key in build/known_hosts.
    if tv true; then
        echo "ok: $TV_USER@$TV:$TV_PORT${DEVICE:+ ($DEVICE)}"
    else
        echo "no login to $TV_USER@$TV:$TV_PORT: make tv-add TV=<address> again to change the address or the password" >&2
        exit 1
    fi
    ;;
*)
    echo "usage: $0 info|log|fixtures|state|check|install|launch|close|shot|key|uninstall|bind" >&2
    exit 2
    ;;
esac
