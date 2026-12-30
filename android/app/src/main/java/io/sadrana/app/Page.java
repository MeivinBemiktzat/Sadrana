package io.sadrana.app;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Intent;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.View;
import android.view.WindowInsets;
import android.webkit.JavascriptInterface;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import java.util.HashMap;
import java.util.Map;
import org.json.JSONObject;

/** חלון הממשק. הדפים מגיעים מתוך האפליקציה והבקשות עוברות ישירות לליבה, בלי פתיחת פורט במכשיר. */
abstract class Page extends Activity {
    static final String HOST = "sadrana.localhost";
    static final String CSP = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src blob:; font-src 'self'; connect-src 'self'; form-action 'none'; base-uri 'none'";
    WebView web;
    FrameLayout box;

    abstract String path();

    @Override
    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        box = new FrameLayout(this);
        web = new WebView(this);
        box.addView(web);
        setContentView(box);
        if (Build.VERSION.SDK_INT >= 30) {
            getWindow().setDecorFitsSystemWindows(false);
            box.setOnApplyWindowInsetsListener((v, i) -> {
                Insets s = i.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                v.setPadding(s.left, s.top, s.right, s.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setSupportMultipleWindows(false);
        web.setBackgroundColor(Color.TRANSPARENT);
        web.addJavascriptInterface(new Bridge(), "SadranaNative");
        web.setWebViewClient(new WebViewClient() {
            @Override
            public WebResourceResponse shouldInterceptRequest(WebView v, WebResourceRequest r) {
                return serve(r.getUrl());
            }

            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
                return !HOST.equals(r.getUrl().getHost());
            }

            @Override
            public boolean onRenderProcessGone(WebView v, android.webkit.RenderProcessGoneDetail d) {
                recreate();
                return true;
            }
        });
        look();
        web.loadUrl("https://" + HOST + path());
    }

    boolean dark() {
        String t = Tools.prefs().getString("theme", "light");
        return t.equals("dark") || t.equals("system") && (getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK) == Configuration.UI_MODE_NIGHT_YES;
    }

    void look() {
        String f = Tools.prefs().getString("font", "normal");
        web.getSettings().setTextZoom(f.equals("small") ? 90 : f.equals("large") ? 114 : f.equals("huge") ? 130 : 100);
        bars(dark());
    }

    @SuppressWarnings("deprecation")
    void bars(boolean dark) {
        int bg = dark ? 0xff141b1d : 0xfff4f7f6;
        box.setBackgroundColor(bg);
        getWindow().setStatusBarColor(bg);
        int f = dark ? 0 : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR;
        if (Build.VERSION.SDK_INT >= 26) {
            getWindow().setNavigationBarColor(bg);
            if (!dark) f |= View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
        }
        getWindow().getDecorView().setSystemUiVisibility(f);
    }

    private WebResourceResponse serve(Uri u) {
        String p = u.getPath() == null ? "/" : u.getPath();
        Map<String, String> h = new HashMap<>();
        h.put("content-security-policy", CSP);
        if (HOST.equals(u.getHost())) {
            if (p.startsWith("/thumb/")) {
                Core.Reply r = Core.call(p, null);
                h.put("cache-control", "max-age=3600");
                return new WebResourceResponse(r.mime, null, r.status, r.status == 200 ? "OK" : "Error", h, new ByteArrayInputStream(r.body));
            }
            String n = p.equals("/") || p.equals("/quick") ? "index.html" : p.substring(1);
            try {
                String m = n.endsWith(".html") ? "text/html" : n.endsWith(".js") ? "text/javascript" : n.endsWith(".css") ? "text/css" : n.endsWith(".png") ? "image/png" : n.endsWith(".woff2") ? "font/woff2" : "application/octet-stream";
                return new WebResourceResponse(m, m.startsWith("text/") ? "utf-8" : null, 200, "OK", h, getAssets().open("ui/" + n));
            } catch (java.io.IOException e) {
                // נענה למטה
            }
        }
        // שום בקשה אינה יוצאת לרשת מתוך הממשק
        return new WebResourceResponse("text/plain", "utf-8", 404, "Not Found", h, new ByteArrayInputStream(new byte[0]));
    }

    class Bridge {
        @JavascriptInterface
        public void post(int id, String cmd, String body) {
            Core.pool.execute(() -> {
                Core.Reply r = Core.call("/api/" + cmd, body.getBytes(StandardCharsets.UTF_8));
                String s = JSONObject.quote(new String(r.body, StandardCharsets.UTF_8)).replace("\u2028", "\\u2028").replace("\u2029", "\\u2029");
                web.post(() -> web.evaluateJavascript("sadranaReply(" + id + "," + s + ")", null));
            });
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        web.evaluateJavascript("window.sadranaBack?sadranaBack():false", v -> {
            if ("true".equals(v)) return;
            if (web.canGoBack()) web.goBack();
            else leave();
        });
    }

    void leave() {
        finish();
    }

    @Override
    public void onRequestPermissionsResult(int c, String[] p, int[] g) {
        Core.pool.execute(() -> {
            if (Core.ready()) Core.tell("settings", "{}");
        });
    }

    @Override
    protected void onDestroy() {
        box.removeAllViews();
        web.destroy();
        super.onDestroy();
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        setIntent(i);
    }
}
