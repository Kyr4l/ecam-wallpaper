import QtQuick
import org.kde.plasma.private.mpris as Mpris

// What is playing, and the keys for it. Plasma picks the player. This is a file of
// its own, so that a problem in here leaves the login alone.
Item {
    id: root

    property real unit: 1
    /// A key was used, so someone is there.
    signal used

    height: players.count > 0 ? 72 * unit : 0

    Repeater {
        id: players
        model: Mpris.MultiplexerModel {}

        Item {
            id: player

            required property var model
            readonly property bool playing: model.playbackStatus === Mpris.PlaybackStatus.Playing

            anchors.fill: parent

            Rectangle {
                width: parent.width
                height: Math.max(1, 2 * root.unit)
                color: Look.line
            }

            Image {
                id: cover
                y: 20 * root.unit
                width: visible ? 52 * root.unit : 0
                height: 52 * root.unit
                visible: status === Image.Ready
                asynchronous: true
                fillMode: Image.PreserveAspectCrop
                source: player.model.artUrl ?? ""
                sourceSize: Qt.size(128, 128)
            }

            Column {
                anchors.left: cover.right
                anchors.leftMargin: cover.visible ? 14 * root.unit : 0
                anchors.right: keys.left
                anchors.rightMargin: 14 * root.unit
                anchors.verticalCenter: cover.verticalCenter
                spacing: 4 * root.unit

                Label {
                    width: parent.width
                    elide: Text.ElideRight
                    maximumLineCount: 1
                    size: 18 * root.unit
                    color: Look.green
                    text: (player.model.track || "NO TITLE").toUpperCase()
                }

                Label {
                    width: parent.width
                    elide: Text.ElideRight
                    maximumLineCount: 1
                    size: 15 * root.unit
                    color: Look.cyan
                    text: (player.model.artist || player.model.identity || "").toUpperCase()
                }
            }

            Row {
                id: keys
                anchors.right: parent.right
                anchors.verticalCenter: cover.verticalCenter
                spacing: 10 * root.unit

                Key {
                    unit: root.unit
                    visible: player.model.canGoPrevious || player.model.canGoNext
                    enabled: player.model.canControl && player.model.canGoPrevious
                    text: "PREV"
                    onClicked: {
                        root.used();
                        player.model.container.Previous();
                    }
                }

                Key {
                    unit: root.unit
                    enabled: player.model.canControl
                    text: player.playing ? "PAUSE" : "PLAY"
                    onClicked: {
                        root.used();
                        player.model.container.PlayPause();
                    }
                }

                Key {
                    unit: root.unit
                    visible: player.model.canGoPrevious || player.model.canGoNext
                    enabled: player.model.canControl && player.model.canGoNext
                    text: "NEXT"
                    onClicked: {
                        root.used();
                        player.model.container.Next();
                    }
                }
            }
        }
    }
}
