// An album, an artist or a playlist in a list.
import QtQuick
import LemonUi

Rectangle {
    id: row
    property var item: ({})
    height: 76; radius: 16
    color: tap.pressed ? Theme.cardPress : "transparent"
    Cover { id: c; x: 8; width: 60; height: 60; anchors.verticalCenter: parent.verticalCenter; url: row.item.cover || ""; radius: row.item.kind === "artist" ? 30 : 11; glyph: row.item.kind === "artist" ? "person" : row.item.kind === "album" ? "album" : "queue_music" }
    Column {
        anchors { left: c.right; leftMargin: 14; right: parent.right; rightMargin: 14; verticalCenter: parent.verticalCenter }
        spacing: 4
        T { width: parent.width; text: row.item.name || ""; textFormat: Text.PlainText; font.pixelSize: 16; elide: Text.ElideRight }
        T { width: parent.width; text: win.about(row.item); textFormat: Text.PlainText; font.pixelSize: 13; color: Theme.fgDim; elide: Text.ElideRight }
    }
    MouseArea { id: tap; anchors.fill: parent; onClicked: win.open(row.item.kind, row.item.id) }
}
