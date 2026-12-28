// The first page: a search, and before it what was played and searched.
import QtQuick
import QtQuick.Controls.Basic
import LemonUi

Item {
    id: page
    property var found: null
    property var past: ({ songs: [], searches: [] })
    property string asked: ""
    property string error: ""
    property string tab: "songs"
    property bool busy: false
    readonly property var groups: [{ k: "songs", t: "Canciones" }, { k: "albums", t: "Álbumes" }, { k: "artists", t: "Artistas" }, { k: "playlists", t: "Listas" }]
    readonly property bool results: asked !== ""
    readonly property var rows: results ? (found ? found[tab] : []) : past.songs
    function search(q) {
        q = q.trim(); if (!q) return
        field.text = q; field.focus = false
        asked = q; found = null; error = ""; busy = true
        win.ask("search", q, r => {
            if (asked !== q) return             // another one was asked since
            busy = false
            if (r.error) { error = r.error; return }
            found = r
            if (r[tab].length === 0) for (const g of groups) if (r[g.k].length) { tab = g.k; break }
            history()
        })
    }
    function history() { win.ask("history", "", r => { if (!r.error) past = r }) }
    function clear() { field.text = ""; asked = ""; found = null; error = ""; busy = false }
    Component.onCompleted: history()
    Connections { target: win; function onSongIdChanged() { if (!page.results) later.restart() } }
    Timer { id: later; interval: 1500; onTriggered: page.history() }

    Column {
        id: top
        width: parent.width
        z: 2
        Item { width: 1; height: win.wide ? 12 : 22 }
        T { visible: !win.wide; x: 22; text: "Lemon"; font.pixelSize: 34; font.weight: Font.Bold }
        Item { visible: !win.wide; width: 1; height: 16 }
        Rectangle {
            x: 16; width: parent.width - 32; height: 50; radius: 25; color: Theme.field
            Sym { id: glass; x: 15; anchors.verticalCenter: parent.verticalCenter; text: "search"; color: Theme.fgDim }
            TextInput {
                id: field
                anchors { left: glass.right; leftMargin: 10; right: parent.right; rightMargin: 48; verticalCenter: parent.verticalCenter }
                font.family: Theme.font; font.pixelSize: 17; color: Theme.fg; clip: true
                selectionColor: Theme.accent; selectedTextColor: Theme.accentInk
                inputMethodHints: Qt.ImhNoPredictiveText
                onAccepted: page.search(text)
                T { visible: field.text === "" && field.preeditText === ""; text: "Canción, artista o álbum"; color: Theme.fgFaint; font.pixelSize: 17 }
            }
            IconButton { anchors { right: parent.right; verticalCenter: parent.verticalCenter } visible: field.text !== ""; icon: "close"; ink: Theme.fgDim; glyph: 24; onTapped: { page.clear(); field.forceActiveFocus() } }
        }
        Item { width: 1; height: 12 }
        Flickable {
            visible: page.found !== null
            width: parent.width; height: 40; contentWidth: chips.width + 32; flickableDirection: Flickable.HorizontalFlick
            Row {
                id: chips
                x: 16; spacing: 8
                Repeater {
                    model: page.found ? page.groups.filter(g => page.found[g.k].length > 0) : []
                    Chip { required property var modelData; text: modelData.t; on: page.tab === modelData.k; onTapped: { page.tab = modelData.k; list.positionViewAtBeginning() } }
                }
            }
        }
        Item { width: 1; height: 8 }
    }
    ListView {
        id: list
        anchors { top: top.bottom; left: parent.left; right: parent.right; bottom: parent.bottom; leftMargin: 10; rightMargin: 10 }
        clip: true
        model: page.rows
        bottomMargin: win.room
        onMovementStarted: field.focus = false
        header: Column {
            width: list.width
            visible: !page.results; height: visible ? implicitHeight : 0
            Repeater {
                model: page.results ? [] : page.past.searches.slice(0, win.wide ? 3 : 6)
                Rectangle {
                    id: s
                    required property string modelData
                    width: list.width; height: 50; radius: 16; color: t.pressed ? Theme.cardPress : "transparent"
                    Sym { id: h; x: 14; anchors.verticalCenter: parent.verticalCenter; text: "history"; color: Theme.fgFaint }
                    T { anchors { left: h.right; leftMargin: 16; right: x.left; verticalCenter: parent.verticalCenter } text: s.modelData; textFormat: Text.PlainText; font.pixelSize: 16; elide: Text.ElideRight }
                    MouseArea { id: t; anchors.fill: parent; onClicked: page.search(s.modelData) }
                    IconButton { id: x; anchors { right: parent.right; verticalCenter: parent.verticalCenter } width: 44; icon: "close"; ink: Theme.fgFaint; glyph: 20
                        onTapped: { Lemon.order("forget", s.modelData, ""); page.past = Object.assign({}, page.past, { searches: page.past.searches.filter(q => q !== s.modelData) }) } }
                }
            }
            T { visible: page.past.songs.length > 0; x: 12; topPadding: 16; bottomPadding: 10; text: "Escuchado hace poco"; font.pixelSize: 19; font.weight: Font.Bold }
            T { visible: page.past.songs.length === 0 && page.past.searches.length === 0; width: parent.width; topPadding: win.wide ? 40 : 160; horizontalAlignment: Text.AlignHCenter; color: Theme.fgDim; text: "Busca algo para empezar" }
        }
        delegate: Loader {
            id: cell
            required property var modelData
            required property int index
            width: list.width
            sourceComponent: !page.results || page.tab === "songs" ? asSong : asGroup
            Component { id: asSong; SongRow { song: cell.modelData; list: page.results ? page.found.key : "history"; place: cell.index; onTapped: win.play(list, place, song) } }
            Component { id: asGroup; GroupRow { item: cell.modelData } }
        }
    }
    BusyIndicator { anchors.centerIn: parent; running: page.busy; palette.dark: Theme.accent }
    T {
        anchors.centerIn: parent; width: parent.width - 80; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; color: Theme.fgDim
        visible: page.error !== "" || (page.found !== null && page.rows.length === 0)
        text: page.error || "Nada coincide con «" + page.asked + "»"
    }
}
