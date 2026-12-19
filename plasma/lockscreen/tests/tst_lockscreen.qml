import QtQuick
import QtTest
import org.kde.plasma.private.sessions
import org.kde.plasma.workspace.dbus
import org.kde.plasma.workspace.keyboardlayout as Keyboards
import "../contents/lockscreen"

// Runs the lock screen against a made-up authenticator; see the README.
Item {
    id: world

    // What Plasma's lock screen program provides.
    property QtObject authenticator: QtObject {
        property bool inPasswordDelay: false
        property bool unlocked: false
        property bool hadPrompt: true
        property int authenticatorTypes: 0
        property int authenticator: 0
        property string prompt
        property string promptForSecret
        property string infoMessage
        property string errorMessage
        property bool running: false
        property var answers: []
        signal failed(int kind)
        signal succeeded
        signal noninteractiveError(int kind, var from)

        function startAuthenticating() {
            running = true;
        }
        function stopAuthenticating() {
            running = false;
        }
        function respond(text) {
            answers.push(text);
        }
    }
    property var config: ({ alwaysShowClock: true, hideClockWhenIdle: false, showMediaControls: true })
    property string kscreenlocker_userName: "pilot"
    property string kscreenlocker_userImage: ""
    property Item wallpaper: Item {
        property real lockProgress: -1
        property var configuration: ({})
    }

    width: 1600
    height: 900

    Loader {
        id: loader
        anchors.fill: parent
        active: false
        source: "../contents/lockscreen/LockScreen.qml"
    }

    TestCase {
        name: "LockScreen"
        when: windowShown

        property var lock
        property int exits

        function init() {
            authenticator.inPasswordDelay = false;
            authenticator.hadPrompt = true;
            authenticator.running = false;
            authenticator.answers = [];
            configure(0, 60);
            Calls.list = [];
            Bus.closing = false;
            Bus.refuses = false;
            Bus.calls = [];
            Leave.wanted = "";
            Leave.forced = false;
            loader.active = true;
            lock = loader.item;
            verify(lock, "the lock screen loads");
            exits = 0;
            lock.leave = () => ++exits;
            tryVerify(() => world.Window.activeFocusItem?.echoMode === TextInput.Password, 5000, "the password field has the focus");
        }

        function configure(style, speed) {
            wallpaper.configuration = { LockStyle: style, LockSpeed: speed, Theme: 0, Clock12h: false };
        }

        function cleanup() {
            if (lock) {
                lock.sleep();
            }
            loader.active = false;
        }

        function find(item, text) {
            for (const child of item.children) {
                const found = child.text === text && child.clicked ? child : find(child, text);
                if (found) {
                    return found;
                }
            }
            return null;
        }

        function type(text) {
            for (const c of text) {
                keyClick(c);
            }
        }

        function press(text) {
            const key = find(lock, text);
            verify(key, text + " exists");
            if (isPolishScheduled(key.parent)) {
                // Keys that have just appeared are not in their place yet.
                waitForItemPolished(key.parent);
            }
            mouseClick(key);
        }

        function settled() {
            tryCompare(lock, "arrived", 1);
            tryCompare(lock, "shown", lock.allShown);
        }

        function test_first_key_is_kept() {
            verify(!lock.awake);
            type("secret");
            verify(lock.awake && authenticator.running);
            keyClick(Qt.Key_Return);
            compare(authenticator.answers, ["secret"]);
            authenticator.succeeded();
            compare(exits, 1);
        }

        function test_return_alone_only_wakes() {
            keyClick(Qt.Key_Return);
            verify(lock.awake);
            compare(authenticator.answers.length, 0);
        }

        function test_wrong_password_can_be_tried_again() {
            type("wrong");
            keyClick(Qt.Key_Return);
            authenticator.running = false;
            authenticator.failed(0);
            compare(lock.notification, "UNLOCK FAILED");
            compare(exits, 0);
            verify(authenticator.running);
            type("right");
            keyClick(Qt.Key_Return);
            compare(authenticator.answers, ["wrong", "right"]);
        }

        function test_password_waits_for_the_delay_data() {
            return [{ tag: "some", password: "a" }, { tag: "empty", password: "" }];
        }

        function test_password_waits_for_the_delay(data) {
            lock.wake();
            type(data.password);
            authenticator.inPasswordDelay = true;
            keyClick(Qt.Key_Return);
            compare(authenticator.answers.length, 0);
            authenticator.inPasswordDelay = false;
            compare(authenticator.answers, [data.password]);
        }

        function test_other_failures_do_not_touch_the_password() {
            type("half");
            authenticator.failed(1);
            keyClick(Qt.Key_Return);
            compare(authenticator.answers, ["half"]);
        }

        function test_without_password_a_click_unlocks() {
            lock.wake();
            settled();
            authenticator.hadPrompt = false;
            authenticator.succeeded();
            compare(exits, 0);
            press("UNLOCK");
            compare(exits, 1);
        }

        function test_escape_forgets_and_returns_to_the_clock() {
            type("secret");
            settled();
            keyClick(Qt.Key_Escape);
            verify(!lock.awake && !authenticator.running);
            tryCompare(lock, "arrived", 0);
            compare(lock.shown, 0);
            type("x");
            keyClick(Qt.Key_Return);
            compare(authenticator.answers, ["x"]);
        }

        function test_hidden_buttons_cannot_be_reached() {
            keyClick(Qt.Key_Tab);
            verify(lock.awake);
            lock.sleep();
            tryCompare(lock, "arrived", 0);
            mouseClick(find(lock, "SHUT DOWN"));
            verify(lock.awake);
            compare(lock.confirming, "");
            compare(Calls.list.length, 0);
        }

        function test_power_asks_first() {
            lock.wake();
            settled();
            press("SHUT DOWN");
            compare(Calls.list.length, 0);
            press("CANCEL");
            press("RESTART");
            press("CONFIRM");
            Leave.end("");
            press("SHUT DOWN");
            press("CONFIRM");
            Leave.end("");
            press("SLEEP");
            // 1 skips Plasma's own question, which would open behind this.
            compare(Calls.list, ["reboot 1", "shutdown 1", "suspend"]);
        }

        function shows(text) {
            const look = item => item.visible && (String(item.text ?? "").includes(text) || Array.from(item.children).some(look));
            return look(lock);
        }

        function test_shutdown_tells_what_it_waits_for() {
            lock.wake();
            settled();
            press("SHUT DOWN");
            press("CONFIRM");
            Bus.closing = true;
            verify(shows("SHUTTING DOWN") && !shows("AN APP HAS NOT CLOSED"));
            // Not a second time: Plasma would ignore it.
            mouseClick(find(lock, "SHUT DOWN"));
            compare(lock.confirming, "");
            Leave.seconds = 15;
            verify(shows("AN APP HAS NOT CLOSED") && shows("OR WAIT 1:45"));
            // One can still unlock.
            type("a");
            keyClick(Qt.Key_Return);
            compare(authenticator.answers, ["a"]);
            // Someone said no.
            Bus.closing = false;
            verify(shows("CANCELLED") && !shows("AN APP HAS NOT CLOSED"));
            compare(Calls.list, ["shutdown 1"]);
            compare(Bus.calls, []);
        }

        function test_force_asks_first_data() {
            return [{ tag: "SHUT DOWN", call: "PowerOff false" }, { tag: "RESTART", call: "Reboot false" }];
        }

        function test_force_asks_first(data) {
            lock.wake();
            settled();
            press(data.tag);
            press("CONFIRM");
            Bus.closing = true;
            Leave.seconds = 15;
            press(data.tag + " NOW");
            verify(shows("UNSAVED WORK IS LOST"));
            press("BACK");
            press(data.tag + " NOW");
            compare(Bus.calls, []);
            Bus.refuses = true;
            press("FORCE");
            verify(shows("REFUSED") && shows("AN APP HAS NOT CLOSED"));
            Bus.refuses = false;
            press(data.tag + " NOW");
            press("FORCE");
            compare(Bus.calls, [data.call, data.call]);
            // The session goes away now, which is no refusal.
            Bus.closing = false;
            verify(!shows("CANCELLED"));
        }

        function test_shutdown_from_elsewhere_cannot_be_forced() {
            Bus.closing = true;
            lock.wake();
            settled();
            verify(shows("SESSION IS CLOSING"));
            Leave.seconds = 15;
            verify(shows("UNLOCK TO ANSWER IT") && !shows(" NOW"));
        }

        function test_virtual_keyboard_is_only_offered_if_there_is_one() {
            lock.wake();
            settled();
            tryCompare(find(lock, "VIRTUAL KEYBOARD"), "visible", Keyboards.KWinVirtualKeyboard.available);
        }

        function test_seconds_are_optional_data() {
            return [{ tag: "without", on: false, parts: 3 }, { tag: "with", on: true, parts: 5 }];
        }

        function test_seconds_are_optional(data) {
            wallpaper.configuration = { LockStyle: 0, LockSpeed: 60, Theme: 0, Clock12h: true, ClockSeconds: data.on };
            const clock = item => item.parts ? item : Array.from(item.children).map(clock).find(Boolean);
            const parts = () => clock(lock).parts;
            compare(parts().length, data.parts);
            if (data.on) {
                const before = parts()[4];
                tryVerify(() => parts()[4] !== before, 2500, "it ticks");
            }
        }

        function test_no_media_keys_without_a_player() {
            lock.wake();
            settled();
            verify(!find(lock, "PLAY") && !find(lock, "PAUSE"));
        }

        function test_return_does_not_confirm() {
            lock.wake();
            settled();
            press("SHUT DOWN");
            keyClick(Qt.Key_Return);
            compare(Calls.list.length, 0);
            compare(lock.confirming, "");
        }

        /// The lower edge of the date, the last text to pass the rule at 272 of 900.
        function edge(style) {
            const from = style ? 490 : 470;
            return from + (208 - from) * lock.arrived + 40 * (1 - 0.25 * lock.arrived);
        }

        function test_login_waits_for_the_clock_data() {
            return [{ tag: "glide", style: 0 }, { tag: "clock only", style: 1 }];
        }

        function test_login_waits_for_the_clock(data) {
            configure(data.style, 400);
            compare(wallpaper.lockProgress, 0);
            lock.wake();
            let seen = 0;
            for (let i = 0; i < 1000 && lock.shown < lock.allShown; ++i) {
                verify(lock.shown === 0 || edge(data.style) <= 272, "the rule grows while the date is at " + edge(data.style));
                ++seen;
                wait(5);
            }
            compare(lock.shown, lock.allShown);
            verify(seen > 5);
            compare(wallpaper.lockProgress, 1);
            lock.sleep();
            for (let i = 0; i < 1000 && lock.arrived > 0; ++i) {
                verify(lock.shown === 0 || edge(data.style) <= 272, "the date comes back over the rule at " + edge(data.style));
                wait(5);
            }
            compare(lock.arrived, 0);
        }

        function test_page_change_is_hard() {
            configure(2, 60);
            lock.wake();
            compare(lock.arrived, 1);
            verify(lock.testing);
            type("ab");
            tryCompare(lock, "testing", false);
            keyClick(Qt.Key_Return);
            compare(authenticator.answers, ["ab"]);
        }
    }
}
