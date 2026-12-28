// A round button with an icon.
import QtQuick
import LemonUi

Rectangle {
    id: root
    property string icon: ""
    property bool filled: false
    property bool on: false
    property color ink: on ? Theme.accent : Theme.fg
    property color back: "transparent"
    property real glyph: width * 0.55
    signal tapped()
    width: 48; height: 48; radius: width / 2
    color: tap.pressed ? Qt.lighter(back.a > 0 ? back : Theme.card, 1.2) : back
    opacity: enabled ? 1 : 0.3
    scale: tap.pressed ? 0.92 : 1
    Behavior on scale { NumberAnimation { duration: 110 } }
    Sym { anchors.centerIn: parent; text: root.icon; filled: root.filled; color: root.ink; font.pixelSize: root.glyph }
    MouseArea { id: tap; anchors.fill: parent; onClicked: root.tapped() }
}
