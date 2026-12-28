// What comes next. The handle on the left moves a song.
import QtQuick
import LemonUi

Item {
    id: root
    readonly property var q: win.queue
    property int lifted: -1
    property int target: -1
    ListView {
        id: list
        anchors.fill: parent
        clip: true
        interactive: root.lifted < 0
        model: root.q.next
        bottomMargin: 60
        header: Item {
            width: list.width; height: 58
            T { x: 8; anchors.verticalCenter: parent.verticalCenter; text: "A continuación"; font.pixelSize: 19; font.weight: Font.Bold }
            Row {
                anchors { right: parent.right; rightMargin: 4; verticalCenter: parent.verticalCenter }
                spacing: 8
                Chip { text: "Parecidas"; icon: "radio"; on: win.st.radio === true; onTapped: Lemon.order("radio", on ? "0" : "1", "") }
                Chip { visible: list.count > 0; text: "Vaciar"; onTapped: Lemon.order("clear", "", "") }
            }
        }
        delegate: Item {
            id: cell
            required property var modelData
            required property int index
            readonly property bool up: root.lifted === index
            // the others make room
            readonly property int shift: root.lifted < 0 || up ? 0 : index > root.lifted && index <= root.target ? -1 : index < root.lifted && index >= root.target ? 1 : 0
            width: list.width; height: 68; z: up ? 2 : 1
            Item {
                id: body
                width: parent.width; height: parent.height
                y: cell.up ? grip.pull : cell.shift * 68
                Behavior on y { enabled: root.lifted >= 0 && !cell.up; NumberAnimation { duration: 160 } }
                Rectangle { anchors.fill: parent; radius: 16; color: Theme.cardPress; visible: cell.up }
                SongRow {
                    x: 34; width: parent.width - 34; plain: true
                    song: cell.modelData; list: "queue"; place: root.q.past.length + (root.q.now ? 1 : 0) + cell.index
                    onTapped: Lemon.order("jump", String(cell.index + 1), "")
                }
                MouseArea {
                    id: grip
                    property real from: 0
                    property real pull: 0
                    width: 44; height: parent.height
                    preventStealing: true
                    onPressed: e => { from = mapToItem(cell, 0, e.y).y; pull = 0; root.target = cell.index; root.lifted = cell.index }
                    onPositionChanged: e => { pull = mapToItem(cell, 0, e.y).y - from; root.target = Math.max(0, Math.min(list.count - 1, cell.index + Math.round(pull / 68))) }
                    onReleased: { const a = cell.index, b = root.target; root.lifted = -1; pull = 0; if (a !== b) { win.moveNext(a, b); Lemon.order("move", String(a + 1), String(b + 1)) } }
                    onCanceled: { root.lifted = -1; pull = 0 }
                    Sym { anchors.centerIn: parent; text: "drag_indicator"; color: Theme.fgFaint; font.pixelSize: 22 }
                }
            }
        }
        T { visible: list.count === 0; anchors.centerIn: parent; color: Theme.fgDim; text: "No hay nada en la cola" }
    }
}
