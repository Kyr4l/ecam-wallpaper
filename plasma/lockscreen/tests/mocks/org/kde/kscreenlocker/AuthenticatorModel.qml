pragma Singleton
import QtQuick

ListModel {
    ListElement {
        type: 0
        iconName: ""
        passwordField: true
        expectingPrompt: true
        showPrompt: false
        functional: true
        tooltip: "Password"
    }
}
