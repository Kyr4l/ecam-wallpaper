import QtQuick

// A push button.
Rectangle {
    id: root

    property alias text: label.text
    property real unit: 1
    property bool checked: false
    property color ink: Look.white
    signal clicked

    implicitWidth: label.implicitWidth + 28 * unit
    implicitHeight: 48 * unit
    color: mouse.pressed ? Look.dim : mouse.containsMouse ? Look.track : "black"
    border.width: Math.max(1, Math.round((activeFocus ? 3 : 2) * unit))
    border.color: activeFocus || checked ? Look.cyan : enabled ? Look.line : Look.dim
    activeFocusOnTab: true

    Accessible.role: Accessible.Button
    Accessible.name: text
    Accessible.onPressAction: clicked()
    Keys.onReturnPressed: clicked()
    Keys.onEnterPressed: clicked()
    Keys.onSpacePressed: clicked()

    Label {
        id: label
        anchors.centerIn: parent
        size: 18 * root.unit
        color: root.enabled ? root.ink : Look.dim
    }

    MouseArea {
        id: mouse
        anchors.fill: parent
        hoverEnabled: true
        onClicked: root.clicked()
    }
}
