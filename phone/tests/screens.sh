#!/bin/bash
# Pictures of every screen, in a headless cage on the phone, with the real
# YouTube Music, no sound and folders of its own:  screens.sh OUT_DIR tall|wide
OUT=$1; WHAT=$2; HERE=$(cd "$(dirname "$0")" && pwd); BIN=${BIN:-$HERE/../target/release/lemon}
if [ -z "$INSIDE" ]; then
	R=$(mktemp -d); chmod 700 "$R"; mkdir -p "$OUT" "$R"/{data,cache,state}
	export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native LEMON_GAIN=0 XDG_DATA_HOME=$R/data XDG_CACHE_HOME=$R/cache XDG_STATE_HOME=$R/state
	INSIDE=1 XDG_RUNTIME_DIR=$R WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 timeout 55 dbus-run-session -- cage -- bash "$0" "$@"
	rm -rf "$R"; exit
fi
export QT_FORCE_STDERR_LOGGING=1 QT_QPA_PLATFORM=wayland QT_WAYLAND_DISABLE_WINDOWDECORATION=1
M=1116x2480; [ "$WHAT" = wide ] && { M=2480x1116; export W=1240 H=558; }
wlr-randr --output HEADLESS-1 --custom-mode $M --scale 2
"$BIN" --daemon 2>"$OUT/$WHAT-daemon.log" & sleep 1
get() { gdbus call --timeout 20 --session --dest org.nx769j.Lemon --object-path /org/nx769j/Lemon --method org.nx769j.Lemon1.Get "$1" "$2"; }
Q="Kevin MacLeod"
S=$(get search "$Q" | python3 -c 'import sys,ast,json;d=json.loads(ast.literal_eval(sys.stdin.read())[0]);print("\n".join(s["id"] for s in d["songs"][:4]));print(d["albums"][0]["id"])')
set -- $S
"$BIN" --do save song "$1"; "$BIN" --do save song "$2"; "$BIN" --do save album "$5"
"$BIN" --do start "search:$Q" "0	$1"
shot() { sleep "${2:-0.6}"; grim -s 1 "$OUT/$WHAT-$1.png"; }
click() { "$HERE/click" "$@"; }
"$BIN" 2>"$OUT/$WHAT.log" &
shot 01-inicio 3.5
if [ "$WHAT" = wide ]; then
	click 300 116; shot 02-buscar 3.5
	click 600 510; shot 03-reproductor 1.2
	click 795 382; shot 04-letra 5
	exit
fi
click 200 170; shot 02-buscar 3.5
click 160 170; shot 03-albumes 1.5
click 200 260; shot 04-album 3
click 32 38; sleep 0.4; click 418 1200; shot 05-biblioteca 1
click 538 300; shot 06-menu
click 280 100; sleep 0.4; click 200 1115; shot 07-reproductor 1.2
get search "Rick Astley Never Gonna Give You Up" >"$XDG_RUNTIME_DIR/r"
R=$(python3 -c 'import sys,ast,json;print(json.loads(ast.literal_eval(sys.stdin.read())[0])["songs"][0]["id"])' <"$XDG_RUNTIME_DIR/r")
"$BIN" --do start "search:Rick Astley Never Gonna Give You Up" "0	$R"; sleep 2; "$BIN" --do seek 48000
click 165 1187; shot 08-letra 5
click 280 1187; shot 09-cola 1
click 395 1187; click 395 1187; click 280 1187; shot 10-dormir 1
top -bn1 -d1 | grep -E "lemon|cage" >"$OUT/$WHAT-cpu.txt"
