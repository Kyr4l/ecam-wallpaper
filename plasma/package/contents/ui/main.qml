import QtQuick
import org.kde.plasma.core as PlasmaCore
import org.kde.plasma.plasmoid
import org.kde.taskmanager as TaskManager
import "ecam"

WallpaperItem {
    id: root

    property bool covered: false

    // One entry of the desktop's menu for each page of the system display.
    component PageAction: PlasmaCore.Action {
        required property int page

        icon.name: root.configuration.Page === page ? "checkmark" : ""
        visible: root.configuration.Displays !== 1
        onTriggered: {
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

    function updateCovered() {
        for (let i = 0; i < tasks.count; ++i) {
            const index = tasks.index(i, 0);
            if (tasks.data(index, TaskManager.AbstractTasksModel.IsMaximized)
                || tasks.data(index, TaskManager.AbstractTasksModel.IsFullScreen)) {
                covered = true;
                return;
            }
        }
        covered = false;
    }

    Backdrop {
        anchors.fill: parent
        picture: root.configuration.BackgroundImage
        background: root.configuration.Background
        custom: root.configuration.ColorBackground
    }

    EcamDisplay {
        id: ecam
        anchors.fill: parent
        settings: {
            const values = {};
            for (const key of root.configuration.keys()) {
                values[key] = root.configuration[key];
            }
            return values;
        }
        running: visible && !(root.covered && root.configuration.PauseWhenCovered)
    }

    Loader {
        active: root.configuration.MemoMessages || root.configuration.MemoMail || root.configuration.MemoOther
            || root.configuration.MemoQuiet || root.configuration.QuietCautions
        sourceComponent: Notices {
            display: ecam
        }
        onActiveChanged: if (!active) ecam.setNotices(0, 0, 0, false)
    }

    TaskManager.VirtualDesktopInfo {
        id: desktops
    }

    TaskManager.ActivityInfo {
        id: activities
    }

    // Windows on this screen, desktop and activity that are not minimised.
    TaskManager.TasksModel {
        id: tasks

        groupMode: TaskManager.TasksModel.GroupDisabled
        sortMode: TaskManager.TasksModel.SortDisabled
        virtualDesktop: desktops.currentDesktop
        activity: activities.currentActivity
        screenGeometry: Qt.rect(root.Screen.virtualX, root.Screen.virtualY, root.Screen.width, root.Screen.height)
        filterByVirtualDesktop: true
        filterByActivity: true
        filterByScreen: true
        filterMinimized: true

        onCountChanged: Qt.callLater(root.updateCovered)
        onDataChanged: Qt.callLater(root.updateCovered)
        onModelReset: Qt.callLater(root.updateCovered)
    }
}
