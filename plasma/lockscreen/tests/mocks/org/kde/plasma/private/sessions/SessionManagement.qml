import QtQuick

// Writes down what it is asked for, and does none of it.
QtObject {
    enum ConfirmationMode {
        Default,
        Skip,
        ForcePrompt
    }
    property bool canSuspend: true
    property bool canHibernate: true
    property bool canSwitchUser: true
    property bool canReboot: true
    property bool canShutdown: true
    signal aboutToSuspend

    function suspend() {
        Calls.list.push("suspend");
    }
    function hibernate() {
        Calls.list.push("hibernate");
    }
    function switchUser() {
        Calls.list.push("switchUser");
    }
    function requestReboot(mode) {
        Calls.list.push("reboot " + mode);
    }
    function requestShutdown(mode) {
        Calls.list.push("shutdown " + mode);
    }
}
