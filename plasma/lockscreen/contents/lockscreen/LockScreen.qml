import QtQuick

import org.kde.kirigami as Kirigami
import org.kde.kscreenlocker as ScreenLocker
import org.kde.plasma.clock as PlasmaClock
import org.kde.plasma.private.accessibility
import org.kde.plasma.private.keyboardindicator as KeyboardIndicator
import org.kde.plasma.private.sessions
import org.kde.plasma.workspace.components as PW
import org.kde.plasma.workspace.keyboardlayout as Keyboards

// The lock screen of one monitor. Plasma's lock screen program loads this, puts
// the chosen wallpaper behind it, and provides `authenticator`, `config` and the
// `kscreenlocker_` names. It alone checks the password, and refuses to quit
// before that went well. Should this file not load, it shows its own screen.
//
// There are two views: a large clock, and the login. Waking up moves the clock up,
// and the login appears below it once the clock has passed.
Item {
    id: root

    // These are set or looked for by that program.
    property bool debug: false
    property string notification
    property bool viewVisible: false
    signal clearPassword
    signal notificationRepeated

    /// Whether the login is shown, or on its way. Otherwise there is the clock.
    property bool awake: false
    /// How far the clock has moved up, from 0 to 1.
    property real arrived: 0
    /// How far the login has appeared: milliseconds since its first part began.
    property real shown: 0
    /// Whether the display pretends to test itself, as a real one does.
    property bool testing: false
    /// Replaced by the tests.
    property var leave: () => Qt.quit()
    /// Set once unlocking worked without asking for anything, such as for users
    /// without a password. A click still has to follow.
    property bool confirmUnlock: false
    /// Whether a password was sent and has not been answered yet.
    property bool checking: false
    /// A password entered while the system makes one wait after a wrong one. It may
    /// be empty, so null means none.
    property var waiting: null
    /// What the chosen way to authenticate is like.
    property bool asksPassword: true
    property bool expectsPrompt: false
    property bool showsPrompt: false
    /// "", "restart" or "shutdown": waits for a second click.
    property string confirming

    /// The ECAM wallpaper, or null behind another one. It draws the gauges.
    readonly property var ecam: wallpaper && wallpaper.lockProgress !== undefined ? wallpaper : null
    /// 0 the clock glides up, 1 only a clock at first, 2 a hard page change.
    readonly property int style: ecam?.configuration.LockStyle ?? 1
    /// How long the clock moves; not at all where Plasma's animations are off.
    readonly property real speed: style === 2 || Kirigami.Units.longDuration <= 1 ? 0 : Math.max(0, Math.min(5000, ecam?.configuration.LockSpeed ?? 450))
    readonly property real partTakes: speed * 0.6
    readonly property real allShown: speed > 0 ? partTakes + 180 : 1

    readonly property bool upright: height > width
    /// Sizes are those on a screen of 1600 by 900.
    readonly property real unit: upright ? Math.min(width / 800, height / 1800) : Math.min(width / 1600, height / 900)
    readonly property bool delayed: authenticator.inPasswordDelay ?? authenticator.pamTimeout ?? false

    function wake() {
        if (!awake) {
            awake = true;
            Window.window?.requestActivate();
            password.forceActiveFocus();
            closing.stop();
            if (speed > 0) {
                opening.restart();
            } else {
                arrived = 1;
                shown = allShown;
                if (style === 2 && Kirigami.Units.longDuration > 1) {
                    testing = true;
                    test.restart();
                }
            }
        }
        idle.restart();
    }

    /// Back to the clock. What was typed stays if another screen goes on with it.
    function hide() {
        if (awake) {
            awake = false;
            opening.stop();
            testing = false;
            if (speed > 0) {
                closing.restart();
            } else {
                arrived = 0;
                shown = 0;
            }
        }
        hover.from = null;
        confirming = "";
        reveal.checked = false;
        password.forceActiveFocus();
    }

    function sleep() {
        hide();
        clear();
    }

    function clear() {
        PasswordSync.password = "";
        password.forceActiveFocus();
    }

    function tell(message: string) {
        if (message && !notification.includes(message)) {
            notification += (notification ? "\n" : "") + message;
        }
        if (message) {
            wake();
        }
    }

    function submit() {
        if (!awake) {
            wake();
            return;
        }
        if (checking) {
            return;
        }
        const typed = PasswordSync.password;
        reveal.checked = false;
        notification = "";
        checking = true;
        if (delayed) {
            waiting = typed;
        } else {
            authenticator.respond(typed);
        }
    }

    onDelayedChanged: {
        if (!delayed && checking && waiting !== null) {
            authenticator.respond(waiting);
            waiting = null;
        }
    }
    onAwakeChanged: {
        if (awake) {
            authenticator.startAuthenticating();
        } else {
            checking = false;
            waiting = null;
            authenticator.stopAuthenticating();
        }
    }
    onClearPassword: clear()
    Component.onCompleted: password.forceActiveFocus()

    Connections {
        target: authenticator

        function onFailed(kind) {
            // Others than the password, such as a fingerprint, have their own signal.
            if (kind != 0) {
                return;
            }
            root.checking = false;
            root.waiting = null;
            root.clear();
            root.notification = "";
            root.tell("UNLOCK FAILED");
            forget.restart();
            authenticator.startAuthenticating();
        }

        function onSucceeded() {
            authenticator.stopAuthenticating();
            if (authenticator.hadPrompt || !root.expectsPrompt) {
                root.leave();
            } else {
                root.checking = false;
                root.confirmUnlock = true;
                root.wake();
                unlock.forceActiveFocus();
            }
        }

        function onNoninteractiveError(kind, from) {
            root.tell(from.errorMessage);
            forget.restart();
        }

        function onInfoMessageChanged() {
            root.tell(authenticator.infoMessage);
        }

        function onErrorMessageChanged() {
            root.tell(authenticator.errorMessage);
        }

        function onPromptChanged() {
            root.checking = false;
            root.tell(authenticator.prompt);
        }

        function onPromptForSecretChanged() {
            if (root.showsPrompt) {
                root.tell(authenticator.promptForSecret);
            }
        }
    }

    // Keeps the check for a password going while there is something to type into.
    Timer {
        interval: 1000
        running: root.awake && !authenticator.unlocked
        repeat: true
        onTriggered: authenticator.startAuthenticating()
    }

    // Nothing typed stays around for long either.
    Timer {
        id: idle
        interval: PasswordSync.password ? 60000 : 10000
        onTriggered: {
            if (leaving.item?.busy) {
                // Stays in view, but not what was typed.
                root.clear();
                restart();
            } else if (!root.confirmUnlock) {
                root.sleep();
            }
        }
    }

    Timer {
        id: forget
        interval: 4000
        onTriggered: root.notification = ""
    }

    SessionManagement {
        id: session

        onAboutToSuspend: root.sleep()
    }

    AccessibilityStatus {
        id: accessibility
    }

    KeyboardIndicator.KeyState {
        id: capsLock
        key: Qt.Key_CapsLock
    }

    // Only the monitor in use shows the panel.
    ScreenLocker.ActiveScreenMonitor {
        lockscreenState: ScreenLocker.LockscreenState
        window: root.Window.window
        onActiveChanged: {
            if (!active) {
                root.hide();
            }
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

    Binding {
        target: root.ecam
        property: "lockProgress"
        value: root.arrived
        when: root.ecam !== null
    }

    Binding {
        target: Look
        property: "configuration"
        value: root.ecam?.configuration ?? null
    }

    HoverHandler {
        id: hover

        /// Where the pointer was when the clock came back.
        property var from: null

        // The first position comes with the window, not from a movement, and a
        // nudge of the table is none either.
        onPointChanged: {
            const at = point.position;
            if (from === null) {
                from = at;
            } else if (root.awake || Math.hypot(at.x - from.x, at.y - from.y) > 10) {
                root.wake();
            }
        }
    }

    // Keeps the text readable on a picture.
    Rectangle {
        anchors.fill: parent
        visible: root.ecam === null
        color: "black"
        opacity: 0.35 + 0.4 * root.arrived
    }

    // The password field keeps the focus while the login is hidden, so that the
    // first key that is pressed is not lost. For that it must not be invisible.
    FocusScope {
        id: panel

        readonly property real u: root.unit
        /// Whether the clock begins in the middle of the screen.
        readonly property bool alone: root.style === 1 || root.ecam === null
        readonly property real middleX: (root.width - width) / 2
        readonly property real middleY: (root.height - height) / 2
        readonly property real restX: root.ecam && !root.upright ? root.width / 2 + (root.width / 2 - width) / 2 : middleX
        readonly property real restY: root.ecam && root.upright ? root.height / 2 : middleY

        function between(from: real, to: real): real {
            return from + (to - from) * root.arrived;
        }

        width: 790 * u
        height: 900 * u
        x: alone ? between(middleX, restX) : restX
        // The virtual keyboard takes the lower part.
        y: (alone ? between(middleY, restY) : restY) - (Keyboards.KWinVirtualKeyboard.visible ? 100 * u : 0)
        focus: true

        Keys.onEscapePressed: {
            Keyboards.KWinVirtualKeyboard.active = false;
            if (root.confirming) {
                root.confirming = "";
                password.forceActiveFocus();
            } else {
                root.sleep();
            }
        }

        PlasmaClock.Clock {
            id: now
            trackSeconds: time.seconds && time.visible
        }

        Item {
            id: time

            readonly property bool seconds: root.ecam?.configuration.ClockSeconds ?? false
            readonly property string minutes: root.ecam?.configuration.Clock12h ? "h:mm AP" : Qt.locale().timeFormat(Locale.ShortFormat)
            readonly property string format: seconds ? minutes.replace("mm", "mm:ss") : minutes
            readonly property var parts: Qt.formatTime(now.dateTime, format).toUpperCase().split(/(:)/)

            width: parent.width
            y: panel.between(230, 120) * panel.u
            height: 190 * panel.u
            scale: panel.between(panel.alone ? 1.2 : 1, 0.42)
            transformOrigin: Item.Top
            visible: config.alwaysShowClock && (!config.hideClockWhenIdle || root.arrived > 0)

            Row {
                anchors.centerIn: parent
                scale: Math.min(1, parent.width / width)

                Repeater {
                    model: time.parts

                    Label {
                        required property string modelData

                        size: 190 * panel.u
                        color: Look.green
                        text: modelData
                        // The font has its colon at the left of the space it takes.
                        transform: Translate {
                            x: modelData === ":" ? 32 * panel.u : 0
                        }
                    }
                }
            }
        }

        Label {
            width: parent.width
            y: panel.between(panel.alone ? 490 : 470, 208) * panel.u
            horizontalAlignment: Text.AlignHCenter
            size: 32 * panel.u
            scale: panel.between(1, 0.75)
            transformOrigin: Item.Top
            visible: time.visible
            color: Look.cyan
            // Like everything else here, in English.
            text: now.dateTime.toLocaleDateString(Qt.locale("en_GB"), "ddd dd MMM yyyy").toUpperCase()
        }

        Label {
            width: parent.width
            y: 800 * panel.u
            horizontalAlignment: Text.AlignHCenter
            size: 20 * panel.u
            opacity: 1 - root.arrived
            color: Look.grey
            text: "SCREEN LOCKED"
        }

        Rectangle {
            x: 50 * panel.u
            y: 272 * panel.u
            width: rows.width
            height: Math.max(1, 2 * panel.u)
            color: Look.line
            transform: Scale {
                origin.x: rows.width / 2
                xScale: 1 - Math.pow(1 - first.progress, 3)
            }
        }

        Column {
            id: rows
            x: 50 * panel.u
            y: 310 * panel.u
            width: 690 * panel.u
            spacing: 20 * panel.u

            Step {
                id: first
                order: 0

                Row {
                    width: parent.width
                    spacing: 22 * panel.u

                    Rectangle {
                        id: frame
                        width: 124 * panel.u
                        height: width
                        color: Look.track
                        border.color: Look.line
                        border.width: Math.max(1, 2 * panel.u)

                        Label {
                            anchors.centerIn: parent
                            visible: picture.status !== Image.Ready
                            size: 60 * panel.u
                            text: kscreenlocker_userName.charAt(0).toUpperCase()
                        }

                        Image {
                            id: picture
                            anchors.fill: parent
                            anchors.margins: frame.border.width
                            source: kscreenlocker_userImage ? "file://" + kscreenlocker_userImage.split("/").map(encodeURIComponent).join("/") : ""
                            sourceSize: Qt.size(256, 256)
                            fillMode: Image.PreserveAspectCrop
                            smooth: true
                            mipmap: true
                        }
                    }

                    Column {
                        width: parent.width - frame.width - parent.spacing
                        spacing: 9 * panel.u

                        Label {
                            width: parent.width
                            elide: Text.ElideRight
                            size: 28 * panel.u
                            text: kscreenlocker_userName.toUpperCase()
                        }

                        Label {
                            size: 17 * panel.u
                            color: Look.cyan
                            text: root.confirmUnlock ? "NO PASSWORD NEEDED" : root.asksPassword ? "PASSWORD" : "WAITING FOR DEVICE"
                        }

                        Item {
                            width: parent.width
                            height: 48 * panel.u

                            Rectangle {
                                id: box
                                width: parent.width - reveal.width - unlock.width - 20 * panel.u
                                height: parent.height
                                // Not hidden otherwise, as it would lose the focus.
                                opacity: root.asksPassword && !root.confirmUnlock ? 1 : 0
                                color: "black"
                                border.color: password.activeFocus ? Look.cyan : Look.dim
                                border.width: Math.max(1, 2 * panel.u)

                                TextInput {
                                    id: password
                                    anchors.fill: parent
                                    anchors.margins: 9 * panel.u
                                    verticalAlignment: TextInput.AlignVCenter
                                    clip: true
                                    focus: true
                                    activeFocusOnTab: true
                                    cursorVisible: activeFocus && root.awake
                                    echoMode: reveal.checked ? TextInput.Normal : TextInput.Password
                                    passwordCharacter: "*"
                                    inputMethodHints: Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                                    color: Look.green
                                    selectionColor: Look.dim
                                    font.family: Look.font
                                    font.pixelSize: 22 * panel.u
                                    Accessible.name: "Password"
                                    onAccepted: root.submit()
                                    // Tab would walk on to buttons that are not there yet.
                                    Keys.onTabPressed: event => {
                                        event.accepted = !root.awake;
                                        root.wake();
                                    }
                                    Keys.onBacktabPressed: event => {
                                        event.accepted = !root.awake;
                                        root.wake();
                                    }
                                    onTextChanged: {
                                        if (text !== PasswordSync.password) {
                                            PasswordSync.password = text;
                                            root.wake();
                                        }
                                    }

                                    Connections {
                                        target: PasswordSync

                                        function onPasswordChanged() {
                                            password.text = PasswordSync.password;
                                        }
                                    }
                                }
                            }

                            Key {
                                id: reveal
                                anchors.right: unlock.left
                                anchors.rightMargin: 10 * panel.u
                                height: parent.height
                                unit: panel.u
                                visible: box.opacity > 0
                                text: checked ? "HIDE" : "SHOW"
                                onClicked: {
                                    checked = !checked;
                                    password.forceActiveFocus();
                                }
                            }

                            Key {
                                id: unlock
                                anchors.right: parent.right
                                height: parent.height
                                unit: panel.u
                                visible: root.asksPassword || root.confirmUnlock
                                ink: Look.green
                                text: "UNLOCK"
                                onClicked: root.confirmUnlock ? root.leave() : root.submit()
                            }
                        }
                    }
                }
            }

            Step {
                order: 1

                // Always there, so that nothing below it jumps.
                Label {
                    width: parent.width
                    height: Math.max(implicitHeight, 26 * panel.u)
                    wrapMode: Text.Wrap
                    size: 19 * panel.u
                    color: root.notification || capsLock.locked || accessibility.slowKeysEnabled ? Look.amber : Look.cyan
                    text: {
                        const lines = [];
                        if (root.notification) {
                            lines.push(root.notification.toUpperCase());
                        }
                        if (capsLock.locked) {
                            lines.push("CAPS LOCK ON");
                        }
                        if (accessibility.slowKeysEnabled) {
                            lines.push("SLOW KEYS ON");
                        }
                        if (lines.length === 0) {
                            if (root.checking) {
                                lines.push("CHECKING");
                            } else if (authenticator.authenticatorTypes & ScreenLocker.Authenticator.Fingerprint) {
                                lines.push("OR SCAN FINGERPRINT");
                            } else if (authenticator.authenticatorTypes & ScreenLocker.Authenticator.Smartcard) {
                                lines.push("OR SCAN SMARTCARD");
                            }
                        }
                        return lines.join("\n");
                    }
                }
            }

            // Ways to authenticate, where there are several. The one in use is
            // always asked what it needs, even if it is the only one.
            Step {
                order: 1
                visible: methods.count > 1

                Flow {
                    width: parent.width
                    spacing: 10 * panel.u

                    Repeater {
                        id: methods
                        model: ScreenLocker.AuthenticatorModel

                        Key {
                            required property int type
                            required property bool passwordField
                            required property bool expectingPrompt
                            required property bool showPrompt
                            required property bool functional
                            required property string tooltip

                            function choose() {
                                authenticator.authenticator = type;
                                root.notification = "";
                                root.asksPassword = passwordField;
                                root.expectsPrompt = expectingPrompt;
                                root.showsPrompt = showPrompt;
                            }

                            unit: panel.u
                            enabled: functional
                            checked: authenticator.authenticator === type
                            text: tooltip.toUpperCase()
                            onClicked: {
                                choose();
                                password.forceActiveFocus();
                            }
                            onFunctionalChanged: {
                                if (!functional && checked) {
                                    root.asksPassword = false;
                                    root.notification = "THIS METHOD DOES NOT WORK, CHOOSE ANOTHER";
                                }
                            }
                            Component.onCompleted: {
                                if (checked) {
                                    choose();
                                }
                            }
                        }
                    }
                }
            }

            Step {
                order: 2

                Rectangle {
                    width: parent.width
                    height: Math.max(1, 2 * panel.u)
                    color: Look.line
                }

                Item {
                    y: 26 * panel.u
                    width: parent.width
                    height: actions.height

                    Flow {
                        id: actions
                        width: parent.width
                        spacing: 10 * panel.u
                        // Keeps its height while the question is there.
                        opacity: root.confirming || leaving.item?.busy ? 0 : 1
                        enabled: opacity > 0

                        Key {
                            unit: panel.u
                            visible: session.canSuspend
                            text: "SLEEP"
                            onClicked: session.suspend()
                        }

                        Key {
                            unit: panel.u
                            visible: session.canHibernate
                            text: "HIBERNATE"
                            onClicked: session.hibernate()
                        }

                        Key {
                            unit: panel.u
                            visible: session.canSwitchUser
                            text: "SWITCH USER"
                            onClicked: session.switchUser()
                        }

                        Key {
                            unit: panel.u
                            visible: session.canReboot
                            ink: Look.amber
                            text: "RESTART"
                            onClicked: {
                                root.confirming = "restart";
                                cancel.forceActiveFocus();
                            }
                        }

                        Key {
                            unit: panel.u
                            visible: session.canShutdown
                            ink: Look.amber
                            text: "SHUT DOWN"
                            onClicked: {
                                root.confirming = "shutdown";
                                cancel.forceActiveFocus();
                            }
                        }
                    }

                    Label {
                        anchors.verticalCenter: parent.verticalCenter
                        visible: root.confirming
                        size: 19 * panel.u
                        color: Look.amber
                        text: root.confirming === "restart" ? "RESTART? ALL APPS CLOSE" : "SHUT DOWN? ALL APPS CLOSE"
                    }

                    Loader {
                        id: leaving
                        width: parent.width
                        source: "Leaving.qml"
                        onLoaded: item.unit = Qt.binding(() => panel.u)

                        Connections {
                            target: leaving.item
                            ignoreUnknownSignals: true

                            function onEnded(message) {
                                root.notification = "";
                                root.tell(message);
                                forget.restart();
                            }

                            function onUsed() {
                                root.wake();
                                password.forceActiveFocus();
                            }
                        }
                    }

                    Row {
                        anchors.right: parent.right
                        spacing: 10 * panel.u
                        visible: root.confirming

                        Key {
                            id: cancel
                            unit: panel.u
                            text: "CANCEL"
                            onClicked: {
                                root.confirming = "";
                                password.forceActiveFocus();
                            }
                        }

                        Key {
                            unit: panel.u
                            ink: Look.amber
                            text: "CONFIRM"
                            // Plasma's own question would open behind the lock screen.
                            onClicked: {
                                const restart = root.confirming === "restart";
                                leaving.item?.begin(root.confirming);
                                root.confirming = "";
                                root.wake();
                                password.forceActiveFocus();
                                if (restart) {
                                    session.requestReboot(SessionManagement.ConfirmationMode.Skip);
                                } else {
                                    session.requestShutdown(SessionManagement.ConfirmationMode.Skip);
                                }
                            }
                        }
                    }
                }
            }

            Step {
                order: 2

                Flow {
                    width: parent.width
                    spacing: 10 * panel.u

                    Key {
                        unit: panel.u
                        visible: layouts.hasMultipleKeyboardLayouts
                        text: "KEYS " + layouts.layoutNames.longName.toUpperCase()
                        onClicked: {
                            layouts.keyboardLayout.switchToNextLayout();
                            password.forceActiveFocus();
                        }

                        PW.KeyboardLayoutSwitcher {
                            id: layouts
                            anchors.fill: parent
                            acceptedButtons: Qt.NoButton
                        }
                    }

                    Key {
                        unit: panel.u
                        // Only where one is installed and chosen in System Settings.
                        visible: Keyboards.KWinVirtualKeyboard.available
                        checked: Keyboards.KWinVirtualKeyboard.visible
                        text: "VIRTUAL KEYBOARD"
                        onClicked: {
                            password.forceActiveFocus();
                            if (Keyboards.KWinVirtualKeyboard.visible) {
                                Keyboards.KWinVirtualKeyboard.active = false;
                            } else {
                                Keyboards.KWinVirtualKeyboard.forceActivate();
                            }
                        }
                    }
                }
            }

            Step {
                order: 3

                Loader {
                    id: media
                    width: parent.width
                    active: config.showMediaControls
                    source: "Media.qml"
                    onLoaded: item.unit = Qt.binding(() => panel.u)

                    Connections {
                        target: media.item
                        ignoreUnknownSignals: true

                        function onUsed() {
                            root.wake();
                        }
                    }
                }
            }
        }

        Loader {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 800 * panel.u
            active: root.ecam === null
            opacity: root.arrived
            source: "Power.qml"
            onLoaded: item.size = Qt.binding(() => 20 * panel.u)
        }

        // As on a display that has just been switched on.
        Rectangle {
            anchors.fill: parent
            visible: root.testing
            color: "black"

            Label {
                anchors.centerIn: parent
                horizontalAlignment: Text.AlignHCenter
                size: 26 * panel.u
                lineHeight: 1.3
                color: Look.green
                text: "SELF TEST\nIN PROGRESS"
            }
        }
    }

    component Step: Part {
        width: rows.width
        elapsed: root.shown
        takes: root.partTakes
        rise: root.speed > 0 ? 24 * panel.u : 0
    }

    // While the login is hidden, a click only brings it back.
    MouseArea {
        anchors.fill: parent
        visible: !root.awake
        cursorShape: Qt.BlankCursor
        onPressed: root.wake()
    }

    Loader {
        active: root.viewVisible
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 60 * root.unit
        sourceComponent: LockOsd {
            unit: root.unit
        }
    }
}
