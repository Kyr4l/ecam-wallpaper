package io.github.kyr4l.ecam;

import android.app.ActivityManager;
import android.app.AlarmManager;
import android.app.NotificationManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.net.ConnectivityManager;
import android.net.Network;
import android.net.NetworkCapabilities;
import android.net.TrafficStats;
import android.os.BatteryManager;
import android.os.Environment;
import android.os.Handler;
import android.os.PowerManager;
import android.os.StatFs;
import android.os.SystemClock;
import android.provider.Settings;
import android.telephony.CellSignalStrength;
import android.telephony.SignalStrength;
import android.telephony.TelephonyManager;
import java.util.Calendar;

/** Reads what an ordinary app may know about the phone, only between start and stop. */
final class Readings {
    final long[] values = new long[Native.COUNT];

    private final Context context;
    private final Handler handler;
    private final PowerManager power;
    private final BatteryManager battery;
    private final ActivityManager activities;
    private final ConnectivityManager network;
    private final NotificationManager notifications;
    private final AlarmManager alarms;
    private final TelephonyManager phone;
    private final ActivityManager.MemoryInfo memory = new ActivityManager.MemoryInfo();

    /** When the slower readings are due again. */
    private long nextPower, nextRare;
    private long millivolts;
    /** Some phones report current in mA instead of the documented µA. */
    private boolean microamps;
    private long lastTime, lastRx, lastTx;

    private final BroadcastReceiver batteryChanged = new BroadcastReceiver() {
        @Override
        public void onReceive(Context c, Intent i) {
            readBattery(i);
        }
    };

    private final ConnectivityManager.NetworkCallback networkChanged = new ConnectivityManager.NetworkCallback() {
        @Override
        public void onCapabilitiesChanged(Network n, NetworkCapabilities c) {
            set(Native.WIFI, c.hasTransport(NetworkCapabilities.TRANSPORT_WIFI));
            set(Native.MOBILE, c.hasTransport(NetworkCapabilities.TRANSPORT_CELLULAR));
            set(Native.VPN, c.hasTransport(NetworkCapabilities.TRANSPORT_VPN));
        }

        @Override
        public void onLost(Network n) {
            values[Native.WIFI] = values[Native.MOBILE] = values[Native.VPN] = 0;
        }
    };

    Readings(Context context, Handler handler) {
        this.context = context;
        this.handler = handler;
        power = context.getSystemService(PowerManager.class);
        battery = context.getSystemService(BatteryManager.class);
        activities = context.getSystemService(ActivityManager.class);
        network = context.getSystemService(ConnectivityManager.class);
        notifications = context.getSystemService(NotificationManager.class);
        alarms = context.getSystemService(AlarmManager.class);
        phone = context.getSystemService(TelephonyManager.class);
        values[Native.THERMAL] = values[Native.ALARM] = -1;
    }

    private void set(int slot, boolean on) {
        values[slot] = on ? 1 : 0;
    }

