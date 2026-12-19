import QtQuick
import org.kde.taskmanager as TaskManager

// Tells whether a maximised or full-screen window covers this screen.
Item {
    id: root

    property bool covered: false

    function update() {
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

        onCountChanged: Qt.callLater(root.update)
        onDataChanged: Qt.callLater(root.update)
        onModelReset: Qt.callLater(root.update)
    }
}
