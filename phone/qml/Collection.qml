// An album, an artist or a playlist.
import QtQuick
import QtQuick.Controls.Basic
import LemonUi

Item {
    id: page
    property string kind: ""
    property string ident: ""
    property var data_: null
    property string error: ""
    readonly property var head: data_ ? data_.head : ({})
    readonly property bool kept: win.saved[kind + ":" + ident] === true
    readonly property bool round: kind === "artist"
    Component.onCompleted: load()
    function load() { error = ""; win.ask(kind, ident, r => { if (r.error) error = r.error; else data_ = r }) }

    ListView {
        id: view
        anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
        visible: page.data_ !== null
        model: page.data_ ? page.data_.songs : []
        clip: true
        bottomMargin: win.room
        header: Column {
            width: view.width
            Item { width: 1; height: win.wide ? 14 : 70 }
            Item {
                width: parent.width; height: win.wide ? 170 : 390
                Cover {
                    id: art
                    width: win.wide ? 160 : 250; height: width; radius: page.round ? width / 2 : 24; large: true
                    x: win.wide ? 60 : (parent.width - width) / 2
                    url: page.head.cover || ""; glyph: page.round ? "person" : "album"
                }
                Column {
                    x: win.wide ? 244 : 12; y: win.wide ? 10 : 270
                    width: parent.width - x - 12
                    spacing: 6
                    T { width: parent.width; text: page.head.name || ""; textFormat: Text.PlainText; font.pixelSize: 26; font.weight: Font.Bold; elide: Text.ElideRight; horizontalAlignment: win.wide ? Text.AlignLeft : Text.AlignHCenter }
                    T { width: parent.width; text: win.about(page.head); textFormat: Text.PlainText; color: Theme.fgDim; elide: Text.ElideRight; horizontalAlignment: win.wide ? Text.AlignLeft : Text.AlignHCenter }
                    Row {
                        topPadding: 4
                        anchors.horizontalCenter: win.wide ? undefined : parent.horizontalCenter
                        spacing: 8
                        Chip { visible: view.count > 0; text: "Reproducir"; icon: "play_arrow"; back: Theme.accent; ink: Theme.accentInk; onTapped: Lemon.order("startall", page.data_.key, "") }
                        Chip { visible: view.count > 0; text: "Aleatorio"; icon: "shuffle"; onTapped: Lemon.order("startall", page.data_.key, "shuffle") }
                        IconButton { width: 40; height: 40; back: Theme.card; icon: "favorite"; filled: page.kept; on: page.kept; onTapped: win.save(page.kind, page.ident, !page.kept, page.head.name) }
                    }
                }
            }
            T { visible: page.round && view.count > 0; x: 12; bottomPadding: 8; text: "Populares"; font.pixelSize: 19; font.weight: Font.Bold }
        }
        delegate: SongRow {
            required property var modelData
            required property int index
            width: view.width
            song: modelData; list: page.data_.key; place: index; numbered: page.kind === "album"
            onTapped: win.play(list, place, song)
        }
        footer: Column {
            width: view.width
            visible: page.round && page.data_ !== null && page.data_.albums.length > 0
            height: visible ? implicitHeight : 0
            T { x: 12; topPadding: 20; bottomPadding: 8; text: "Álbumes"; font.pixelSize: 19; font.weight: Font.Bold }
            Repeater { model: page.round && page.data_ ? page.data_.albums : []; GroupRow { required property var modelData; width: view.width; item: modelData } }
        }
    }
    IconButton { x: 10; y: 12; back: "#cc1c1c1e"; icon: "arrow_back"; glyph: 26; onTapped: win.back() }
    BusyIndicator { anchors.centerIn: parent; running: page.data_ === null && page.error === ""; palette.dark: Theme.accent }
    Column {
        anchors.centerIn: parent; spacing: 16; visible: page.error !== ""
        T { anchors.horizontalCenter: parent.horizontalCenter; width: page.width - 80; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.Wrap; color: Theme.fgDim; text: page.error }
        Chip { anchors.horizontalCenter: parent.horizontalCenter; text: "Reintentar"; onTapped: page.load() }
    }
}
