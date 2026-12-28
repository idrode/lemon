// Lemon: search, library, and the player over both.
import QtQuick
import QtQuick.Window
import QtQuick.Controls.Basic
import LemonUi

Window {
    id: win
    width: 558; height: 1240
    visible: true
    color: Theme.bg
    title: "Lemon"

    readonly property bool wide: width > height
    property bool playerOpen: false
    property string tab: "search"
    property var st: ({ song: null, mode: "idle", wants: false, repeat: "off" })
    property var queue: ({ past: [], now: null, next: [] })
    property var library: ({ songs: [], albums: [], artists: [], playlists: [] })
    property var saved: ({})                    // "song:ID" -> true
    readonly property var song: st.song
    readonly property string songId: st.song ? st.song.id : ""
    readonly property bool wants: st.wants === true && st.mode !== "idle"
    property real ms: 0
    property real at: 0
    property real base: 0                       // `at` when `stamp` was
    property double stamp: 0
    readonly property int room: (song ? 90 : 20)

    // ── the service ──
    property var waiting: ({})
    function ask(what, arg, then) { waiting[Lemon.ask(what, arg)] = then }
    function parse(t) { try { return JSON.parse(t) } catch (e) { return { error: "Respuesta sin sentido" } } }
    function read(what) {
        const all = what === "all"
        if (all || what === "state" || what === "seek") ask("state", "", r => {
            if (r.error) { if (all) toast.show(r.error); return }
            st = r; ms = r.ms; jumpTo(r.at)
        })
        if (all || what === "queue") ask("queue", "", r => { if (!r.error) queue = r })
        if (all || what === "library") ask("library", "", r => {
            if (r.error) return
            const s = {}
            for (const x of r.songs) s["song:" + x.id] = true
            for (const g of [r.albums, r.artists, r.playlists]) for (const x of g) s[x.kind + ":" + x.id] = true
            library = r; saved = s
        })
    }
    Connections {
        target: Lemon
        function onChanged(what) { win.read(what) }
        function onFailed(text) { toast.show(text); win.read("library") }
        function onAnswered(id, json) { const f = win.waiting[id]; delete win.waiting[id]; if (f) f(win.parse(json)) }
        function onKnocked() { win.requestActivate() }
    }
    Component.onCompleted: { Lemon.start(); read("all") }
    onActiveChanged: if (active) read("state")

    // the clock runs here, only while someone looks
    function jumpTo(t) { base = t; stamp = Date.now(); at = t }
    Timer {
        interval: 200; repeat: true
        running: win.active && win.st.mode === "playing" && win.wants
        onTriggered: win.at = Math.min(win.ms || 1e12, win.base + Date.now() - win.stamp)
    }

    // ── what the pages use ──
    function clock(t) {
        if (!t) return ""
        const s = Math.floor(t / 1000), h = Math.floor(s / 3600), m = Math.floor(s / 60) % 60
        return (h ? h + ":" + String(m).padStart(2, "0") : m) + ":" + String(s % 60).padStart(2, "0")
    }
    function about(x) {
        const kinds = { "Album": "Álbum", "Single": "Sencillo", "Compilation": "Recopilatorio", "Audiobook": "Audiolibro", "Podcast": "Pódcast" }
        return [x.kind === "album" ? kinds[x.type] || x.type : x.kind === "playlist" ? "Lista" : "", x.sub, x.year > 0 ? x.year : "", x.count > 0 ? x.count + " canciones" : ""].filter(t => t).join("  ·  ")
    }
    function play(list, place, song) { Lemon.order("start", list, place + "\t" + song.id) }
    function toggle() {
        st = Object.assign({}, st, { wants: !wants, mode: st.mode === "idle" ? "loading" : st.mode })   // at once; the service corrects it
        Lemon.order(wants ? "play" : "pause", "", "")
    }
    function save(kind, id, on, name) {
        const s = Object.assign({}, saved)
        if (on) s[kind + ":" + id] = true; else delete s[kind + ":" + id]
        saved = s
        Lemon.order(on ? "save" : "unsave", kind, id)
        toast.show(on ? "Guardado en la biblioteca" : "Quitado de la biblioteca")
    }
    function moveNext(from, to) { const n = queue.next.slice(); n.splice(to, 0, n.splice(from, 1)[0]); queue = Object.assign({}, queue, { next: n }) }
    function menu(song, list, place) { sheet.open(song, list, place) }
    function open(kind, id) {
        playerOpen = false
        stack.push(collection, { kind: kind, ident: id })
    }
    function back() {
        if (sheet.shown) sheet.close()
        else if (playerOpen) playerOpen = false
        else if (stack.depth > 1) stack.pop()
        else if (tab !== "search") tab = "search"
        else if (search.results) search.clear()
    }
    Shortcut { sequences: ["Back", "Esc"]; onActivated: win.back() }

    StackView {
        id: stack
        anchors { fill: parent; leftMargin: win.wide ? 84 : 0; bottomMargin: win.wide ? 0 : tabs.height }
        focus: true
        initialItem: Item {
            Search { id: search; anchors.fill: parent; visible: win.tab === "search" }
            Library { anchors.fill: parent; visible: win.tab === "library" }
        }
        pushEnter: Transition { NumberAnimation { property: "x"; from: stack.width; to: 0; duration: 260; easing.type: Easing.OutCubic } }
        pushExit: Transition { NumberAnimation { property: "x"; from: 0; to: -stack.width * 0.25; duration: 260; easing.type: Easing.OutCubic } }
        popEnter: Transition { NumberAnimation { property: "x"; from: -stack.width * 0.25; to: 0; duration: 260; easing.type: Easing.OutCubic } }
        popExit: Transition { NumberAnimation { property: "x"; from: 0; to: stack.width; duration: 260; easing.type: Easing.OutCubic } }
    }
    Component { id: collection; Collection {} }

    Rectangle {
        visible: win.song !== null
        anchors { left: stack.left; right: stack.right; bottom: stack.bottom }
        height: 110
        gradient: Gradient { GradientStop { position: 0; color: "#00000000" } GradientStop { position: 0.6; color: "#000000" } }
    }
    MiniBar {
        visible: win.song !== null
        anchors { left: stack.left; right: stack.right; bottom: stack.bottom; leftMargin: 12; rightMargin: 12; bottomMargin: 8 }
    }
    // the tabs: below, or on the left in landscape
    Rectangle {
        id: tabs
        anchors { left: parent.left; bottom: parent.bottom }
        width: win.wide ? 84 : parent.width; height: win.wide ? parent.height : 82
        color: Theme.bg
        Grid {
            anchors.centerIn: parent
            columns: win.wide ? 1 : 2; spacing: win.wide ? 30 : 0
            Repeater {
                model: [{ k: "search", t: "Buscar", i: "search" }, { k: "library", t: "Biblioteca", i: "library_music" }]
                Item {
                    id: t
                    required property var modelData
                    readonly property bool on: win.tab === modelData.k
                    width: win.wide ? 84 : tabs.width / 2; height: 62
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter; y: 2
                        width: 66; height: 34; radius: 17; color: t.on ? Theme.accent : "transparent"
                        Sym { anchors.centerIn: parent; text: t.modelData.i; filled: t.on; color: t.on ? Theme.accentInk : Theme.fgDim }
                    }
                    T { anchors.horizontalCenter: parent.horizontalCenter; y: 41; text: t.modelData.t; font.pixelSize: 12; color: t.on ? Theme.fg : Theme.fgDim }
                    MouseArea { anchors.fill: parent; onClicked: { if (stack.depth > 1) stack.pop(null); win.tab = t.modelData.k } }
                }
            }
        }
    }
    Player { width: parent.width; height: parent.height }
    SongMenu { id: sheet }
    Toast { id: toast; room: 170 }
}
