import QtQuick

// An optional picture behind the displays. Nothing is loaded without one.
Loader {
    id: root

    property string picture
    /// The Background setting, and its custom colour.
    property int background
    property color custom

    active: picture !== ""
    sourceComponent: Rectangle {
        color: ["black", "#12181c", root.custom][root.background]

        Image {
            anchors.fill: parent
            source: root.picture
            sourceSize: Qt.size(width, height)
            fillMode: Image.PreserveAspectCrop
            asynchronous: true
            cache: false
        }
    }
}
