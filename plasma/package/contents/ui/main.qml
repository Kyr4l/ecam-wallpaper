import QtQuick
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import "ecam"

WallpaperItem {
    id: root

    /// The lock screen knows neither windows nor notifications.
    readonly property bool locked: Application.name === "kscreenlocker_greet"
    /// Set by ECAM's lock screen, which uses the other half: 0 while it shows its
    /// clock, up to 1 with the login. Below 0 there is none, and nothing changes.
    property real lockProgress: -1
    readonly property bool halved: lockProgress >= 0
    readonly property bool upright: height > width
    /// Whether the gauges only come with the login.
    readonly property bool late: halved && configuration.LockStyle === 1

    // One entry of the desktop's menu for each page of the system display.
    component PageAction: PlasmaCore.Action {
        required property int page

        icon.name: ecam.page === page ? "checkmark" : ""
        visible: ecam.displays !== 1
        onTriggered: {
            // A further screen shows something else than the overview by itself,
            // so asking for that one means to choose by hand from now on.
            if (ecam.pageGiven && page === 0) {
                root.configuration.Displays = 2;
            }
            root.configuration.Page = page;
            root.configuration.writeConfig();
            ecam.choosePage();
        }
    }

    contextualActions: [
        PageAction { page: 0; text: "ECAM: Overview" },
        PageAction { page: 1; text: "ECAM: System" },
        PageAction { page: 2; text: "ECAM: Electrical" },
        PageAction { page: 3; text: "ECAM: CPU" },
        PageAction { page: 4; text: "ECAM: Storage" }
    ]

    Backdrop {
        anchors.fill: parent
        picture: root.configuration.BackgroundImage
        background: root.configuration.Background
        custom: root.configuration.ColorBackground
    }

    EcamDisplay {
        id: ecam
        x: root.late ? (root.lockProgress - 1) * root.width / 10 : 0
        width: root.halved && !root.upright ? root.width / 2 : root.width
        height: root.halved && root.upright ? root.height / 2 : root.height
        opacity: root.late ? root.lockProgress : 1
        visible: opacity > 0
        settings: {
            const values = {};
            for (const key of root.configuration.keys()) {
                // Plasma lists the default of each setting like another one.
                if (!key.endsWith("Default")) {
                    values[key] = root.configuration[key];
                }
            }
            if (root.halved) {
                values.Displays = 1;
            }
            return values;
        }
        running: visible && !coverage.item?.covered
        wantsNotices: !root.locked && (root.configuration.MemoMessages || root.configuration.MemoMail
            || root.configuration.MemoOther || root.configuration.MemoQuiet || root.configuration.QuietCautions)
        onAdopt: settings => {
            for (const key in settings) {
                root.configuration[key] = settings[key];
            }
            root.configuration.writeConfig();
        }
    }

    Loader {
        active: ecam.countsNotices
        sourceComponent: Notices {
            display: ecam
        }
    }

    Loader {
        id: coverage
        anchors.fill: parent
        active: root.configuration.PauseWhenCovered && !root.locked
        sourceComponent: Coverage {}
    }
}
