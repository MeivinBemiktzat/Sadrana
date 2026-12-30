package io.sadrana.app;

import android.os.Bundle;
import android.view.Gravity;
import android.view.inputmethod.InputMethodManager;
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
        web.requestFocus();
    }

    /** המקלדת נפתחת מיד. הדף כבר ממקד את שדה החיפוש, אבל בלי מיקוד של הרכיב עצמו ההקלדה אינה מגיעה אליו. */
    @Override
    public void onWindowFocusChanged(boolean on) {
        super.onWindowFocusChanged(on);
        if (!on) return;
        web.requestFocus();
        web.postDelayed(() -> {
            web.requestFocus();
            ((InputMethodManager) getSystemService(INPUT_METHOD_SERVICE)).showSoftInput(web, InputMethodManager.SHOW_IMPLICIT);
        }, 350);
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
