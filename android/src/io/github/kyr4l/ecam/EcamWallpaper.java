package io.github.kyr4l.ecam;

import android.app.KeyguardManager;
import android.app.WallpaperColors;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Canvas;
import android.graphics.Color;
import android.graphics.Insets;
import android.graphics.PixelFormat;
import android.graphics.Rect;
import android.os.Handler;
import android.os.Looper;
import android.service.wallpaper.WallpaperService;
import android.view.SurfaceHolder;
import android.view.WindowInsets;

/**
 * Draws with the plain software canvas: at one small redraw every few seconds a
 * GPU context would cost far more memory than it saves time. While the wallpaper
 * is hidden nothing is scheduled or registered at all.
 */
public final class EcamWallpaper extends WallpaperService {
    @Override
    public Engine onCreateEngine() {
        return new Display();
    }

    private final class Display extends Engine implements Runnable {
        private final Handler handler = new Handler(Looper.getMainLooper());
        private final Rect area = new Rect();
        private Readings readings;
        private Painter painter;
        /** Reading is true while visible and not blanked on the lock screen. */
        private boolean visible, reading, blank;
        private int width, height, top, bottom;

        private final BroadcastReceiver unlocked = new BroadcastReceiver() {
            @Override
            public void onReceive(Context c, Intent i) {
                wake();
            }
        };

        @Override
        public void onCreate(SurfaceHolder holder) {
            super.onCreate(holder);
            // Half the memory of the default format; the picture has few colours.
            holder.setFormat(PixelFormat.RGB_565);
            readings = new Readings(EcamWallpaper.this, handler);
            painter = new Painter(EcamWallpaper.this, new Config(EcamWallpaper.this));
        }

        @Override
        public void onDestroy() {
            onVisibilityChanged(false);
            painter.close();
            super.onDestroy();
        }

        @Override
        public void onVisibilityChanged(boolean now) {
            if (now == visible) {
                return;
            }
            visible = now;
            if (now) {
                registerReceiver(unlocked, new IntentFilter(Intent.ACTION_USER_PRESENT));
                wake();
            } else {
                unregisterReceiver(unlocked);
                sleep();
            }
        }

        private void wake() {
            boolean changed = painter.config.load();
            if (changed) {
                painter.configure();
            }
            boolean hide = !painter.config.on(Config.Key.LOCK_SCREEN) && getSystemService(KeyguardManager.class).isKeyguardLocked();
            changed |= hide != blank;
            blank = hide;
            if (hide) {
                sleep();
            } else if (!reading) {
                reading = true;
                readings.start();
                readings.read();
                changed |= painter.update(readings.values);
                handler.postDelayed(this, period());
            }
            if (changed) {
                draw(true);
            }
        }

        private void sleep() {
            if (reading) {
                reading = false;
                handler.removeCallbacks(this);
                readings.stop();
            }
        }

        private long period() {
            return painter.config.get(Config.Key.PERIOD) * 1000L;
        }

        @Override
        public void run() {
            readings.read();
            boolean moved = painter.shift();
            if (painter.update(readings.values) || moved) {
                draw(false);
            }
            handler.postDelayed(this, period());
        }

        @Override
        public void onSurfaceChanged(SurfaceHolder holder, int format, int w, int h) {
            width = w;
            height = h;
            draw(true);
        }

        @Override
        public void onSurfaceRedrawNeeded(SurfaceHolder holder) {
            draw(true);
        }

        @Override
        public void onApplyWindowInsets(WindowInsets insets) {
            Insets bars = insets.getInsetsIgnoringVisibility(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout());
            if (bars.top != top || bars.bottom != bottom) {
                top = bars.top;
                bottom = bars.bottom;
                draw(true);
            }
        }

        @Override
        public WallpaperColors onComputeColors() {
            return new WallpaperColors(Color.valueOf(Color.BLACK), null, null);
        }

        private void draw(boolean everything) {
            if (width == 0 || !getSurfaceHolder().getSurface().isValid()) {
                return;
            }
            painter.place(width, height, top, bottom);
            if (everything) {
                area.set(0, 0, width, height);
            } else {
                painter.area(area);
            }
            Canvas canvas = getSurfaceHolder().lockCanvas(area);
            if (canvas == null) {
                return;
            }
            try {
                painter.draw(canvas, blank);
            } finally {
                getSurfaceHolder().unlockCanvasAndPost(canvas);
            }
        }
    }
}
