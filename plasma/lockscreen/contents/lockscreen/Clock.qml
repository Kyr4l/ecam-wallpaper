import QtQuick

// The large time and date, which shrink on their way up. Also used by the login
// screen.
Item {
    id: root

    property real unit: 1
    /// How far it has moved up, from 0 to 1.
    property real arrived
    /// Whether it begins in the middle of the screen, and larger.
    property bool alone
    property date dateTime
    property bool seconds: false
    property bool twelve: false

    function between(from: real, to: real): real {
        return from + (to - from) * arrived;
    }

    Item {
        id: time

        readonly property string minutes: root.twelve ? "h:mm AP" : Qt.locale().timeFormat(Locale.ShortFormat)
        readonly property string format: root.seconds ? minutes.replace("mm", "mm:ss") : minutes
        readonly property var parts: Qt.formatTime(root.dateTime, format).toUpperCase().split(/(:)/)

        width: parent.width
        y: root.between(230, 120) * root.unit
        height: 190 * root.unit
        scale: root.between(root.alone ? 1.2 : 1, 0.42)
        transformOrigin: Item.Top

        Row {
            anchors.centerIn: parent
            scale: Math.min(1, parent.width / width)

            Repeater {
                model: time.parts

                Label {
                    required property string modelData

                    size: 190 * root.unit
                    color: Look.green
                    text: modelData
                    // The font has its colon at the left of the space it takes.
                    transform: Translate {
                        x: modelData === ":" ? 32 * root.unit : 0
                    }
                }
            }
        }
    }

    Label {
        width: parent.width
        y: root.between(root.alone ? 490 : 470, 208) * root.unit
        horizontalAlignment: Text.AlignHCenter
        size: 32 * root.unit
        scale: root.between(1, 0.75)
        transformOrigin: Item.Top
        color: Look.cyan
        // Like everything else here, in English.
        text: root.dateTime.toLocaleDateString(Qt.locale("en_GB"), "ddd dd MMM yyyy").toUpperCase()
    }
}
