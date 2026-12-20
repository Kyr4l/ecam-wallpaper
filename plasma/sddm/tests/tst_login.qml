import QtQuick
import QtTest
import "../../../build/sddm/ui"

// Runs the login screen against a made-up SDDM; see the README.
Item {
    id: world

    // What SDDM's greeter provides.
    property QtObject sddm: QtObject {
        property string hostName: "cockpit"
        property bool canPowerOff: true
        property bool canReboot: true
        property bool canSuspend: true
        property bool canHibernate: false
        property var calls: []
        signal loginFailed
        signal loginSucceeded
        signal informationMessage(string message)

        function login(user, password, session) {
            calls.push([user, password, session].join("/"));
        }
        function powerOff() {
            calls.push("powerOff");
        }
        function reboot() {
            calls.push("reboot");
        }
        function suspend() {
            calls.push("suspend");
        }
    }
    property QtObject keyboard: QtObject {
        property bool capsLock: false
        property int currentLayout: 0
        property var layouts: [{ longName: "French" }, { longName: "English (US)" }]
    }
    property var config
    property ListModel userModel: ListModel {
        property int lastIndex: 0
        property string lastUser: "pilot"
        property int disableAvatarsThreshold: 7
        property bool containsAllUsers: true
    }
    property ListModel sessionModel: ListModel {
        property int lastIndex: 0
    }

    width: 1600
    height: 900

    Loader {
        id: loader
        anchors.fill: parent
        active: false
        source: "../../../build/sddm/ui/Main.qml"
    }

    TestCase {
        name: "Login"
        when: windowShown

        property var login

        function init() {
            sddm.calls = [];
            keyboard.capsLock = false;
            keyboard.currentLayout = 0;
            userModel.containsAllUsers = true;
            userModel.lastIndex = 0;
            userModel.lastUser = "pilot";
            people([["pilot", "Pilot Flying", true]]);
            sessionModel.clear();
            sessionModel.append({ name: "Plasma (Wayland)" });
            start({});
        }

        function people(list) {
            userModel.clear();
            for (const [name, realName, needsPassword] of list) {
                userModel.append({ name, realName, needsPassword, icon: "file:///usr/share/sddm/faces/.face.icon" });
            }
        }

        function start(settings) {
            loader.active = false;
            const all = Object.assign({ Gauges: "false", LockStyle: "0", LockSpeed: "60", Theme: "0", background: "" }, settings);
            config = Object.assign({ keys: () => Object.keys(all) }, all);
            loader.active = true;
            login = loader.item;
            verify(login, "the login screen loads");
            tryVerify(() => world.Window.activeFocusItem?.echoMode === TextInput.Password || login.naming, 5000, "the password field has the focus");
        }

        function cleanup() {
            loader.active = false;
        }

        function find(item, text) {
            for (const child of item.children) {
                const found = child.text === text && child.clicked && child.visible ? child : find(child, text);
                if (found) {
                    return found;
                }
            }
            return null;
        }

        function shows(text) {
            const look = item => item.visible && item.opacity > 0 && (String(item.text ?? "").includes(text) || Array.from(item.children).some(look));
            return look(login);
        }

        function type(text) {
            for (const c of text) {
                keyClick(c);
            }
        }

        function press(text) {
            const key = find(login, text);
            verify(key, text + " exists");
            if (isPolishScheduled(key.parent)) {
                // Keys that have just appeared are not in their place yet.
                waitForItemPolished(key.parent);
            }
            mouseClick(key);
        }

        function open() {
            login.wake();
            settled();
        }

        function settled() {
            tryCompare(login, "arrived", 1);
            tryCompare(login, "shown", login.allShown);
        }

        function test_first_key_is_kept() {
            verify(!login.awake);
            type("secret");
            verify(login.awake);
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/secret/0"]);
            settled();
            verify(shows("CHECKING"));
            // Not twice.
            keyClick(Qt.Key_Return);
            compare(sddm.calls.length, 1);
            sddm.loginSucceeded();
            verify(shows("STARTING SESSION"));
            keyClick(Qt.Key_Return);
            compare(sddm.calls.length, 1);
        }

        function test_return_alone_only_wakes() {
            keyClick(Qt.Key_Return);
            verify(login.awake);
            compare(sddm.calls, []);
        }

        function test_wrong_password_can_be_tried_again() {
            type("wrong");
            keyClick(Qt.Key_Return);
            sddm.loginFailed();
            settled();
            verify(shows("LOGIN FAILED"));
            type("right");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/wrong/0", "pilot/right/0"]);
        }

        function test_failure_of_another_screen_is_not_ours() {
            type("half");
            settled();
            sddm.loginFailed();
            verify(!shows("LOGIN FAILED"));
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/half/0"]);
        }

        function test_messages_are_shown() {
            type("a");
            keyClick(Qt.Key_Return);
            settled();
            sddm.informationMessage("Password has expired");
            verify(shows("PASSWORD HAS EXPIRED"));
        }

        function test_escape_forgets_and_returns_to_the_clock() {
            type("secret");
            keyClick(Qt.Key_Escape);
            verify(!login.awake);
            tryCompare(login, "arrived", 0);
            type("x");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/x/0"]);
        }

        function test_one_user_needs_no_list() {
            open();
            verify(shows("PILOT FLYING") && !find(login, "PILOT FLYING"));
            verify(!shows("SESSION "));
        }

        function test_users_can_be_chosen() {
            people([["pilot", "Pilot Flying", true], ["second", "", true], ["guest", "Guest", false]]);
            userModel.lastIndex = 1;
            start({});
            open();
            type("a");
            press("PILOT FLYING");
            type("b");
            keyClick(Qt.Key_Return);
            sddm.loginFailed();
            press("SECOND");
            type("c");
            keyClick(Qt.Key_Return);
            sddm.loginFailed();
            press("GUEST");
            verify(shows("NO PASSWORD NEEDED") && !find(login, "SHOW"));
            press("LOG IN");
            compare(sddm.calls, ["pilot/b/0", "second/c/0", "guest//0"]);
        }

        function test_last_user_comes_first() {
            people([["pilot", "", true], ["second", "", true]]);
            userModel.lastIndex = 1;
            start({});
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["second/a/0"]);
        }

        function test_other_user_types_the_name() {
            open();
            press("OTHER USER");
            type("root");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, []);
            type("pw");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["root/pw/0"]);
            sddm.loginFailed();
            press("OTHER USER");
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls[1], "pilot/a/0");
        }

        function test_without_a_list_the_last_name_is_there() {
            userModel.containsAllUsers = false;
            start({});
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/a/0"]);
            verify(!find(login, "OTHER USER"));
        }

        function test_without_users_the_first_key_is_kept() {
            userModel.clear();
            userModel.lastUser = "";
            start({});
            type("me");
            keyClick(Qt.Key_Return);
            type("pw");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["me/pw/0"]);
        }

        function test_sessions_take_turns() {
            sessionModel.append({ name: "Plasma (X11)" });
            start({});
            open();
            press("SESSION PLASMA (WAYLAND)");
            verify(find(login, "SESSION PLASMA (X11)"));
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/a/1"]);
        }

        function test_layouts_take_turns() {
            open();
            press("KEYS FRENCH");
            compare(keyboard.currentLayout, 1);
            press("KEYS ENGLISH (US)");
            compare(keyboard.currentLayout, 0);
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/a/0"]);
        }

        function test_caps_lock_is_told() {
            open();
            verify(!shows("CAPS LOCK ON"));
            keyboard.capsLock = true;
            verify(shows("CAPS LOCK ON"));
        }

        function test_power_asks_first() {
            open();
            verify(!find(login, "HIBERNATE"));
            press("SHUT DOWN");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, []);
            press("RESTART");
            press("CONFIRM");
            compare(sddm.calls, ["reboot"]);
            verify(shows("RESTARTING"));
            // It is too late to log in now.
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["reboot"]);
        }

        function test_sleep_returns_to_the_clock() {
            type("half");
            settled();
            press("SLEEP");
            compare(sddm.calls, ["suspend"]);
            verify(!login.awake);
        }

        function test_hidden_buttons_cannot_be_reached() {
            keyClick(Qt.Key_Tab);
            verify(login.awake);
            login.sleep();
            tryCompare(login, "arrived", 0);
            mouseClick(find(login, "SHUT DOWN"));
            verify(login.awake);
            compare(login.confirming, "");
        }

        function test_page_change_is_hard() {
            start({ LockStyle: "2" });
            login.wake();
            compare(login.arrived, 1);
            verify(login.testing);
            tryCompare(login, "testing", false);
        }

        function test_settings_are_passed_on() {
            // SDDM makes a list of what has commas.
            start({ Theme: "4", ColorText: "#102030", ColorLines: "#010203", ColorNormal: "#a0b0c0", ColorUnits: "#0a0b0c", ColorCaution: "#ffee00", HiddenDisks: ["root", "data"] });
            compare(login.settings.HiddenDisks, "root,data");
            compare(login.settings.Displays, 1);
            compare(String(Look.white), "#102030");
            compare(String(Look.amber), "#ffee00");
        }

        function test_nonsense_settings_do_no_harm() {
            start({ LockStyle: "up", LockSpeed: "", Theme: "99", ClockSeconds: "perhaps" });
            type("a");
            keyClick(Qt.Key_Return);
            compare(sddm.calls, ["pilot/a/0"]);
        }

        function test_gauges_are_left_out_in_software() {
            // As this test draws, too.
            start({ Gauges: "true" });
            tryCompare(login, "gauged", false);
        }
    }
}
