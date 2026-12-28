// A song in a list: tap plays, the heart saves, the dots open its menu.
import QtQuick
import LemonUi

Rectangle {
    id: row
    property var song: ({})
    property string list: ""            // the list it is played from
    property int place: 0
    property bool numbered: false       // on an album: its number, not its cover
    property bool plain: false          // in the queue: no heart
    readonly property bool now: win.song !== null && win.song.id === song.id && song.id !== ""
    signal tapped()
    height: 68; radius: 16
    color: tap.pressed ? Theme.cardPress : "transparent"
    opacity: song.ok ? 1 : 0.4
    MouseArea { id: tap; anchors.fill: parent; enabled: row.song.ok; onClicked: row.tapped(); onPressAndHold: menu.tapped() }
    Item {
        id: left
        x: 8; width: row.numbered ? 34 : 52; height: 52
        anchors.verticalCenter: parent.verticalCenter
        Cover { anchors.fill: parent; visible: !row.numbered; url: row.numbered ? "" : row.song.cover || "" }
        T { anchors.centerIn: parent; visible: row.numbered && !row.now; text: row.place + 1; color: Theme.fgDim }
        Rectangle { anchors.fill: parent; visible: row.now && !row.numbered; radius: 10; color: "#99000000" }
        Sym { anchors.centerIn: parent; visible: row.now; text: win.wants ? "equalizer" : "pause"; filled: true; color: Theme.accent; font.pixelSize: 26 }
    }
    Column {
        anchors { left: left.right; leftMargin: 14; right: heart.visible ? heart.left : menu.left; rightMargin: 6; verticalCenter: parent.verticalCenter }
        spacing: 4
        T { width: parent.width; text: row.song.name || ""; textFormat: Text.PlainText; font.pixelSize: 16; elide: Text.ElideRight; color: row.now ? Theme.accent : Theme.fg }
        T { width: parent.width; text: [row.song.artists, win.clock(row.song.ms)].filter(x => x).join("  ·  "); textFormat: Text.PlainText; font.pixelSize: 13; elide: Text.ElideRight; color: Theme.fgDim }
    }
    IconButton {
        id: heart
        anchors { right: menu.left; verticalCenter: parent.verticalCenter }
        width: 44; visible: !row.plain && row.song.id !== ""
        icon: "favorite"; filled: on; on: win.saved["song:" + row.song.id] === true
        ink: on ? Theme.accent : Theme.fgFaint
        onTapped: win.save("song", row.song.id, !on, row.song.name)
    }
    IconButton {
        id: menu
        anchors { right: parent.right; verticalCenter: parent.verticalCenter }
        width: 40; icon: "more_vert"; ink: Theme.fgDim; glyph: 22
        onTapped: win.menu(row.song, row.list, row.place)
    }
}
