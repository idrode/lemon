// The song's progress, which a finger can drag.
import QtQuick
import LemonUi

Item {
    id: root
    height: 44
    property real frac: 0
    readonly property real shown: drag.pressed ? frac : win.ms > 0 ? Math.min(1, win.at / win.ms) : 0
    Rectangle {
        id: track
        anchors { left: parent.left; right: parent.right } y: 10
        height: 5; radius: 3; color: "#33ffffff"
        Rectangle { width: parent.width * root.shown; height: parent.height; radius: 3; color: Theme.accent }
        Rectangle {
            x: parent.width * root.shown - width / 2; anchors.verticalCenter: parent.verticalCenter
            width: drag.pressed ? 20 : 13; height: width; radius: width / 2; color: Theme.fg
            Behavior on width { NumberAnimation { duration: 120 } }
        }
    }
    T { y: 24; text: win.clock(drag.pressed ? root.frac * win.ms : win.at) || "0:00"; font.pixelSize: 12; color: Theme.fgDim }
    T { y: 24; anchors.right: parent.right; text: win.clock(win.ms); font.pixelSize: 12; color: Theme.fgDim }
    MouseArea {
        id: drag
        anchors { fill: parent; topMargin: -8; leftMargin: -8; rightMargin: -8 }
        preventStealing: true
        enabled: win.ms > 0
        function at(x) { return Math.max(0, Math.min(1, (x - 8) / root.width)) }
        onPressed: e => root.frac = at(e.x)
        onPositionChanged: e => root.frac = at(e.x)
        onReleased: { const to = Math.round(root.frac * win.ms); win.jumpTo(to); Lemon.order("seek", String(to), "") }
    }
}
