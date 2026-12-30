package io.sadrana.app;

import android.app.Application;

public class Main extends Application {
    @Override
    public void onCreate() {
        super.onCreate();
        Core.app = this;
        Tools.channels(this);
    }
}
