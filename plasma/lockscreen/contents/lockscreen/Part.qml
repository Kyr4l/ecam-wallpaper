import QtQuick

// A part of the login that appears after the ones before it.
Item {
    property int order
    /// Milliseconds since the first part began to appear, and how long each takes.
    property real elapsed
    property real takes
    property real rise
    readonly property real progress: Math.max(0, Math.min(1, takes > 0 ? (elapsed - order * 60) / takes : elapsed))

    height: childrenRect.height
    opacity: progress
    transform: Translate {
        y: Math.pow(1 - progress, 3) * rise
    }
}
