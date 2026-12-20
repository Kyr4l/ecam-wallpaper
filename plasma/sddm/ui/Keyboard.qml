import QtQuick
import QtQuick.VirtualKeyboard

// Qt's virtual keyboard. A file of its own, as it may not be installed. It has to be
// there from the start, though: without one in the window, Qt covers the screen
// with its own as soon as a field has the focus.
InputPanel {
    /// Whether it was asked for.
    property bool wanted: false

    active: wanted && Qt.inputMethod.visible
    visible: active
}
