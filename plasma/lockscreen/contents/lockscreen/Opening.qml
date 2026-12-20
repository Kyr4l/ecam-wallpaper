import QtQuick

// The way from the clock to the login and back. Also used by the login screen.
Item {
    id: root

    /// 0 the clock glides up, 1 only a clock at first, 2 a hard page change.
    property int style
    /// How long the clock is to move, in milliseconds.
    property real duration
    /// Whether animations are off everywhere.
    property bool still: false

    /// How far the clock has moved up, from 0 to 1.
    property real arrived: 0
    /// How far the login has appeared: milliseconds since its first part began.
    property real shown: 0
    /// Whether the display pretends to test itself, as a real one does.
    property bool testing: false

    /// How long it does move.
    readonly property real speed: style === 2 || still ? 0 : Math.max(0, Math.min(5000, duration))
    readonly property real partTakes: speed * 0.6
    readonly property real allShown: speed > 0 ? partTakes + 180 : 1

    function open() {
        closing.stop();
        if (speed > 0) {
            opening.restart();
        } else {
            arrived = 1;
            shown = allShown;
            if (style === 2 && !still) {
                testing = true;
                test.restart();
            }
        }
    }

    function close() {
        opening.stop();
        testing = false;
        if (speed > 0) {
            closing.restart();
        } else {
            arrived = 0;
            shown = 0;
        }
    }

    // The text passes the rule and the fields, so those wait until it is through,
    // and are gone before it comes back.
    ParallelAnimation {
        id: opening

        NumberAnimation {
            target: root
            property: "arrived"
            to: 1
            duration: root.speed
            easing.type: Easing.BezierSpline
            easing.bezierCurve: [0.3, 0, 0.1, 1, 1, 1]
        }
        SequentialAnimation {
            PauseAnimation {
                duration: root.speed * 0.6
            }
            NumberAnimation {
                target: root
                property: "shown"
                to: root.allShown
                duration: root.allShown
            }
        }
    }

    ParallelAnimation {
        id: closing

        NumberAnimation {
            target: root
            property: "shown"
            to: 0
            duration: root.speed * 0.25
        }
        SequentialAnimation {
            PauseAnimation {
                duration: root.speed * 0.2
            }
            NumberAnimation {
                target: root
                property: "arrived"
                to: 0
                duration: root.speed
                easing.type: Easing.BezierSpline
                easing.bezierCurve: [0.3, 0, 0.1, 1, 1, 1]
            }
        }
    }

    Timer {
        id: test
        interval: 650
        onTriggered: root.testing = false
    }
}
