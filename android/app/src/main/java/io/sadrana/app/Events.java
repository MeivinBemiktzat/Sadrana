package io.sadrana.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/** הפעלה עם המכשיר, אם המשתמש ביקש, וחידוש הפעילות אחרי עדכון. */
public class Events extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        String a = String.valueOf(i.getAction());
        boolean boot = a.equals(Intent.ACTION_BOOT_COMPLETED) && Tools.prefs().getBoolean("autostart", false);
        if (boot || a.equals(Intent.ACTION_MY_PACKAGE_REPLACED) && Tools.prefs().getBoolean("keep", true)) CoreService.start(c);
    }
}
