// The song on the whole screen; its other faces are the words and the queue.
import QtQuick
import QtQuick.Effects
import LemonUi

Rectangle {
    id: page
    property string face: "cover"
    readonly property bool wide: win.wide
    readonly property bool open: win.playerOpen
    readonly property bool kept: win.saved["song:" + win.songId] === true
    color: Theme.bg
    y: open ? pull.off : parent.height
    visible: y < parent.height - 1
    Behavior on y { enabled: !pull.active; NumberAnimation { duration: 320; easing.type: Easing.OutCubic } }
    onOpenChanged: if (open) face = "cover"
    MouseArea { anchors.fill: parent }          // nothing below takes the finger

    // the cover's colours, dim, behind everything
    Image { id: tint; anchors.fill: parent; source: art.file; sourceSize: Qt.size(64, 0); fillMode: Image.PreserveAspectCrop; asynchronous: true; visible: false; layer.enabled: true }
    MultiEffect {
        anchors.fill: parent; source: tint; visible: tint.status === Image.Ready
        blurEnabled: true; blur: 1; blurMax: 64; blurMultiplier: 2; opacity: 0.32; saturation: 0.2
    }

    // pull down on the top (or the cover) closes it
    DragHandler {
        id: pull
        target: null
        xAxis.enabled: false
        enabled: page.face === "cover"
        readonly property real off: active ? Math.max(0, activeTranslation.y) : 0
        property real last: 0
        onActiveTranslationChanged: if (active) last = activeTranslation.y
        onActiveChanged: if (active) last = 0; else if (last > 120) win.playerOpen = false
    }
    IconButton { x: 10; y: 10; z: 3; icon: "keyboard_arrow_down"; glyph: 34; onTapped: win.playerOpen = false }
    IconButton { anchors { right: parent.right; rightMargin: 10 } y: 10; z: 3; icon: "more_vert"; onTapped: if (win.song) win.menu(win.song, "queue", win.queue.past.length) }

    Item {
        id: stage
        x: page.wide ? 60 : 24; y: page.wide ? 20 : 74
        width: page.wide ? page.width * 0.5 - 70 : page.width - 48
        height: page.wide ? page.height - 40 : page.height - y - panel.height - 34
        Cover {
            id: art
            width: Math.min(parent.width, parent.height - 10, 490); height: width
            anchors.centerIn: parent
            large: true; radius: 30; url: win.song ? win.song.cover : ""
            opacity: page.face === "cover" ? 1 : 0; visible: opacity > 0
            scale: win.wants ? 1 : 0.92
            Behavior on scale { NumberAnimation { duration: 350; easing.type: Easing.OutBack } }
            Behavior on opacity { NumberAnimation { duration: 180 } }
        }
        Lyrics { anchors.fill: parent; active: page.open && page.face === "lyrics"; visible: page.face === "lyrics" }
        Queue { anchors.fill: parent; visible: page.face === "queue" }
    }
    Column {
        id: panel
        x: page.wide ? page.width * 0.5 + 20 : 28
        width: page.wide ? page.width * 0.5 - 90 : page.width - 56
        y: page.wide ? (page.height - height) / 2 : page.height - height - 26
        spacing: page.wide ? 6 : 14
        Item {
            width: parent.width; height: 62
            Column {
                anchors { left: parent.left; right: heart.left; rightMargin: 10; verticalCenter: parent.verticalCenter }
                spacing: 5
                T { width: parent.width; text: win.song ? win.song.name : ""; textFormat: Text.PlainText; font.pixelSize: 24; font.weight: Font.Bold; elide: Text.ElideRight }
                T {
                    width: parent.width; text: win.song ? win.song.artists : ""; textFormat: Text.PlainText; font.pixelSize: 16; color: Theme.fgDim; elide: Text.ElideRight
                    MouseArea { anchors.fill: parent; anchors.margins: -6; enabled: win.song !== null && !!win.song.artistId; onClicked: win.open("artist", win.song.artistId) }
                }
            }
            IconButton { id: heart; anchors { right: parent.right; verticalCenter: parent.verticalCenter } icon: "favorite"; filled: page.kept; on: page.kept; glyph: 30; onTapped: win.save("song", win.songId, !page.kept, win.song.name) }
        }
        Seek { width: parent.width }
        Item {
            width: parent.width; height: 84
            Row {
                anchors.centerIn: parent
                spacing: Math.max(6, (panel.width - 340) / 4)
                IconButton { anchors.verticalCenter: parent.verticalCenter; icon: "shuffle"; on: win.st.shuffle === true; onTapped: Lemon.order("shuffle", on ? "0" : "1", "") }
                IconButton { anchors.verticalCenter: parent.verticalCenter; width: 60; height: 60; icon: "skip_previous"; filled: true; glyph: 44; onTapped: Lemon.order("previous", "", "") }
                IconButton {
                    width: 80; height: 80; back: Theme.accent; ink: Theme.accentInk; filled: true; glyph: 46; icon: win.wants ? "pause" : "play_arrow"; onTapped: win.toggle()
                    // fetching the song
                    Rectangle {
                        anchors { fill: parent; margins: -6 } radius: width / 2; color: "transparent"; border { width: 3; color: Theme.accent }
                        visible: win.wants && win.st.mode === "loading"
                        SequentialAnimation on opacity { running: parent.visible === true; loops: Animation.Infinite; NumberAnimation { from: 0.1; to: 0.8; duration: 500 } NumberAnimation { from: 0.8; to: 0.1; duration: 500 } }
                    }
                }
                IconButton { anchors.verticalCenter: parent.verticalCenter; width: 60; height: 60; icon: "skip_next"; filled: true; glyph: 44; enabled: win.st.next === true; onTapped: Lemon.order("next", "", "") }
                IconButton { anchors.verticalCenter: parent.verticalCenter; icon: win.st.repeat === "one" ? "repeat_one" : "repeat"; on: win.st.repeat !== "off"; onTapped: Lemon.order("repeat", win.st.repeat === "off" ? "all" : win.st.repeat === "all" ? "one" : "off", "") }
            }
        }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter
            spacing: 10
            Chip { text: "Letra"; icon: "lyrics"; on: page.face === "lyrics"; onTapped: page.face = on ? "cover" : "lyrics" }
            Chip { text: "Cola"; icon: "queue_music"; on: page.face === "queue"; onTapped: page.face = on ? "cover" : "queue" }
            // off, 15, 30, 60 minutes, the end of the song
            Chip {
                readonly property int mins: win.st.sleep || 0
                text: mins === 0 ? "Dormir" : mins < 0 ? "Al acabar" : mins + " min"
                icon: "bedtime"; on: mins !== 0
                onTapped: Lemon.order("sleep", String(mins === 0 ? 15 : mins < 0 ? 0 : mins <= 15 ? 30 : mins <= 30 ? 60 : -1), "")
            }
        }
    }
}
