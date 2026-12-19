pragma Singleton
import QtQuick
import org.kde.plasma.workspace.dbus as DBus

// Follows a restart or shutdown, for the lock screens on all screens. Plasma asks
// the apps to close and waits. After 10 seconds it asks whether to go on, behind
// the lock screen, and after 2 minutes it goes on anyway.
Item {
    id: root

    /// "restart" or "shutdown", or "" if it was not asked for here.
    property string wanted
    property int seconds
    property bool forced: false
    readonly property bool busy: wanted !== "" || service.registered
    readonly property bool stuck: busy && !forced && seconds >= 10
    /// Until Plasma goes on anyway.
    readonly property int remaining: Math.max(0, 120 - seconds)
    /// It is over, and the session is still there.
    signal ended(string message)

    function begin(what: string) {
        wanted = what;
        seconds = 0;
    }

    function end(message: string) {
        wanted = "";
        forced = false;
        ended(message);
    }

    /// Does not wait for any app.
    function force() {
        forced = true;
        DBus.SystemBus.asyncCall({
            service: "org.freedesktop.login1",
            path: "/org/freedesktop/login1",
            iface: "org.freedesktop.login1.Manager",
            member: wanted === "restart" ? "Reboot" : "PowerOff",
            // Not to ask for a password: that would open behind the lock screen.
            arguments: [false],
            signature: "(b)"
        }, () => {}, () => {
            root.forced = false;
            root.refused();
        });
    }
    signal refused

    // There from the request until the session has closed or someone said no.
    DBus.DBusServiceWatcher {
        id: service
        busType: DBus.BusType.Session
        watchedService: "org.kde.Shutdown"
        onRegisteredChanged: {
            root.seconds = 0;
            if (!registered && !root.forced) {
                root.end("CANCELLED, STILL RUNNING");
            }
        }
    }

    Timer {
        interval: 1000
        repeat: true
        running: root.busy
        onTriggered: {
            ++root.seconds;
            if (!service.registered && !root.forced && root.seconds >= 10) {
                root.end("PLASMA DID NOT RESPOND");
            }
        }
    }
}
