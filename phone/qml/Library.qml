// What was saved.
import QtQuick
import LemonUi

Item {
    id: page
    property string tab: "songs"
    readonly property var lib: win.library
    readonly property var rows: lib[tab] || []
    readonly property var groups: [{ k: "songs", t: "Canciones" }, { k: "albums", t: "Álbumes" }, { k: "artists", t: "Artistas" }, { k: "playlists", t: "Listas" }]
    ListView {
        id: list
        anchors { fill: parent; leftMargin: 10; rightMargin: 10 }
        model: page.rows
        clip: true
        bottomMargin: win.room
        header: Column {
            width: list.width
            Item { width: 1; height: win.wide ? 12 : 22 }
            T { visible: !win.wide; x: 12; text: "Biblioteca"; font.pixelSize: 34; font.weight: Font.Bold; bottomPadding: 16 }
            Flickable {
                width: parent.width; height: 40; contentWidth: chips.width + 12; flickableDirection: Flickable.HorizontalFlick
                Row { id: chips; x: 6; spacing: 8; Repeater { model: page.groups; Chip { required property var modelData; text: modelData.t; on: page.tab === modelData.k; onTapped: page.tab = modelData.k } } }
            }
            Item { width: 1; height: 12 }
            Row {
                x: 6; spacing: 8; visible: page.tab === "songs" && page.rows.length > 0
                height: visible ? 52 : 0
                Chip { text: "Reproducir"; icon: "play_arrow"; back: Theme.accent; ink: Theme.accentInk; onTapped: Lemon.order("startall", "library", "") }
                Chip { text: "Aleatorio"; icon: "shuffle"; onTapped: Lemon.order("startall", "library", "shuffle") }
            }
            T { visible: page.rows.length === 0; width: parent.width; topPadding: win.wide ? 40 : 160; horizontalAlignment: Text.AlignHCenter; color: Theme.fgDim; text: "Lo que guardes con el corazón aparecerá aquí" }
        }
        delegate: Loader {
            id: cell
            required property var modelData
            required property int index
            width: list.width
            sourceComponent: page.tab === "songs" ? asSong : asGroup
            Component { id: asSong; SongRow { song: cell.modelData; list: "library"; place: cell.index; onTapped: win.play(list, place, song) } }
            Component { id: asGroup; GroupRow { item: cell.modelData } }
        }
    }
}
