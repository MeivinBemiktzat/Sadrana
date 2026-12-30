package io.sadrana.app;

import android.os.Bundle;
import android.view.Gravity;
import android.widget.FrameLayout;
import java.lang.ref.WeakReference;

/** חלון החיפוש המהיר: נפתח מעל כל אפליקציה מהאריח, מההתראה או מקיצור הדרך. */
public class QuickActivity extends Page {
    @Override
    String path() {
        return "/quick";
    }

    @Override
    protected void onCreate(Bundle b) {
        Tools.quick = new WeakReference<>(this);
        super.onCreate(b);
        CoreService.start(this);
        float d = getResources().getDisplayMetrics().density;
        FrameLayout.LayoutParams p = new FrameLayout.LayoutParams(Math.min(getResources().getDisplayMetrics().widthPixels, (int) (640 * d)), (int) (430 * d), Gravity.TOP | Gravity.CENTER_HORIZONTAL);
        web.setLayoutParams(p);
        box.setOnClickListener(v -> finish());
    }

    @Override
    void bars(boolean dark) {
        web.setBackgroundColor(dark ? 0xff141b1d : 0xfff4f7f6);
    }

    @Override
    protected void onStop() {
        super.onStop();
        if (!isFinishing()) finish();
    }
}
