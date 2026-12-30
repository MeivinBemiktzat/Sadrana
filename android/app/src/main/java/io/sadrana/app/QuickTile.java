package io.sadrana.app;

import android.annotation.SuppressLint;
import android.app.PendingIntent;
import android.content.Intent;
import android.os.Build;
import android.service.quicksettings.TileService;

public class QuickTile extends TileService {
    @Override
    @SuppressLint("StartActivityAndCollapseDeprecated")
    public void onClick() {
        Runnable r = () -> {
            Intent i = new Intent(this, QuickActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            if (Build.VERSION.SDK_INT >= 34) startActivityAndCollapse(PendingIntent.getActivity(this, 5, i, PendingIntent.FLAG_IMMUTABLE));
            else startActivityAndCollapse(i);
        };
        if (isLocked()) unlockAndRun(r);
        else r.run();
    }
}
