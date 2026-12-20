pragma ComponentBehavior: Bound

import QtQuick

// What one monitor shows between the login and the desktop: the self test of an
// Airbus display. ksplashqml sets `stage`, and quits once the desktop is there,
// or Plasma's service ends it after 40 seconds. Each style is a splash screen of
// its own in System Settings.
Rectangle {
    id: root

    enum Style {
        /// A status line below, as on the lower display: a chronometer, the time,
        /// and what is still to come.
        Status,
        /// The memo of what has started, as the take-off memo.
        Memo,
        /// Only the self test.
        Plain
    }

    property int style: Display.Style.Status

    /// How many different parts of Plasma have reported so far. Their names are not
    /// told. The first three come at once, from ksplashqml itself; then come
    /// startplasma and the session manager. The sixth, the desktop, ends it.
    property int stage

    readonly property var memos: [
        { name: "DISPLAY", needs: 3 },
        { name: "SESSION", needs: 5 },
        { name: "DESKTOP", needs: 6 }
    ]
    /// The line that is being waited for.
    readonly property int current: memos.findIndex(memo => stage < memo.needs)
    /// Whether that line is dimmed, as it flashes.
    property bool dimmed: false

    /// When the splash began, which is right after the login.
    readonly property date began: new Date()
    property date now: began

    /// Sizes are those on a screen of 1600 by 900.
    readonly property real unit: height > width ? Math.min(width / 800, height / 1800) : Math.min(width / 1600, height / 900)
    readonly property real ruleWidth: Math.max(1, Math.round(3 * unit))

    function twoDigits(value: int): string {
        return String(value).padStart(2, "0");
    }

    color: "black"

    // Nothing else moves, so the starting desktop has the machine to itself.
    Timer {
        interval: 500
        running: root.style !== Display.Style.Plain && root.current >= 0
        repeat: true
        onTriggered: {
            root.dimmed = !root.dimmed;
            if (root.style === Display.Style.Status) {
                root.now = new Date();
            }
        }
        onRunningChanged: root.dimmed = false
    }

    // Text size and distance are those of the real display.
    Column {
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.verticalCenter: parent.verticalCenter
        anchors.verticalCenterOffset: root.style === Display.Style.Status ? -60 * root.unit : 0
        spacing: 12 * root.unit

        Repeater {
            model: ["SELF TEST IN PROGRESS", "(MAX 40 SECONDS)"]

            Label {
                required property string modelData

                anchors.horizontalCenter: parent.horizontalCenter
                size: 36 * root.unit
                color: Look.green
                text: modelData
            }
        }
    }

    Loader {
        anchors.fill: parent
        sourceComponent: [statusLine, memoList, null][root.style] ?? null
    }

    /// The pending part of a memo line, which flashes while it is waited for.
    component Pending: Label {
        property int index

        size: 24 * root.unit
        color: Look.cyan
        opacity: root.dimmed && index === root.current ? 0.4 : 1
        text: ".......ON"
    }

    Component {
        id: memoList

        Item {
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                y: list.y - 28 * root.unit
                width: 790 * root.unit
                height: root.ruleWidth
                color: Look.line
            }

            // As in the take-off memo: cyan is still to come, and what is done is green.
            Row {
                id: list

                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 70 * root.unit
                spacing: 20 * root.unit

                Label {
                    size: 24 * root.unit
                    color: Look.green
                    font.underline: true
                    text: "START"
                }

                Column {
                    spacing: 8 * root.unit

                    Repeater {
                        model: root.memos

                        Row {
                            id: line

                            required property var modelData
                            required property int index
                            readonly property bool done: root.stage >= modelData.needs

                            Label {
                                size: 24 * root.unit
                                color: Look.green
                                text: line.modelData.name
                            }

                            Label {
                                size: 24 * root.unit
                                color: Look.green
                                visible: line.done
                                text: " ON"
                            }

                            Pending {
                                index: line.index
                                visible: !line.done
                            }
                        }
                    }
                }
            }
        }
    }

    // As the bottom of the lower display: three boxes below a rule.
    Component {
        id: statusLine

        Item {
            id: strip

            readonly property real margin: 40 * root.unit
            readonly property real edge: height - 120 * root.unit
            readonly property real third: (width - 2 * margin) / 3
            readonly property int elapsed: Math.max(0, Math.floor((root.now - root.began) / 1000))

            Rectangle {
                x: strip.margin
                y: strip.edge
                width: strip.width - 2 * strip.margin
                height: root.ruleWidth
                color: Look.line
            }

            Repeater {
                model: 2

                Rectangle {
                    required property int index

                    x: strip.margin + (index + 1) * strip.third
                    y: strip.edge
                    width: root.ruleWidth
                    height: strip.height - strip.edge
                    color: Look.line
                }
            }

            /// The room below the rule, for the boxes to be centred in.
            Item {
                id: band
                y: strip.edge + root.ruleWidth
                width: strip.width
                height: strip.height - y
            }

            Column {
                x: strip.margin + 20 * root.unit
                anchors.verticalCenter: band.verticalCenter
                spacing: 6 * root.unit

                Row {
                    spacing: 14 * root.unit

                    Label {
                        size: 24 * root.unit
                        text: "CHR"
                    }

                    Label {
                        size: 24 * root.unit
                        color: Look.green
                        text: root.twoDigits(Math.floor(strip.elapsed / 60)) + ":" + root.twoDigits(strip.elapsed % 60)
                    }
                }

                Label {
                    size: 18 * root.unit
                    color: Look.cyan
                    text: "SINCE LOGIN"
                }
            }

            // The time as on the real display, "20 H 38".
            Row {
                x: strip.margin + 1.5 * strip.third - width / 2
                anchors.verticalCenter: band.verticalCenter
                spacing: 10 * root.unit

                Label {
                    id: hours
                    size: 32 * root.unit
                    color: Look.green
                    text: root.twoDigits(root.now.getHours())
                }

                Label {
                    anchors.baseline: hours.baseline
                    size: 22 * root.unit
                    color: Look.cyan
                    text: "H"
                }

                Label {
                    size: 32 * root.unit
                    color: Look.green
                    text: root.twoDigits(root.now.getMinutes())
                }
            }

            Row {
                x: strip.width - strip.margin - 20 * root.unit - width
                anchors.verticalCenter: band.verticalCenter
                visible: root.current >= 0

                Label {
                    size: 24 * root.unit
                    color: Look.green
                    text: root.memos[Math.max(0, root.current)].name
                }

                Pending {
                    index: root.current
                }
            }
        }
    }
}
