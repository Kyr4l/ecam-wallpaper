package io.github.kyr4l.ecam;

import android.app.Notification;
import android.app.RemoteInput;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ResolveInfo;
import android.net.Uri;
import android.app.NotificationManager;
import android.provider.Telephony;
import android.service.notification.NotificationListenerService;
import android.service.notification.StatusBarNotification;
import android.telecom.TelecomManager;
import android.util.SparseLongArray;
import java.util.HashSet;
import java.util.Set;

/**
 * Counts unread chats, mails and missed calls from their notifications. Only a
 * hash and the kind of each are kept: no sender, title or text is ever read.
 *
 * <p>No app is named here. What a notification is follows from what the app
 * declares about it, and from the phone's own choice of SMS, phone and mail apps.
 */
public final class Unread extends NotificationListenerService {
    private static final int OTHER = 0, CALL = 1, MESSAGE = 2, MAIL = 3;
    private static final int SUMMARY = 4;
    private static final int[] NONE = new int[4];

    /** Counts by kind; replaced as a whole, so readers need no lock. */
    private static volatile int[] counts = NONE;

    /** Notification hash to: group hash, summary bit, kind. */
    private final SparseLongArray active = new SparseLongArray();
    private final Set<String> mailApps = new HashSet<>();
    private String smsApp, phoneApp;

    static int calls() {
        return counts[CALL];
    }

    static int messages() {
        return counts[MESSAGE];
    }

    static int mails() {
        return counts[MAIL];
    }

    static ComponentName name(Context c) {
        return new ComponentName(c, Unread.class);
    }

    static boolean allowed(Context c) {
        return c.getSystemService(NotificationManager.class).isNotificationListenerAccessGranted(name(c));
    }

    @Override
    public void onListenerConnected() {
        smsApp = Telephony.Sms.getDefaultSmsPackage(this);
        phoneApp = getSystemService(TelecomManager.class).getDefaultDialerPackage();
        mailApps.clear();
        for (ResolveInfo r : getPackageManager().queryIntentActivities(new Intent(Intent.ACTION_SENDTO, Uri.parse("mailto:")), 0)) {
            mailApps.add(r.activityInfo.packageName);
        }
        active.clear();
        StatusBarNotification[] now = getActiveNotifications();
        if (now != null) {
            for (StatusBarNotification n : now) {
                add(n);
            }
        }
        count();
    }

    @Override
    public void onListenerDisconnected() {
        active.clear();
        counts = NONE;
    }

    @Override
    public void onNotificationPosted(StatusBarNotification n) {
        add(n);
        count();
    }

    @Override
    public void onNotificationRemoved(StatusBarNotification n) {
        active.delete(n.getKey().hashCode());
        count();
    }

    private void add(StatusBarNotification s) {
        int key = s.getKey().hashCode(), kind = kind(s.getPackageName(), s.getNotification());
        if (kind == OTHER) {
            active.delete(key);
            return;
        }
        boolean summary = (s.getNotification().flags & Notification.FLAG_GROUP_SUMMARY) != 0;
        active.put(key, (long) s.getGroupKey().hashCode() << 3 | (summary ? SUMMARY : 0) | kind);
    }

    private int kind(String app, Notification n) {
        if ((n.flags & (Notification.FLAG_ONGOING_EVENT | Notification.FLAG_FOREGROUND_SERVICE)) != 0) {
            return OTHER;
        }
        String category = n.category == null ? "" : n.category;
        if (category.equals(Notification.CATEGORY_MISSED_CALL) || category.isEmpty() && app.equals(phoneApp)) {
            return CALL;
        }
        if (category.equals(Notification.CATEGORY_EMAIL) || mailApps.contains(app)) {
            return MAIL;
        }
        String style = n.extras.getString(Notification.EXTRA_TEMPLATE, "");
        boolean message = category.equals(Notification.CATEGORY_MESSAGE)
                || style.endsWith("MessagingStyle")
                || category.isEmpty() && app.equals(smsApp)
                || canReply(n);
        return message ? MESSAGE : OTHER;
    }

    /** A chat can be answered from its notification; a like or an offer cannot. */
    private static boolean canReply(Notification n) {
        if (n.actions != null) {
            for (Notification.Action a : n.actions) {
                RemoteInput[] inputs = a.getRemoteInputs();
                if (inputs != null) {
                    for (RemoteInput i : inputs) {
                        if (i.getAllowFreeFormInput()) {
                            return true;
                        }
                    }
                }
            }
        }
        return false;
    }

    /** A group's summary repeats its members, so it counts only when alone. */
    private void count() {
        int[] next = new int[4];
        for (int i = 0; i < active.size(); i++) {
            long v = active.valueAt(i);
            if ((v & SUMMARY) == 0 || !hasMember(v >> 3)) {
                next[(int) (v & 3)]++;
            }
        }
        counts = next;
    }

    private boolean hasMember(long group) {
        for (int i = 0; i < active.size(); i++) {
            long v = active.valueAt(i);
            if (v >> 3 == group && (v & SUMMARY) == 0) {
                return true;
            }
        }
        return false;
    }
}
