#!/bin/bash
# The service against the real YouTube Music, in silence, on a bus and in
# folders of its own. Needs the network and a sound server. ~40 s.
#   tests/service.sh [BINARY]
cd "$(dirname "$0")/.." || exit 1
BIN=$(realpath "${1:-target/release/lemon}")
if [ -z "$LEMON_TEST" ]; then
	T=$(mktemp -d)
	export LEMON_TEST=$T LEMON_GAIN=0 XDG_DATA_HOME=$T/data XDG_CACHE_HOME=$T/cache XDG_STATE_HOME=$T/state
	# the sound server's socket stays reachable
	export PULSE_SERVER=unix:$XDG_RUNTIME_DIR/pulse/native PIPEWIRE_RUNTIME_DIR=$XDG_RUNTIME_DIR XDG_RUNTIME_DIR=$T/run
	mkdir -p -m700 "$T"/{data,cache,state,run}
	dbus-run-session -- "$0" "$BIN"; r=$?
	cp "$T/log" /tmp/lemon-service.log 2>/dev/null
	rm -rf "$T"; exit $r
fi
D="--session --dest org.nx769j.Lemon --object-path /org/nx769j/Lemon"
start() { "$BIN" --daemon 2>>"$LEMON_TEST/log" & P=$!; for _ in $(seq 50); do gdbus call $D --method org.freedesktop.DBus.Peer.Ping >/dev/null 2>&1 && return; sleep 0.1; done; }
get() { python3 -c 'import sys,ast;print(ast.literal_eval(sys.stdin.read())[0])' <<<"$(gdbus call --timeout 30 $D --method org.nx769j.Lemon1.Get "$1" "$2")"; }
do_() { "$BIN" --do "$@"; }
j() { python3 -c "import sys,json;d=json.load(sys.stdin);print($1)"; }
prop() { gdbus call --session --dest org.mpris.MediaPlayer2.lemon --object-path /org/mpris/MediaPlayer2 --method org.freedesktop.DBus.Properties.Get org.mpris.MediaPlayer2.Player "$1"; }
bad=0
ok() { if eval "$2"; then echo "ok   $1"; else echo "MAL  $1: $(eval "echo \"$3\"")"; bad=1; fi; }
# waits up to $1 s for the state's $2
until_() { local n=$(($1 * 5)); while ((n--)); do [ "$(get state "" | j "$2")" = True ] && return 0; sleep 0.2; done; return 1; }
start
Q="Kevin MacLeod Carefree"
S=$(get search "$Q")
ok "búsqueda" '[ "$(j "len(d[\"songs\"])>3 and len(d[\"albums\"])>0 and len(d[\"artists\"])>0" <<<"$S")" = True ]' '${S:0:200}'
id() { j "d['songs'][$1]['id']" <<<"$S"; }
do_ start "search:$Q" "0	$(id 0)"
ok "suena" 'until_ 20 "d[\"mode\"]==\"playing\" and d[\"at\"]>800"' '$(get state "")'
ok "mpris: en marcha" 'prop PlaybackStatus | grep -q Playing' '$(prop PlaybackStatus)'
ok "mpris: título" 'prop Metadata | grep -q "xesam:title"' '$(prop Metadata)'
C=$(get cover "160 $(j "d['songs'][0]['cover']" <<<"$S")" | tr -d '"')
ok "carátula en disco" '[ -s "$C" ]' '$C'
do_ seek 30000; sleep 1.5
ok "saltar dentro de la canción" 'until_ 8 "d[\"mode\"]==\"playing\" and 30000<d[\"at\"]<42000"' '$(get state "")'
do_ pause; sleep 0.5
A=$(get state "" | j 'd["at"]'); sleep 1
ok "pausa" '[ "$(get state "" | j "d[\"mode\"]==\"paused\" and d[\"at\"]==$A")" = True ]' '$A $(get state "")'
do_ play
ok "sigue" 'until_ 5 "d[\"mode\"]==\"playing\" and d[\"at\"]>$A"' '$(get state "")'
do_ next
ok "siguiente" 'until_ 15 "d[\"mode\"]==\"playing\" and d[\"song\"][\"id\"]==\"$(id 1)\""' '$(get state "")'
do_ enqueue "search:$Q" "3	$(id 3)"; do_ next-up "search:$Q" "0	$(id 0)"; sleep 0.2
ok "cola: a continuación y al final" '[ "$(get queue "" | j "[t[\"id\"] for t in d[\"next\"][:2]]==[\"$(id 0)\",\"$(id 3)\"]")" = True ]' '$(get queue "" | j "[t[\"id\"] for t in d[\"next\"][:4]]")'
do_ move 1 2; sleep 0.2
ok "cola: mover" '[ "$(get queue "" | j "d[\"next\"][1][\"id\"]==\"$(id 0)\"")" = True ]' ''
do_ clear; do_ radio 1
ok "parecidas al vaciarse la cola" 'for i in $(seq 40); do [ "$(get queue "" | j "d[\"similar\"]>3")" = True ] && break; sleep 0.2; done; [ $i -lt 40 ]' '$(get queue "" | j "len(d[\"next\"])")'
do_ save song "$(id 0)"
ok "guardar" '[ "$(get library "" | j "d[\"songs\"][0][\"id\"]==\"$(id 0)\"")" = True ]' ''
do_ heart; sleep 0.2
ok "corazón de la isla" '[ "$(get library "" | j "len(d[\"songs\"])==2 and True")" = True ] && grep -q "\"saved\":true" "$XDG_STATE_HOME/lemon-now.json"' ''
L=$(j "d['seek']" <<<'{"seek":1}'); M=$(get state "" | j 'd["ms"]')
do_ seek $((M - 5000)); N=$(get queue "" | j 'd["next"][0]["id"]')
ok "enlaza con la siguiente al acabar" 'until_ 20 "d[\"mode\"]==\"playing\" and d[\"song\"][\"id\"]==\"$N\" and d[\"at\"]>500"' '$(get state "")'
echo "Ana" >"$XDG_RUNTIME_DIR/nx769j-call-active"
ok "una llamada la pausa" 'until_ 6 "not d[\"wants\"]"' '$(get state "")'
echo >"$XDG_RUNTIME_DIR/nx769j-call-active"
ok "y sigue al colgar" 'until_ 6 "d[\"mode\"]==\"playing\""' '$(get state "")'
do_ pause; sleep 0.3; kill $P; wait $P 2>/dev/null; start
ok "la cola vuelve tras reiniciar" '[ "$(get state "" | j "d[\"song\"][\"id\"]==\"$N\" and d[\"at\"]>500 and d[\"mode\"]==\"idle\"")" = True ]' '$(get state "")'
do_ play
ok "y suena desde donde estaba" 'until_ 20 "d[\"mode\"]==\"playing\" and d[\"at\"]>500"' '$(get state "")'
kill $P
exit $bad
