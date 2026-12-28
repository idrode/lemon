// The song, above the tabs: tap or pull up for the whole player.
import QtQuick
import LemonUi

Rectangle {
    id: bar
    height: 68; radius: 22
    color: Theme.card
    clip: true
    MouseArea {
        anchors.fill: parent
        property real from: 0
        onPressed: e => from = e.y
        onReleased: e => { if (e.y - from < 12) win.playerOpen = true }
    }
    Cover { id: c; x: 9; width: 50; height: 50; radius: 13; anchors.verticalCenter: parent.verticalCenter; url: win.song ? win.song.cover : "" }
    Column {
        anchors { left: c.right; leftMargin: 13; right: keys.left; rightMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 3
        T { width: parent.width; text: win.song ? win.song.name : ""; textFormat: Text.PlainText; font.pixelSize: 15; font.weight: Font.Medium; elide: Text.ElideRight }
        T { width: parent.width; text: win.song ? win.song.artists : ""; textFormat: Text.PlainText; font.pixelSize: 13; color: Theme.fgDim; elide: Text.ElideRight }
    }
    Row {
        id: keys
        anchors { right: parent.right; rightMargin: 10; verticalCenter: parent.verticalCenter }
        IconButton { icon: win.wants ? "pause" : "play_arrow"; filled: true; glyph: 32; onTapped: win.toggle() }
        IconButton { icon: "skip_next"; filled: true; glyph: 30; enabled: win.st.next === true; onTapped: Lemon.order("next", "", "") }
    }
    Rectangle { x: 22; anchors.bottom: parent.bottom; height: 3; radius: 1.5; color: Theme.accent; width: win.ms > 0 ? (parent.width - 44) * Math.min(1, win.at / win.ms) : 0 }
}
