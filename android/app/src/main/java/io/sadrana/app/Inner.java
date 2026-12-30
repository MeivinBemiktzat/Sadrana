package io.sadrana.app;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInstaller;

public class Inner extends BroadcastReceiver {
    @Override
    public void onReceive(Context c, Intent i) {
        switch (String.valueOf(i.getAction())) {
            case "tick": CoreService.tick(c); break;
            case "installed":
                int s = i.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE);
                if (s == PackageInstaller.STATUS_PENDING_USER_ACTION && i.getParcelableExtra(Intent.EXTRA_INTENT) instanceof Intent x) c.startActivity(x.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
                else if (s != PackageInstaller.STATUS_SUCCESS && s != PackageInstaller.STATUS_FAILURE_ABORTED) MainActivity.tell("error", "{\"text\":\"התקנת העדכון נכשלה\"}");
                break;
            default:
        }
    }
}
