package io.github.kyr4l.ecam;

import android.content.Context;
import android.content.SharedPreferences;

/** The user's settings: plain numbers, stored under the key's lower-case name. */
final class Config {
    enum Key {
        // The native half reads these by position: keep in sync with config() in lib.rs.
        SIZE(100, 60, 100), COLUMNS(0, 0, 4),
        DIAL1(1, 0, 7), DIAL2(2, 0, 7), DIAL3(3, 0, 7), DIAL4(7, 0, 7), DIAL5(0, 0, 7), DIAL6(0, 0, 7),
        BAR_BATTERY(1), BAR_POWER(1), BAR_MEMORY(1), BAR_STORAGE(1), MESSAGES(1), FOOTER(1),
        THEME(0, 0, 3), BRIGHTNESS(100, 40, 100), WEIGHT(1, 0, 2),
        BAT_LOW(15, 5, 50), BAT_HOT(43, 30, 50), STORAGE_HIGH(90, 70, 98), VPN_ALERT(1), QUIET(1),
        MEMO_CALLS(1), MEMO_MESSAGES(1), MEMO_MAIL(1), MEMO_VPN(1), MEMO_ALARM(1),
        // Only used in Java.
        TOP(0, 0, 70), HEIGHT(100, 25, 100), GREY(0), SHIFT(1), LOCK_SCREEN(1), PERIOD(2, 1, 10), DEMO(0, 0, 3);

        final int normal, min, max;

        Key(int normal) {
            this(normal, 0, 1);
        }

        Key(int normal, int min, int max) {
            this.normal = normal;
            this.min = min;
            this.max = max;
        }
    }

    private static final Key[] KEYS = Key.values();

    final int[] values = new int[KEYS.length];
    private final SharedPreferences store;

    Config(Context context) {
        store = context.getSharedPreferences("ecam", Context.MODE_PRIVATE);
        load();
    }

    /** Returns whether anything differs from before. */
    boolean load() {
        boolean changed = false;
        for (Key k : KEYS) {
            int v = Math.max(k.min, Math.min(k.max, store.getInt(name(k), k.normal)));
            changed |= v != values[k.ordinal()];
            values[k.ordinal()] = v;
        }
        return changed;
    }

    int get(Key k) {
        return values[k.ordinal()];
    }

    boolean on(Key k) {
        return get(k) != 0;
    }

    void set(Key k, int value) {
        values[k.ordinal()] = value;
        store.edit().putInt(name(k), value).apply();
    }

    void reset() {
        store.edit().clear().apply();
        for (Key k : KEYS) {
            values[k.ordinal()] = k.normal;
        }
    }

    private static String name(Key k) {
        return k.name().toLowerCase(java.util.Locale.ROOT);
    }
}
