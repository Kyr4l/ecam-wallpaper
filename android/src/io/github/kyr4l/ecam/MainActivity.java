package io.github.kyr4l.ecam;

import android.app.Activity;
import android.app.WallpaperManager;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.res.ColorStateList;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.Rect;
import android.graphics.drawable.GradientDrawable;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.Gravity;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.WindowMetrics;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.SeekBar;
import android.widget.Switch;
import android.widget.TextView;
import io.github.kyr4l.ecam.Config.Key;
import java.util.function.IntFunction;

/** The settings, under a live picture of what they do. */
public final class MainActivity extends Activity {
    private static final int WHITE = 0xfff1f4f5, GREY = 0xffa9b5bb, CYAN = 0xff3fd8f5, GREEN = 0xff2fe35b, EDGE = 0xff4a565d;
    private static final String[] TABS = {"Place", "Gauges", "Look", "Alerts", "Memos"};
    private static final String[] DIALS = {"NONE", "THERMAL", "CPU CLK", "BAT TEMP", "BATTERY", "MEMORY", "STORAGE", "SIGNAL"};

    private final LinearLayout.LayoutParams wide = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT);
    private Config config;
    private Preview preview;
    private LinearLayout tabs, page;
    private ScrollView scroll;
    private int tab, slot;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (saved != null) {
            tab = saved.getInt("tab");
            slot = saved.getInt("slot");
        }
        config = new Config(this);
        LinearLayout root = column();
        root.setBackgroundColor(0xff0c1114);
        root.setFitsSystemWindows(true);

        preview = new Preview(this, config);
        LinearLayout.LayoutParams half = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1);
        half.setMargins(0, dp(8), 0, dp(8));
        root.addView(preview, half);

        LinearLayout top = new LinearLayout(this);
        top.setPadding(dp(16), 0, dp(16), 0);
        LinearLayout.LayoutParams grow = new LinearLayout.LayoutParams(0, dp(48), 1);
        top.addView(button("Set as wallpaper", true, () -> startActivity(new Intent(WallpaperManager.ACTION_CHANGE_LIVE_WALLPAPER)
                .putExtra(WallpaperManager.EXTRA_LIVE_WALLPAPER_COMPONENT, new ComponentName(this, EcamWallpaper.class)))), grow);
        LinearLayout.LayoutParams small = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, dp(48));
        small.leftMargin = dp(8);
        top.addView(button("Reset all", false, () -> new android.app.AlertDialog.Builder(this)
                .setMessage("Put every setting back to its default?")
                .setNegativeButton(android.R.string.cancel, null)
                .setPositiveButton("Reset", (d, w) -> {
                    config.reset();
                    changed();
                    show();
                }).show()), small);
        root.addView(top, wide);

        tabs = new LinearLayout(this);
        tabs.setPadding(dp(8), dp(4), dp(8), 0);
        root.addView(tabs, wide);
        page = column();
        page.setPadding(dp(20), dp(8), dp(20), dp(24));
        scroll = new ScrollView(this);
        scroll.addView(page);
        root.addView(scroll, new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, 0, 1));
        setContentView(root);
    }

    @Override
    protected void onSaveInstanceState(Bundle out) {
        super.onSaveInstanceState(out);
        out.putInt("tab", tab);
        out.putInt("slot", slot);
    }

    @Override
    protected void onStart() {
        super.onStart();
        preview.start();
    }

    /** Also runs on the way back from Android's notification access screen. */
    @Override
    protected void onResume() {
        super.onResume();
        show();
    }

    @Override
    protected void onStop() {
        preview.stop();
        super.onStop();
    }

    @Override
    protected void onDestroy() {
        preview.close();
        super.onDestroy();
    }

    private void changed() {
        preview.changed();
    }

    private void set(Key k, int value) {
        config.set(k, value);
        changed();
    }

    private void show() {
        tabs.removeAllViews();
        for (int i = 0; i < TABS.length; i++) {
            int index = i;
            Button b = button(TABS[i], false, () -> {
                tab = index;
                show();
                scroll.scrollTo(0, 0);
            });
            b.setBackground(null);
            b.setTextColor(i == tab ? CYAN : GREY);
            b.setSelected(i == tab);
            tabs.addView(b, new LinearLayout.LayoutParams(0, dp(48), 1));
        }
        page.removeAllViews();
        switch (tab) {
            case 0 -> place();
            case 1 -> gauges();
            case 2 -> look();
            case 3 -> alerts();
            default -> memos();
        }
    }

    private void place() {
        slider("Height", Key.HEIGHT, 1, v -> v + " %");
        slider("Vertical position", Key.TOP, 1, v -> v == 0 ? "TOP" : v + " %");
        slider("Width", Key.SIZE, 1, v -> v + " %");
        note("The display fills the height you give it: gauges grow and more rows appear. At 100 % it runs behind your clock and icons; lower it to end above them.");
        toggle("Messages and memos", Key.MESSAGES);
        toggle("Network line", Key.FOOTER);
        toggle("Show on lock screen", Key.LOCK_SCREEN);
    }

    private void gauges() {
        int first = Key.DIAL1.ordinal();
        String[] slots = new String[6];
        for (int i = 0; i < slots.length; i++) {
            slots[i] = (i + 1) + " " + DIALS[config.values[first + i]];
        }
        title("Gauge to change");
        choices(slots, 2, i -> i == slot, i -> {
            slot = i;
            show();
        });
        title("Gauge " + (slot + 1) + " shows");
        Key key = Key.values()[first + slot];
        choices(DIALS, 3, i -> i == config.get(key), i -> {
            set(key, i);
            show();
        });
        title("Gauges per row");
        pick(Key.COLUMNS, new String[] {"AUTO", "2", "3", "4"}, 0, 2, 3, 4);
        title("Bars");
        toggle("Battery", Key.BAR_BATTERY);
        toggle("Power", Key.BAR_POWER);
        toggle("Memory", Key.BAR_MEMORY);
        toggle("Storage", Key.BAR_STORAGE);
    }

    private void look() {
        title("Colours");
        pick(Key.THEME, new String[] {"ECAM", "CRT", "ICE", "NIGHT"}, 0, 1, 2, 3);
        slider("Brightness", Key.BRIGHTNESS, 5, v -> v + " %");
        title("Lines");
        pick(Key.WEIGHT, new String[] {"THIN", "NORMAL", "BOLD"}, 0, 1, 2);
        toggle("Grey background", Key.GREY);
        toggle("Shift slowly against burn-in", Key.SHIFT);
        title("Refresh every");
        pick(Key.PERIOD, new String[] {"1 S", "2 S", "5 S", "10 S"}, 1, 2, 5, 10);
        note("A slower refresh uses less battery. Amber and red are the same in every colour set, so an alert always looks like one.");
    }

    private void alerts() {
        slider("Battery low at", Key.BAT_LOW, 1, v -> v + " %");
        slider("Battery hot at", Key.BAT_HOT, 1, v -> v + " °C");
        slider("Storage full at", Key.STORAGE_HIGH, 1, v -> v + " %");
        toggle("Alert when the VPN drops", Key.VPN_ALERT);
        toggle("Hold cautions in Do Not Disturb", Key.QUIET);
        note("Warnings always show. Held cautions are still counted on the display. A dropped VPN is reported for 10 minutes.");
        title("Data shown");
        pick(Key.DEMO, new String[] {"LIVE", "NORMAL", "CAUTION", "WARNING"}, 0, 1, 2, 3);
        note("All but LIVE are made-up examples, on the wallpaper too.");
    }

    private void memos() {
        boolean allowed = Unread.allowed(this);
        if (!allowed) {
            page.addView(button("Allow notification access", true, () -> startActivity(new Intent(Settings.ACTION_NOTIFICATION_LISTENER_DETAIL_SETTINGS)
                    .putExtra(Settings.EXTRA_NOTIFICATION_LISTENER_COMPONENT_NAME, Unread.name(this).flattenToString()))), wide);
        }
        note(allowed ? "Notification access is on." : "Calls, messages and mail need notification access.");
        toggle("Missed calls", Key.MEMO_CALLS);
        toggle("Unread messages", Key.MEMO_MESSAGES);
        toggle("Unread mail", Key.MEMO_MAIL);
        toggle("VPN", Key.MEMO_VPN);
        toggle("Next alarm", Key.MEMO_ALARM);
        note("Chat apps are recognised by themselves. ECAM counts chats with an unread notification and never reads names or text; it has no internet access. A notification you swipe away is no longer counted.");
    }

    // ---- building blocks --------------------------------------------------

    private interface Pick {
        void pick(int index);
    }

    private int dp(float v) {
        return Math.round(v * getResources().getDisplayMetrics().density);
    }

    private LinearLayout column() {
        LinearLayout l = new LinearLayout(this);
        l.setOrientation(LinearLayout.VERTICAL);
        return l;
    }

    private TextView text(String s, float size, int color) {
        TextView t = new TextView(this);
        t.setText(s);
        t.setTextSize(size);
        t.setTextColor(color);
        return t;
    }

    private void title(String s) {
        TextView t = text(s, 16, WHITE);
        t.setPadding(0, dp(14), 0, dp(6));
        page.addView(t, wide);
    }

    private void note(String s) {
        TextView t = text(s, 14, GREY);
        t.setPadding(0, dp(10), 0, dp(6));
        page.addView(t, wide);
    }

    private Button button(String s, boolean on, Runnable action) {
        Button b = new Button(this);
        b.setText(s);
        b.setAllCaps(false);
        b.setTextSize(14);
        b.setTextColor(on ? WHITE : GREY);
        b.setPadding(dp(4), 0, dp(4), 0);
        b.setMinWidth(0);
        b.setMinimumWidth(0);
        b.setStateListAnimator(null);
        GradientDrawable back = new GradientDrawable();
        back.setCornerRadius(dp(6));
        back.setColor(on ? 0xff10323a : Color.TRANSPARENT);
        back.setStroke(dp(1.5f), on ? CYAN : EDGE);
        b.setBackground(back);
        b.setSingleLine(true);
        b.setOnClickListener(v -> action.run());
        return b;
    }

    private void choices(String[] names, int perRow, java.util.function.IntPredicate on, Pick pick) {
        LinearLayout row = null;
        for (int i = 0; i < names.length; i++) {
            if (i % perRow == 0) {
                row = new LinearLayout(this);
                page.addView(row, wide);
            }
            int index = i;
            Button b = button(names[i], on.test(i), () -> pick.pick(index));
            b.setSelected(on.test(i));
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, dp(48), 1);
            p.setMargins(dp(3), dp(3), dp(3), dp(3));
            row.addView(b, p);
        }
        // Keeps the last row's buttons as wide as the others.
        for (int i = names.length; i % perRow != 0; i++) {
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(0, 1, 1);
            p.setMargins(dp(3), 0, dp(3), 0);
            row.addView(new View(this), p);
        }
    }

    private void pick(Key k, String[] names, int... values) {
        choices(names, names.length, i -> values[i] == config.get(k), i -> {
            set(k, values[i]);
            show();
        });
    }

    private void toggle(String name, Key k) {
        Switch s = new Switch(this);
        s.setText(name);
        s.setTextSize(16);
        s.setTextColor(WHITE);
        s.setMinHeight(dp(48));
        s.setChecked(config.on(k));
        s.setOnCheckedChangeListener((v, on) -> set(k, on ? 1 : 0));
        page.addView(s, wide);
    }

    private void slider(String name, Key k, int step, IntFunction<String> format) {
        LinearLayout row = new LinearLayout(this);
        row.setPadding(0, dp(12), 0, 0);
        row.addView(text(name, 16, WHITE), new LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1));
        TextView value = text(format.apply(config.get(k)), 16, GREEN);
        value.setGravity(Gravity.END);
        row.addView(value);
        page.addView(row, wide);
        SeekBar bar = new SeekBar(this);
        bar.setContentDescription(name);
        bar.setMin(k.min / step);
        bar.setMax(k.max / step);
        bar.setProgress(config.get(k) / step);
        bar.setProgressTintList(ColorStateList.valueOf(CYAN));
        bar.setThumbTintList(ColorStateList.valueOf(CYAN));
        bar.setMinimumHeight(dp(40));
        bar.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            @Override
            public void onProgressChanged(SeekBar b, int v, boolean user) {
                if (user) {
                    set(k, v * step);
                    value.setText(format.apply(v * step));
                }
            }

            @Override
            public void onStartTrackingTouch(SeekBar b) {}

            @Override
            public void onStopTrackingTouch(SeekBar b) {}
        });
        page.addView(bar, wide);
    }

    /** The whole screen in small, drawn by the same code as the wallpaper. */
    private static final class Preview extends View implements Runnable {
        private final Handler handler = new Handler(Looper.getMainLooper());
        private final Painter painter;
        private final Readings readings;
        private final int width, height, top, bottom;

        Preview(Activity activity, Config config) {
            super(activity);
            painter = new Painter(activity, config);
            readings = new Readings(activity, handler);
            WindowMetrics m = activity.getWindowManager().getMaximumWindowMetrics();
            Rect b = m.getBounds();
            Insets bars = m.getWindowInsets().getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            width = b.width();
            height = b.height();
            top = bars.top;
            bottom = bars.bottom;
            setContentDescription("Preview of the wallpaper");
        }

        void start() {
            readings.start();
            run();
        }

        void stop() {
            handler.removeCallbacks(this);
            readings.stop();
        }

        void close() {
            painter.close();
        }

        void changed() {
            painter.configure();
            painter.update(readings.values);
            invalidate();
        }

        @Override
        public void run() {
            readings.read();
            if (painter.update(readings.values)) {
                invalidate();
            }
            handler.postDelayed(this, 2000);
        }

        @Override
        protected void onDraw(Canvas canvas) {
            float scale = Math.min(getWidth() / (float) width, getHeight() / (float) height);
            canvas.translate((getWidth() - width * scale) / 2, 0);
            canvas.scale(scale, scale);
            canvas.clipRect(0, 0, width, height);
            painter.place(width, height, top, bottom);
            painter.draw(canvas, false);
        }
    }
}
