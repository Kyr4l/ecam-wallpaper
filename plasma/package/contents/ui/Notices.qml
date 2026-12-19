import QtQuick
import org.kde.notificationmanager as NotificationManager

// Counts unread notifications by kind, for the memos. Only their categories are
// read, never their text. No app is named here: what a notification is follows
// from its own category, its app's desktop file, or a reply field.
Item {
    id: root

    required property var display
    /// Ids of notifications that could be answered. Plasma drops the reply field
    /// once the popup is gone, so it has to be remembered.
    property var answerable: new Set()

    function isMail(list: var): bool {
        return list.includes("Email");
    }

    function isChat(list: var): bool {
        return list.includes("InstantMessaging") || list.includes("Chat");
    }

    function count() {
        const Role = NotificationManager.Notifications;
        const still = new Set();
        let messages = 0, mail = 0, other = 0;
        for (let i = 0; i < unread.count; ++i) {
            const index = unread.index(i, 0);
            const id = unread.data(index, Role.IdRole);
            if (unread.data(index, Role.HasReplyActionRole) || answerable.has(id)) {
                still.add(id);
            }
            const when = unread.data(index, Role.UpdatedRole) || unread.data(index, Role.CreatedRole);
            if (unread.data(index, Role.ReadRole) || !(when > unread.lastRead)) {
                continue;
            }
            const kind = unread.data(index, Role.CategoryRole) || "";
            const app = root.display.categories(unread.data(index, Role.DesktopEntryRole) || "");
            if (kind.startsWith("email") || (kind === "" && isMail(app))) {
                ++mail;
            } else if (kind.startsWith("im") || (kind === "" && isChat(app)) || still.has(id)) {
                ++messages;
            } else {
                ++other;
            }
        }
        answerable = still;
        root.display.setNotices(messages, mail, other, NotificationManager.Server.inhibited);
    }

    NotificationManager.Notifications {
        id: unread

        showExpired: true
        showJobs: false
        groupMode: NotificationManager.Notifications.GroupDisabled

        onCountChanged: Qt.callLater(root.count)
        onDataChanged: Qt.callLater(root.count)
        onLastReadChanged: Qt.callLater(root.count)
    }

    Connections {
        target: NotificationManager.Server

        function onInhibitedChanged() {
            Qt.callLater(root.count);
        }
    }

    Component.onCompleted: count()
}
