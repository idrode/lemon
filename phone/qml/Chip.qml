// A choice among a few, or a small button.
import QtQuick
import LemonUi

Rectangle {
    id: root
    property string text: ""
    property string icon: ""
    property bool on: false
    property color back: on ? Theme.fg : Theme.card
    property color ink: on ? "#000000" : Theme.fg
    signal tapped()
    width: row.width + 32; height: 40; radius: 20
    color: tap.pressed ? Qt.lighter(back, 1.3) : back
    Row {
        id: row
        anchors.centerIn: parent
        spacing: 7
        Sym { visible: root.icon !== ""; text: root.icon; filled: true; font.pixelSize: 21; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
        T { text: root.text; font.pixelSize: 15; font.weight: Font.Medium; color: root.ink; anchors.verticalCenter: parent.verticalCenter }
    }
    MouseArea { id: tap; anchors.fill: parent; onClicked: root.tapped() }
}
