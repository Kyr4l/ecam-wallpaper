package io.github.kyr4l.ecam;

/** The Rust half; see crates/ecam-android. Call from the main thread only. */
final class Native {
    /** Slots of the array given to {@link #update}. Keep in sync with phone() in lib.rs. */
    static final int THERMAL = 0, THERMAL_STATUS = 1, BAT_PERCENT = 2, BAT_TEMP = 3, BAT_MILLIWATTS = 4,
            CHARGING = 5, PLUGGED = 6, BAT_HEALTHY = 7, MEM_USED = 8, MEM_TOTAL = 9, MEM_LOW = 10,
            DISK_USED = 11, DISK_TOTAL = 12, WIFI = 13, MOBILE = 14, BLUETOOTH = 15, AIRPLANE = 16,
            SAVER = 17, RX = 18, TX = 19, UPTIME = 20, VPN = 21, DND = 22,
            CALLS = 23, MESSAGES = 24, MAIL = 25, ALARM = 26, SIGNAL = 27, COUNT = 28;

    static {
        System.loadLibrary("ecam");
    }

    static native long create();

    static native void destroy(long state);

    /** Takes {@link Config#values}. */
    static native void configure(long state, int[] values);

    /** Returns whether the picture must be redrawn. Demo 0 shows the real phone. */
    static native boolean update(long state, long[] values, int demo);

    /** Returns vertex, index, run and character counts in 16 bits each, or 0 without data. */
    static native long build(long state, float width, float top, float bottom);

    static native void copy(long state, float[] points, int[] colors, short[] indices, float[] places, int[] spans, char[] text);

    private Native() {}
}
