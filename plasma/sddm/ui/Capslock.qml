import QtQuick
import org.kde.plasma.private.keyboardindicator as KeyboardIndicator

// SDDM itself knows this key's state only on X11.
KeyboardIndicator.KeyState {
    key: Qt.Key_CapsLock
}
