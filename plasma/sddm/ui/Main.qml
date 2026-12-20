import QtQuick

// The login screen of one monitor. SDDM's greeter loads this and provides `sddm`,
// `config`, `keyboard`, `userModel` and `sessionModel`. It only passes on what is
// typed; another program checks it. Should this file not load, the greeter shows
// its own screen. So nothing here needs Plasma, and what needs more than Qt
// Quick is in files of its own.
//
// It looks and moves like ECAM's lock screen, and shares files with it.
Item {
    id: root

    property string notification
    /// Whether the login is shown, or on its way. Otherwise there is the clock.
    property bool awake: false
    /// Whether a password was sent and has not been answered yet.
    property bool checking: false
    /// The session is starting; the greeter is about to be closed.
    property bool done: false
    /// "", "restart" or "shutdown": waits for a second click.
    property string confirming
    /// The same, once it was confirmed.
    property string leaving

    readonly property alias arrived: move.arrived
    readonly property alias shown: move.shown
    readonly property alias testing: move.testing
    readonly property alias allShown: move.allShown

    /// SDDM has no list if there are too many users, or if some are elsewhere.
    readonly property bool listed: userModel.count > 0 && userModel.containsAllUsers !== false
        && userModel.count <= (userModel.disableAvatarsThreshold ?? 7)
    /// Whether the name is typed as well.
    property bool naming: !listed
    property int userIndex: Math.max(0, userModel.lastIndex)
    /// The chosen entry of the list.
    property var person: null
    readonly property bool asksPassword: naming || (person?.needsPassword ?? true)
    property int sessionIndex: Math.max(0, sessionModel.lastIndex)

    /// What theme.conf and theme.conf.user say, with the names of the wallpaper's
    /// settings. SDDM reads text, and makes a list of it where there are commas.
    readonly property var settings: {
        const values = {};
        for (const key of config.keys()) {
            const value = config[key];
            values[key] = value === null || value === undefined ? "" : typeof value === "object" ? Array.from(value).join(",") : String(value);
        }
        // Only the half with the gauges, and no notifications.
        values.Displays = 1;
        values.BackgroundImage = values.background ?? "";
        return values;
    }
    /// Whether there are gauges. Qt's software renderer cannot draw them.
    readonly property bool gauged: settings.Gauges !== "false" && GraphicsInfo.api !== GraphicsInfo.Software && gauges.status !== Loader.Error
    readonly property int style: number("LockStyle", 0)

    readonly property bool upright: height > width
    /// Sizes are those on a screen of 1600 by 900.
    readonly property real unit: upright ? Math.min(width / 800, height / 1800) : Math.min(width / 1600, height / 900)

    function number(key: string, otherwise: int): int {
        const value = parseInt(settings[key]);
        return isNaN(value) ? otherwise : value;
    }

    /// The field to type into next. It keeps the focus while the login is hidden,
    /// so that the first key that is pressed is not lost.
    function focusField() {
        (naming && !who.text ? who : password).input.forceActiveFocus();
    }

    function wake() {
        if (!awake) {
            awake = true;
            Window.window?.requestActivate();
            // Whoever types a name has its first letter in there already.
            if (!who.input.activeFocus) {
                focusField();
            }
            move.open();
        }
        idle.restart();
    }

    /// Back to the clock.
    function sleep() {
        if (awake) {
            awake = false;
            move.close();
        }
        hover.from = null;
        confirming = "";
        showKeys(false);
        clear();
    }

    /// Shows or hides the virtual keyboard.
    function showKeys(show: bool) {
        if (keys.item) {
            keys.item.wanted = show;
            if (show) {
                Qt.inputMethod.show();
            } else {
                Qt.inputMethod.hide();
            }
        }
    }

    function clear() {
        password.text = "";
        reveal.checked = false;
        focusField();
    }

    function tell(message: string) {
        if (message) {
            notification = message;
            wake();
            forget.restart();
        }
    }

    function submit() {
        if (!awake) {
            wake();
            return;
        }
        const name = naming ? who.text.trim() : person?.name ?? "";
        if (checking || done || leaving) {
            return;
        }
        if (!name) {
            focusField();
            return;
        }
        reveal.checked = false;
        notification = "";
        checking = true;
        sddm.login(name, password.text, sessionIndex);
    }

    Component.onCompleted: focusField()
    onNamingChanged: clear()

    Connections {
        target: sddm
        // Some of these are newer than others.
        ignoreUnknownSignals: true

        // Every monitor's screen is told, but only one has asked.
        function onLoginFailed() {
            if (root.checking) {
                root.checking = false;
                root.clear();
                root.tell("LOGIN FAILED");
            }
        }

        function onLoginSucceeded() {
            if (root.checking) {
                root.checking = false;
                root.done = true;
                password.text = "";
            }
        }

        function onInformationMessage(message) {
            if (root.checking) {
                root.tell(message);
            }
        }
    }

    // Nothing typed stays around for long.
    Timer {
        id: idle
        interval: password.text ? 60000 : 10000
        onTriggered: {
            if (root.checking || root.done || root.leaving) {
                restart();
            } else {
                root.sleep();
            }
        }
    }

    Timer {
        id: forget
        interval: 4000
        onTriggered: root.notification = ""
    }

    // Only the monitor in use shows the login.
    readonly property bool inUse: Window.active
    onInUseChanged: {
        if (!inUse && !checking && !done && !leaving) {
            sleep();
        }
    }

    Timer {
        id: now

        property date time: new Date()

        // Not only once a minute: the system may still set its clock after booting.
        interval: root.settings.ClockSeconds === "true" ? 1005 - time.getMilliseconds() : Math.min(10000, 60005 - time.getTime() % 60000)
        running: true
        repeat: true
        onTriggered: time = new Date()
    }

    Opening {
        id: move
        style: root.style
        duration: root.number("LockSpeed", 450)
    }

    Binding {
        target: Look
        property: "configuration"
        value: root.settings
    }

    Loader {
        id: capsLock
        active: Qt.platform.pluginName.startsWith("wayland")
        source: "Capslock.qml"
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

    Rectangle {
        anchors.fill: parent
        color: "black"
    }

    Backdrop {
        anchors.fill: parent
        // System Settings copies the picture into the theme's folder.
        picture: {
            const name = root.settings.BackgroundImage;
            return !name || name.includes(":") ? name : name.startsWith("/") ? "file://" + name : Qt.resolvedUrl("../" + name);
        }
        background: root.number("Background", 0)
        custom: root.settings.ColorBackground || "#12181c"
    }

    // Comes after the first frame, so that the login never waits for it.
    Loader {
        id: gauges

        /// Whether it only comes with the login.
        readonly property bool late: root.style === 1

        active: root.settings.Gauges !== "false" && GraphicsInfo.api !== GraphicsInfo.Unknown && GraphicsInfo.api !== GraphicsInfo.Software
        x: late ? (root.arrived - 1) * root.width / 10 : 0
        width: root.upright ? root.width : root.width / 2
        height: root.upright ? root.height / 2 : root.height
        opacity: late ? root.arrived : 1
        visible: opacity > 0
        source: "Gauges.qml"
        onLoaded: item.settings = Qt.binding(() => root.settings)
    }

    FocusScope {
        id: panel

        readonly property real u: root.unit
        /// Whether the clock begins in the middle of the screen.
        readonly property bool alone: root.style === 1 || !root.gauged
        readonly property real middleX: (root.width - width) / 2
        readonly property real middleY: (root.height - height) / 2
        readonly property real restX: root.gauged && !root.upright ? root.width / 2 + (root.width / 2 - width) / 2 : middleX
        readonly property real restY: root.gauged && root.upright ? root.height / 2 : middleY

        function between(from: real, to: real): real {
            return from + (to - from) * root.arrived;
        }

        width: 790 * u
        height: 900 * u
        x: alone ? between(middleX, restX) : restX
        // The virtual keyboard takes the lower part.
        y: (alone ? between(middleY, restY) : restY) - (keys.item?.active ? 100 * u : 0)
        focus: true

        Keys.onEscapePressed: {
            if (root.confirming) {
                root.confirming = "";
                root.focusField();
            } else if (!root.checking && !root.done && !root.leaving) {
                root.sleep();
            }
        }

        Clock {
            width: parent.width
            unit: panel.u
            arrived: root.arrived
            alone: panel.alone
            dateTime: now.time
            seconds: root.settings.ClockSeconds === "true"
            twelve: root.settings.Clock12h === "true"
        }

        Label {
            width: parent.width
            y: 800 * panel.u
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            size: 20 * panel.u
            opacity: 1 - root.arrived
            color: Look.grey
            text: (sddm.hostName ?? "").toUpperCase()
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
                            text: (root.naming ? who.text.trim() || "?" : root.person?.title ?? "").charAt(0).toUpperCase()
                        }

                        Image {
                            id: picture
                            anchors.fill: parent
                            anchors.margins: frame.border.width
                            // Those without a picture get SDDM's grey one, which says nothing.
                            source: root.naming || !root.person || root.person.icon.endsWith("/.face.icon") && root.person.icon.includes("/faces/") ? "" : root.person.icon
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
                            visible: !root.naming
                            elide: Text.ElideRight
                            size: 28 * panel.u
                            text: root.person?.title ?? ""
                        }

                        Field {
                            id: who
                            width: parent.width
                            height: 44 * panel.u
                            visible: root.naming
                            unit: panel.u
                            awake: root.awake
                            hint: "USER NAME"
                            text: root.listed ? "" : userModel.lastUser ?? ""
                            input.inputMethodHints: Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                            input.Accessible.name: "User name"
                            onEdited: root.wake()
                            onWanted: root.wake()
                            onAccepted: {
                                if (!root.awake) {
                                    root.wake();
                                } else if (text) {
                                    password.input.forceActiveFocus();
                                }
                            }
                        }

                        Label {
                            size: 17 * panel.u
                            color: Look.cyan
                            text: root.asksPassword ? "PASSWORD" : "NO PASSWORD NEEDED"
                        }

                        Item {
                            width: parent.width
                            height: 48 * panel.u

                            Field {
                                id: password
                                width: parent.width - reveal.width - login.width - 20 * panel.u
                                height: parent.height
                                // Not hidden otherwise, as it would lose the focus.
                                opacity: root.asksPassword ? 1 : 0
                                unit: panel.u
                                awake: root.awake
                                input.focus: true
                                input.readOnly: root.checking || root.done
                                input.echoMode: reveal.checked ? TextInput.Normal : TextInput.Password
                                input.passwordCharacter: "*"
                                input.inputMethodHints: Qt.ImhHiddenText | Qt.ImhSensitiveData | Qt.ImhNoAutoUppercase | Qt.ImhNoPredictiveText
                                input.Accessible.name: "Password"
                                onEdited: root.wake()
                                onWanted: root.wake()
                                onAccepted: root.submit()
                            }

                            Key {
                                id: reveal
                                anchors.right: login.left
                                anchors.rightMargin: 10 * panel.u
                                height: parent.height
                                unit: panel.u
                                visible: root.asksPassword
                                text: checked ? "HIDE" : "SHOW"
                                onClicked: {
                                    checked = !checked;
                                    password.input.forceActiveFocus();
                                }
                            }

                            Key {
                                id: login
                                anchors.right: parent.right
                                height: parent.height
                                unit: panel.u
                                ink: Look.green
                                text: "LOG IN"
                                onClicked: root.submit()
                            }
                        }
                    }
                }
            }

            Step {
                order: 1

                // Always there, so that nothing below it jumps.
                Label {
                    readonly property bool caps: capsLock.item?.locked ?? keyboard.capsLock ?? false

                    width: parent.width
                    height: Math.max(implicitHeight, 26 * panel.u)
                    wrapMode: Text.Wrap
                    size: 19 * panel.u
                    color: root.notification || caps && !root.done ? Look.amber : Look.cyan
                    text: {
                        if (root.done) {
                            return "STARTING SESSION";
                        }
                        const lines = [];
                        if (root.notification) {
                            lines.push(root.notification.toUpperCase());
                        }
                        if (caps) {
                            lines.push("CAPS LOCK ON");
                        }
                        return lines.length === 0 && root.checking ? "CHECKING" : lines.join("\n");
                    }
                }
            }

            // Who is to log in, where there are several.
            Step {
                order: 1
                visible: root.listed && userModel.count > 1

                Flow {
                    width: parent.width
                    spacing: 10 * panel.u

                    Repeater {
                        model: userModel

                        Key {
                            required property int index
                            required property string name
                            required property string realName
                            required property string icon
                            required property bool needsPassword
                            readonly property string title: (realName || name).toUpperCase()
                            readonly property bool chosen: root.userIndex === index

                            function choose() {
                                if (chosen) {
                                    root.person = this;
                                }
                            }

                            unit: panel.u
                            enabled: !root.checking && !root.done
                            checked: chosen && !root.naming
                            text: title
                            onChosenChanged: choose()
                            Component.onCompleted: choose()
                            onClicked: {
                                root.userIndex = index;
                                root.naming = false;
                                root.clear();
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
                        opacity: root.confirming || root.leaving ? 0 : 1
                        enabled: opacity > 0 && !root.done

                        Key {
                            unit: panel.u
                            visible: sddm.canSuspend
                            text: "SLEEP"
                            onClicked: {
                                root.sleep();
                                sddm.suspend();
                            }
                        }

                        Key {
                            unit: panel.u
                            visible: sddm.canHibernate
                            text: "HIBERNATE"
                            onClicked: {
                                root.sleep();
                                sddm.hibernate();
                            }
                        }

                        Key {
                            unit: panel.u
                            visible: sddm.canReboot
                            ink: Look.amber
                            text: "RESTART"
                            onClicked: {
                                root.confirming = "restart";
                                cancel.forceActiveFocus();
                            }
                        }

                        Key {
                            unit: panel.u
                            visible: sddm.canPowerOff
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
                        visible: root.confirming || root.leaving
                        size: 19 * panel.u
                        color: root.confirming ? Look.amber : Look.white
                        text: root.leaving ? (root.leaving === "restart" ? "RESTARTING" : "SHUTTING DOWN") : root.confirming === "restart" ? "RESTART?" : "SHUT DOWN?"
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
                                root.focusField();
                            }
                        }

                        Key {
                            unit: panel.u
                            ink: Look.amber
                            text: "CONFIRM"
                            onClicked: {
                                root.leaving = root.confirming;
                                root.confirming = "";
                                root.clear();
                                refused.restart();
                                if (root.leaving === "restart") {
                                    sddm.reboot();
                                } else {
                                    sddm.powerOff();
                                }
                            }

                            // SDDM does not tell if the system said no.
                            Timer {
                                id: refused
                                interval: 30000
                                onTriggered: root.leaving = ""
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
                    enabled: !root.checking && !root.done

                    // Of these, only the chosen one is there. A click goes on to the next.
                    Repeater {
                        id: sessions
                        model: sessionModel

                        Key {
                            required property int index
                            required property string name

                            unit: panel.u
                            visible: sessions.count > 1 && root.sessionIndex === index
                            text: "SESSION " + name.toUpperCase()
                            onClicked: {
                                root.sessionIndex = (index + 1) % sessions.count;
                                root.focusField();
                            }
                        }
                    }

                    Key {
                        unit: panel.u
                        visible: root.listed
                        checked: root.naming
                        text: "OTHER USER"
                        onClicked: root.naming = !root.naming
                    }

                    Key {
                        readonly property var layouts: keyboard.layouts ?? []

                        unit: panel.u
                        visible: layouts.length > 1
                        text: "KEYS " + (layouts[keyboard.currentLayout]?.longName ?? "").toUpperCase()
                        onClicked: {
                            keyboard.currentLayout = (keyboard.currentLayout + 1) % layouts.length;
                            root.focusField();
                        }
                    }

                    Key {
                        unit: panel.u
                        // On Wayland, the compositor has one of its own.
                        visible: keys.status === Loader.Ready
                        checked: keys.item?.active ?? false
                        text: "VIRTUAL KEYBOARD"
                        onClicked: {
                            const show = !checked;
                            root.focusField();
                            root.showKeys(show);
                        }
                    }
                }
            }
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
        takes: move.partTakes
        rise: move.speed > 0 ? 24 * panel.u : 0
    }

    Loader {
        id: keys
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        active: !Qt.platform.pluginName.startsWith("wayland")
        source: "Keyboard.qml"
    }

    // While the login is hidden, a click only brings it back.
    MouseArea {
        anchors.fill: parent
        visible: !root.awake
        cursorShape: Qt.BlankCursor
        onPressed: root.wake()
    }
}
