import QtQuick

// Something to type into.
Rectangle {
    id: root

    property real unit: 1
    property alias text: input.text
    property alias input: input
    property string hint
    /// Whether the login is in view.
    property bool awake
    signal accepted
    signal edited
    /// Tab would walk on to buttons that are not there yet.
    signal wanted

    color: "black"
    border.color: input.activeFocus ? Look.cyan : Look.dim
    border.width: Math.max(1, 2 * unit)

    Label {
        anchors.fill: input
        verticalAlignment: Text.AlignVCenter
        visible: !input.text
        size: 18 * root.unit
        color: Look.dim
        text: root.hint
    }

    TextInput {
        id: input
        anchors.fill: parent
        anchors.margins: 9 * root.unit
        verticalAlignment: TextInput.AlignVCenter
        clip: true
        activeFocusOnTab: true
        cursorVisible: activeFocus && root.awake
        color: Look.green
        selectionColor: Look.dim
        font.family: Look.font
        font.pixelSize: 22 * root.unit
        onAccepted: root.accepted()
        onTextEdited: root.edited()
        Keys.onTabPressed: event => {
            event.accepted = !root.awake;
            root.wanted();
        }
        Keys.onBacktabPressed: event => {
            event.accepted = !root.awake;
            root.wanted();
        }
    }
}
