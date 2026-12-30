package io.sadrana.app;

import android.app.AlarmManager;
import android.app.Notification;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.graphics.drawable.Icon;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.os.SystemClock;

/** שומר על סדרנא פעילה כשהמסך סגור: אוטומציות, מעקב אחר תיקיות ותזכורות. */
public class CoreService extends Service {
    private static volatile CoreService me;

    static void start(Context c) {
        try {
            Intent i = new Intent(c, CoreService.class);
            if (Build.VERSION.SDK_INT >= 26 && Tools.prefs().getBoolean("keep", true)) c.startForegroundService(i);
            else c.startService(i);
        } catch (IllegalStateException e) {
            // המערכת אינה מאפשרת הפעלה מהרקע כעת; השירות יעלה בפתיחה הבאה
        }
    }

    static void quit(Context c) {
        c.stopService(new Intent(c, CoreService.class));
    }

    static void refresh(long delay) {
        new Handler(Looper.getMainLooper()).postDelayed(() -> {
            CoreService s = me;
            if (s != null) s.show();
        }, delay);
    }

    /** במצב חיסכון המכשיר ישן; פעימה קצרה מאפשרת לאוטומציות ולתזכורות לפעול בזמן. */
    static void tick(Context c) {
        PowerManager.WakeLock w = ((PowerManager) c.getSystemService(POWER_SERVICE)).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "sadrana:tick");
        w.acquire(25000);
        if (me != null) me.alarm();
    }

    private void alarm() {
        ((AlarmManager) getSystemService(ALARM_SERVICE)).setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, SystemClock.elapsedRealtime() + 15 * 60000, beat());
    }

    private PendingIntent beat() {
        return PendingIntent.getBroadcast(this, 4, new Intent(this, Inner.class).setAction("tick"), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    @Override
    public void onCreate() {
        super.onCreate();
        me = this;
        show();
        alarm();
        Core.pool.execute(() -> {
            Core.ensure();
            refresh(0);
        });
    }

    @Override
    public int onStartCommand(Intent i, int f, int id) {
        String a = i == null || i.getAction() == null ? "" : i.getAction();
        show();
        if (a.equals("pause")) Core.pool.execute(() -> {
            Core.ensure();
            Core.tell("pause", "{}");
            refresh(0);
        });
        if (a.equals("quit")) {
            android.app.Activity x = Tools.front.get();
            if (x != null) x.finishAndRemoveTask();
            stopSelf();
        }
        return START_STICKY;
    }

    private Notification.Action action(int icon, int text, PendingIntent p) {
        return new Notification.Action.Builder(Icon.createWithResource(this, icon), getString(text), p).build();
    }

    private PendingIntent self(String a) {
        return PendingIntent.getService(this, a.hashCode(), new Intent(this, CoreService.class).setAction(a), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    @SuppressWarnings("deprecation")
    private void show() {
        if (!Tools.prefs().getBoolean("keep", true)) {
            stopForeground(true);
            return;
        }
        boolean off = Core.ready() && "true".equals(Core.setting("automations_paused"));
        Notification.Builder b = Tools.note(this, "on").setContentTitle(getString(R.string.on)).setContentText(getString(off ? R.string.off_text : R.string.on_text)).setOngoing(true).setShowWhen(false);
        if (Tools.prefs().getBoolean("quick_notice", false)) b.addAction(action(R.drawable.ic_search, R.string.quick, PendingIntent.getActivity(this, 2, new Intent(this, QuickActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_IMMUTABLE)));
        b.addAction(action(off ? R.drawable.ic_play : R.drawable.ic_pause, off ? R.string.resume : R.string.pause, self("pause"))).addAction(action(R.drawable.ic_quit, R.string.quit, self("quit")));
        try {
            if (Build.VERSION.SDK_INT >= 34) startForeground(1, b.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
            else startForeground(1, b.build());
        } catch (IllegalStateException e) {
            ((NotificationManager) getSystemService(NOTIFICATION_SERVICE)).notify(1, b.build());
        }
    }

    @Override
    public void onDestroy() {
        me = null;
        ((AlarmManager) getSystemService(ALARM_SERVICE)).cancel(beat());
        Core.pool.execute(Core::shutdown);
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent i) {
        return null;
    }
}
