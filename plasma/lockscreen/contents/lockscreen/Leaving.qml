import QtQuick

// Where a restart or shutdown has got to. A file of its own, like Media.qml.
Item {
    id: root

    property real unit: 1
    readonly property bool busy: Leave.busy
    readonly property bool restart: Leave.wanted === "restart"
    /// Waits for a second click.
    property bool sure: false
    signal ended(string message)
    signal used

    function begin(what: string) {
        Leave.begin(what);
    }

    implicitHeight: 48 * unit
    visible: busy

    Connections {
        target: Leave

        function onEnded(message) {
            root.ended(message);
        }

        function onRefused() {
            root.ended("REFUSED BY THE SYSTEM");
        }

        function onStuckChanged() {
            root.sure = false;
        }
    }

    Column {
        anchors.verticalCenter: parent.verticalCenter
        spacing: 5 * root.unit

        Label {
            size: 19 * root.unit
            color: Leave.stuck ? Look.amber : Look.white
            text: root.sure ? "UNSAVED WORK IS LOST" : Leave.stuck ? "AN APP HAS NOT CLOSED" : !Leave.wanted ? "SESSION IS CLOSING" : root.restart ? "RESTARTING" : "SHUTTING DOWN"
        }

        Label {
            size: 15 * root.unit
            color: Look.cyan
            text: {
                if (!Leave.stuck) {
                    return Leave.forced ? "NOT WAITING FOR APPS" : "CLOSING APPS";
                }
                const time = Math.floor(Leave.remaining / 60) + ":" + String(Leave.remaining % 60).padStart(2, "0");
                return "UNLOCK TO ANSWER IT" + (Leave.wanted && Leave.remaining > 0 ? ", OR WAIT " + time : "");
            }
        }
    }

    Row {
        anchors.right: parent.right
        spacing: 10 * root.unit
        visible: Leave.stuck && Leave.wanted !== ""

        Key {
            unit: root.unit
            visible: !root.sure
            ink: Look.amber
            text: root.restart ? "RESTART NOW" : "SHUT DOWN NOW"
            onClicked: {
                root.sure = true;
                root.used();
            }
        }

        Key {
            unit: root.unit
            visible: root.sure
            text: "BACK"
            onClicked: {
                root.sure = false;
                root.used();
            }
        }

        Key {
            unit: root.unit
            visible: root.sure
            ink: Look.amber
            text: "FORCE"
            onClicked: {
                root.used();
                Leave.force();
            }
        }
    }
}