    void start() {
        nextPower = nextRare = lastTime = 0;
        // The broadcast is sticky, so the current state comes back at once.
        Intent now = context.registerReceiver(batteryChanged, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        if (now != null) {
            readBattery(now);
        }
        NetworkCapabilities c = network.getNetworkCapabilities(network.getActiveNetwork());
        if (c != null) {
            networkChanged.onCapabilitiesChanged(null, c);
        } else {
            networkChanged.onLost(null);
        }
        network.registerDefaultNetworkCallback(networkChanged, handler);
    }

    void stop() {
        context.unregisterReceiver(batteryChanged);
        network.unregisterNetworkCallback(networkChanged);
    }

    private void readBattery(Intent i) {
        int scale = Math.max(1, i.getIntExtra(BatteryManager.EXTRA_SCALE, 100));
        values[Native.BAT_PERCENT] = i.getIntExtra(BatteryManager.EXTRA_LEVEL, 0) * 100L / scale;
        values[Native.BAT_TEMP] = i.getIntExtra(BatteryManager.EXTRA_TEMPERATURE, 0);
        set(Native.CHARGING, i.getIntExtra(BatteryManager.EXTRA_STATUS, 0) == BatteryManager.BATTERY_STATUS_CHARGING);
        set(Native.PLUGGED, i.getIntExtra(BatteryManager.EXTRA_PLUGGED, 0) != 0);
        int health = i.getIntExtra(BatteryManager.EXTRA_HEALTH, 0);
        set(Native.BAT_HEALTHY, health <= BatteryManager.BATTERY_HEALTH_GOOD || health == BatteryManager.BATTERY_HEALTH_COLD);
        int volts = i.getIntExtra(BatteryManager.EXTRA_VOLTAGE, 0);
        // Documented as mV, but some phones send whole volts; then assume a typical cell.
        millivolts = volts >= 1000 ? volts : 3850;
    }

    void read() {
        long now = SystemClock.elapsedRealtime();
        values[Native.UPTIME] = now / 60_000;

        float headroom = power.getThermalHeadroom(0);
        if (!Float.isNaN(headroom)) {
            values[Native.THERMAL] = Math.round(headroom * 100);
        }
        values[Native.THERMAL_STATUS] = power.getCurrentThermalStatus();
        set(Native.SAVER, power.isPowerSaveMode());

        activities.getMemoryInfo(memory);
        values[Native.MEM_TOTAL] = memory.totalMem >> 20;
        values[Native.MEM_USED] = (memory.totalMem - memory.availMem) >> 20;
        set(Native.MEM_LOW, memory.lowMemory);

        long rx = TrafficStats.getTotalRxBytes(), tx = TrafficStats.getTotalTxBytes();
        if (lastTime != 0 && now > lastTime) {
            values[Native.RX] = Math.max(0, rx - lastRx) * 1000 / (now - lastTime);
            values[Native.TX] = Math.max(0, tx - lastTx) * 1000 / (now - lastTime);
        }
        lastTime = now;
        lastRx = rx;
        lastTx = tx;

        values[Native.CALLS] = Unread.calls();
        values[Native.MESSAGES] = Unread.messages();
        values[Native.MAIL] = Unread.mails();

        if (now >= nextPower) {
            nextPower = now + 5_000;
            values[Native.SIGNAL] = signal();
            long current = Math.abs((long) battery.getIntProperty(BatteryManager.BATTERY_PROPERTY_CURRENT_NOW));
            // No phone draws 20 A, so a larger number can only be µA.
            microamps |= current > 20_000 && current != Integer.MAX_VALUE + 1L;
            long milliamps = current > Integer.MAX_VALUE ? 0 : microamps ? current / 1000 : current;
            values[Native.BAT_MILLIWATTS] = milliamps * millivolts / 1000;
        }
        if (now >= nextRare) {
            nextRare = now + 29_000;
            StatFs disk = new StatFs(Environment.getDataDirectory().getPath());
            values[Native.DISK_TOTAL] = disk.getTotalBytes() >> 20;
            values[Native.DISK_USED] = (disk.getTotalBytes() - disk.getAvailableBytes()) >> 20;
            values[Native.ALARM] = alarm();
            int filter = notifications.getCurrentInterruptionFilter();
            set(Native.DND, filter > NotificationManager.INTERRUPTION_FILTER_ALL);
            set(Native.BLUETOOTH, Settings.Global.getInt(context.getContentResolver(), Settings.Global.BLUETOOTH_ON, 0) != 0);
            set(Native.AIRPLANE, Settings.Global.getInt(context.getContentResolver(), Settings.Global.AIRPLANE_MODE_ON, 0) != 0);
        }
    }

    /** Mobile signal in dBm, or 0 if there is none. */
    private int signal() {
        SignalStrength s = phone.getSignalStrength();
        if (s != null) {
            for (CellSignalStrength cell : s.getCellSignalStrengths()) {
                int dbm = cell.getDbm();
                if (dbm < 0 && dbm > -200) {
                    return dbm;
                }
            }
        }
        return 0;
    }

    /** Next alarm in minutes after midnight, or -1 if none rings within a day. */
    private int alarm() {
        AlarmManager.AlarmClockInfo next = alarms.getNextAlarmClock();
        if (next == null || next.getTriggerTime() - System.currentTimeMillis() > 86_400_000) {
            return -1;
        }
        Calendar at = Calendar.getInstance();
        at.setTimeInMillis(next.getTriggerTime());
        return at.get(Calendar.HOUR_OF_DAY) * 60 + at.get(Calendar.MINUTE);
    }
}
