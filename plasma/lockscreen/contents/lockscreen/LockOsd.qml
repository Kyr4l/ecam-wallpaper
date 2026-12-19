import QtQuick

// Shows a change of volume or brightness. The lock screen program looks for this
// object by its name, sets the properties and calls show().
Rectangle {
    id: osd

    property int timeout: 1500
    property var osdValue
    property int osdMaxValue: 100
    property string icon
    property bool showingProgress: false
    property real unit: 1

    function show() {
        visible = true;
        hide.restart();
    }

    readonly property string what: icon.includes("brightness") ? "BRIGHTNESS" : icon.includes("microphone") ? "MIC" : icon.includes("audio") ? "VOLUME" : ""

    objectName: "onScreenDisplay"
    visible: false
    width: Math.max(260 * unit, label.implicitWidth + 32 * unit)
    height: (showingProgress ? 62 : 44) * unit
    color: "black"
    border.color: Look.line
    border.width: Math.max(1, 1.5 * unit)

    Label {
        id: label
        x: 16 * osd.unit
        y: 12 * osd.unit
        size: 16 * osd.unit
        text: osd.showingProgress ? osd.what : String(osd.osdValue ?? "").toUpperCase()
    }

    Label {
        anchors.right: parent.right
        anchors.rightMargin: 16 * osd.unit
        y: label.y
        visible: osd.showingProgress
        size: label.size
        color: Look.green
        text: Math.round(Number(osd.osdValue) || 0) + "%"
    }

    Rectangle {
        x: 16 * osd.unit
        y: 42 * osd.unit
        width: parent.width - 2 * x
        height: 7 * osd.unit
        visible: osd.showingProgress
        color: Look.track

        Rectangle {
            width: parent.width * Math.min(1, Math.max(0, (Number(osd.osdValue) || 0) / Math.max(1, osd.osdMaxValue)))
            height: parent.height
            color: Look.green
        }
    }

    Timer {
        id: hide
        interval: osd.timeout
        onTriggered: osd.visible = false
    }
}
