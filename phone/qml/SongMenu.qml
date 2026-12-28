// What can be done with a song, from the bottom of the screen.
import QtQuick
import LemonUi

Item {
    id: root
    property var song: null
    property string list: ""
    property int place: 0
    property bool shown: false
    readonly property int ahead: list === "queue" ? place - win.queue.past.length : 0
    function open(s, l, p) { song = s; list = l; place = p; shown = true }
    function close() { shown = false }
    readonly property string spot: place + "\t" + (song ? song.id : "")
    readonly property var choices: !song ? [] : [
        { t: "Reproducir a continuación", i: "playlist_play", f: () => { Lemon.order("next-up", list, spot); toast.show("Sonará después") } },
        { t: "Añadir a la cola", i: "queue_music", f: () => { Lemon.order("enqueue", list, spot); toast.show("Añadida a la cola") } },
        ahead > 0 ? { t: "Quitar de la cola", i: "playlist_remove", f: () => Lemon.order("remove", String(ahead), "") } : null,
        { t: "Mezcla de esta canción", i: "radio", f: () => Lemon.order("mix", list, spot) },
        win.saved["song:" + song.id]
            ? { t: "Quitar de la biblioteca", i: "heart_minus", f: () => win.save("song", song.id, false, song.name) }
            : { t: "Guardar en la biblioteca", i: "favorite", f: () => win.save("song", song.id, true, song.name) },
        song.artistId ? { t: "Ver artista", i: "person", f: () => win.open("artist", song.artistId) } : null,
        song.albumId ? { t: "Ver álbum", i: "album", f: () => win.open("album", song.albumId) } : null,
    ].filter(c => c)
    anchors.fill: parent
    visible: sheet.y < height
    Rectangle { anchors.fill: parent; color: "#000000"; opacity: root.shown ? 0.6 : 0; Behavior on opacity { NumberAnimation { duration: 200 } } }
    MouseArea { anchors.fill: parent; enabled: root.shown; onClicked: root.close() }
    Rectangle {
        id: sheet
        anchors.horizontalCenter: parent.horizontalCenter
        width: Math.min(parent.width, 620); height: inner.height + 60
        y: root.shown ? parent.height - height + 30 : parent.height + 1
        Behavior on y { NumberAnimation { duration: 260; easing.type: Easing.OutCubic } }
        radius: 30; color: Theme.card
        MouseArea { anchors.fill: parent }
        Column {
            id: inner
            x: 14; y: 16; width: parent.width - 28
            Item {
                width: parent.width; height: 72
                Cover { id: c; x: 6; width: 52; height: 52; anchors.verticalCenter: parent.verticalCenter; url: root.song ? root.song.cover || "" : "" }
                Column {
                    anchors { left: c.right; leftMargin: 14; right: parent.right; verticalCenter: parent.verticalCenter }
                    spacing: 4
                    T { width: parent.width; text: root.song ? root.song.name : ""; textFormat: Text.PlainText; font.pixelSize: 17; font.weight: Font.Medium; elide: Text.ElideRight }
                    T { width: parent.width; text: root.song ? root.song.artists : ""; textFormat: Text.PlainText; font.pixelSize: 13; color: Theme.fgDim; elide: Text.ElideRight }
                }
            }
            Repeater {
                model: root.choices
                Rectangle {
                    id: it
                    required property var modelData
                    width: inner.width; height: win.wide ? 46 : 56; radius: 16; color: t.pressed ? Theme.cardPress : "transparent"
                    Sym { id: g; x: 14; anchors.verticalCenter: parent.verticalCenter; text: it.modelData.i; color: Theme.fgDim }
                    T { anchors { left: g.right; leftMargin: 20; verticalCenter: parent.verticalCenter } text: it.modelData.t; font.pixelSize: 16 }
                    MouseArea { id: t; anchors.fill: parent; onClicked: { const f = it.modelData.f; root.close(); f() } }
                }
            }
        }
    }
}
