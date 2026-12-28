// A picture from the service's cache, cropped to a rounded square (or a circle).
import QtQuick
import QtQuick.Effects
import LemonUi

Item {
    id: root
    property string url: ""
    property bool large: false
    property real radius: 10
    property string glyph: "music_note"
    property string file: ""
    function look() { file = Lemon.cover(url, large) }
    onUrlChanged: look()
    Component.onCompleted: look()
    Connections {
        target: Lemon
        enabled: root.file === "" && root.url !== ""
        function onCovered(url) { if (url === root.url) root.look() }
    }
    Rectangle { anchors.fill: parent; radius: root.radius; color: Theme.card; visible: img.status !== Image.Ready }
    Sym { anchors.centerIn: parent; visible: img.status !== Image.Ready; text: root.glyph; color: Theme.fgFaint; font.pixelSize: root.width * 0.42 }
    Image {
        id: img
        anchors.fill: parent
        source: root.file
        // the screen draws two pixels for each of ours
        sourceSize: Qt.size(Math.min(900, Math.ceil(root.width) * 2), 0)
        fillMode: Image.PreserveAspectCrop
        asynchronous: true
        visible: false
        layer.enabled: true
    }
    Rectangle { id: shape; anchors.fill: parent; radius: root.radius; visible: false; layer.enabled: true }
    MultiEffect {
        anchors.fill: parent
        source: img
        visible: img.status === Image.Ready
        maskEnabled: true; maskSource: shape
        maskThresholdMin: 0.5; maskSpreadAtMin: 1
    }
}
