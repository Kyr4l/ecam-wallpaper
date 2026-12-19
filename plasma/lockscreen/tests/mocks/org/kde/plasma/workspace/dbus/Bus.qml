pragma Singleton
import QtQuick

// What a test says is going on.
QtObject {
    property bool closing: false
    property bool refuses: false
    property var calls: []
}
