// The words, following the song when they carry times.
import QtQuick
import QtQuick.Controls.Basic
import LemonUi

Item {
    id: root
    property bool active: false
    property var words: null
    property string of: ""
    readonly property int line: {
        if (!words || !words.synced) return -1
        let n = -1
        for (let i = 0; i < words.lines.length && words.lines[i].t <= win.at + 250; i++) n = i
        return n
    }
    function look() {
        if (!active || !win.song || of === win.songId) return
        const id = win.songId
        of = id; words = null
        win.ask("lyrics", "", r => { if (id !== win.songId) return; if (r.error || r.id !== id) { of = ""; words = { lines: [], error: r.error || "" } } else words = r })
    }
    onActiveChanged: look()
    Connections { target: win; function onSongIdChanged() { root.look() } }
    ListView {
        id: list
        anchors.fill: parent
        clip: true
        model: root.words ? root.words.lines : []
        currentIndex: root.line
        highlightRangeMode: root.words && root.words.synced && !held.running ? ListView.StrictlyEnforceRange : ListView.NoHighlightRange
        preferredHighlightBegin: height * 0.35; preferredHighlightEnd: height * 0.35 + 60
        highlightMoveDuration: 420
        topMargin: 20; bottomMargin: 80
        onMovementStarted: held.restart()
        onMovementEnded: held.restart()
        Timer { id: held; interval: 3500 }      // a finger looks around: wait
        delegate: T {
            id: l
            required property var modelData
            required property int index
            readonly property bool now: index === root.line
            x: 6; width: list.width - 12
            topPadding: 9; bottomPadding: 9
            text: modelData.text || (root.words.synced ? "♪" : " ")
            textFormat: Text.PlainText; wrapMode: Text.Wrap
            font.pixelSize: root.words.synced ? 25 : 18; font.weight: root.words.synced ? Font.Bold : Font.Normal
            color: !root.words.synced || now ? Theme.fg : "#59ffffff"
            Behavior on color { ColorAnimation { duration: 250 } }
            MouseArea { anchors.fill: parent; enabled: root.words.synced; onClicked: { held.stop(); win.jumpTo(l.modelData.t); Lemon.order("seek", String(l.modelData.t), "") } }
        }
    }
    BusyIndicator { anchors.centerIn: parent; running: root.active && root.words === null && win.song !== null; palette.dark: Theme.accent }
    T { anchors.centerIn: parent; color: Theme.fgDim; visible: root.words !== null && root.words.lines.length === 0; text: root.words && root.words.error || "Sin letra" }
}
