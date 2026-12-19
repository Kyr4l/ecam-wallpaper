package io.github.kyr4l.ecam;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Rect;
import android.graphics.Typeface;
import android.os.SystemClock;

/** Owns the native half and draws its picture; shared by the wallpaper and the preview. */
final class Painter {
    /** Where the display has been moved to, in pixels, against burn-in. */
    private static final int[] SHIFT_X = {0, 2, 4, 2, 0, -2, -4, -2}, SHIFT_Y = {0, 2, 0, -2, -4, -2, 0, 2};
    private static final int REACH = 4;

    final Config config;
    private final Paint shapes = new Paint();
    private final Paint text = new Paint(Paint.ANTI_ALIAS_FLAG | Paint.SUBPIXEL_TEXT_FLAG);
    private long state = Native.create();
    private int width, height, first, last, shift;

    private float[] points = {}, places = {};
    private int[] colors = {}, spans = {};
    private short[] indices = {};
    private char[] chars = {};

    Painter(Context context, Config config) {
        this.config = config;
        text.setTypeface(Typeface.createFromAsset(context.getAssets(), "B612Mono-Regular.ttf"));
        configure();
    }

    void close() {
        Native.destroy(state);
        state = 0;
    }

    /** Call after any change of the settings. */
    void configure() {
        Native.configure(state, config.values);
    }

    /** Places the display between the system bars of a screen of this size. */
    void place(int width, int height, int topInset, int bottomInset) {
        this.width = width;
        this.height = height;
        int usable = Math.max(1, height - topInset - bottomInset - 2 * REACH);
        first = topInset + REACH + usable * config.get(Config.Key.TOP) / 100;
        last = Math.min(topInset + REACH + usable, first + usable * config.get(Config.Key.HEIGHT) / 100);
    }

    /** Returns whether the picture must be redrawn. */
    boolean update(long[] readings) {
        return Native.update(state, readings, config.get(Config.Key.DEMO));
    }

    /** Moves the display every other minute; returns whether it did. */
    boolean shift() {
        int now = config.on(Config.Key.SHIFT) ? (int) (SystemClock.elapsedRealtime() / 120_000 % SHIFT_X.length) : 0;
        boolean moved = now != shift;
        shift = now;
        return moved;
    }

    /** The part of the screen that a change of the readings can touch. */
    void area(Rect out) {
        out.set(0, first - REACH, width, last + REACH);
    }

    void draw(Canvas canvas, boolean blank) {
        canvas.drawColor(config.on(Config.Key.GREY) ? 0xff12181c : Color.BLACK);
        if (blank || state == 0 || width == 0) {
            return;
        }
        long sizes = Native.build(state, width, first, last);
        if (sizes == 0) {
            return;
        }
        int vertices = (int) (sizes >>> 48), corners = (int) (sizes >>> 32 & 0xffff);
        int runs = (int) (sizes >>> 16 & 0xffff), length = (int) (sizes & 0xffff);
        // The arrays only grow, so a steady picture allocates nothing here.
        if (colors.length < vertices) {
            points = new float[vertices * 2];
            colors = new int[vertices];
        }
        if (indices.length < corners) {
            indices = new short[corners];
        }
        if (places.length < runs * 3) {
            places = new float[runs * 3];
            spans = new int[runs * 3];
        }
        if (chars.length < length) {
            chars = new char[length];
        }
        Native.copy(state, points, colors, indices, places, spans, chars);
        canvas.translate(SHIFT_X[shift], SHIFT_Y[shift]);
        canvas.drawVertices(Canvas.VertexMode.TRIANGLES, vertices * 2, points, 0, null, 0, colors, 0, indices, 0, corners, shapes);
        for (int i = 0; i < runs * 3; i += 3) {
            text.setColor(spans[i + 2]);
            text.setTextSize(places[i + 2]);
            canvas.drawText(chars, spans[i], spans[i + 1], places[i], places[i + 1], text);
        }
    }
}
