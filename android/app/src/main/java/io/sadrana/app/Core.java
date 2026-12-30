package io.sadrana.app;

import android.content.Context;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/** הליבה (Rust). כל הלוגיקה שם; כאן רק הפעלה, בקשות והפניה של פעולות מערכת. */
public final class Core {
    static volatile Context app;
    static final ExecutorService pool = Executors.newCachedThreadPool();
    private static volatile boolean ready;
    private static volatile String error = "";

    static {
        System.loadLibrary("sadrana");
    }

    static native String start(String data, String engine, String tmp, String folders);
    static native byte[] request(String path, byte[] body);
    static native void tell(String kind, String json);
    static native String setting(String key);
    static native void stop();

    /** מפעיל את הליבה אם אינה פועלת. נקרא תמיד מחוץ לתהליכון הראשי. */
    static synchronized void ensure() {
        if (ready) return;
        Context c = app;
        error = start(c.getNoBackupFilesDir() + "/data", c.getApplicationInfo().nativeLibraryDir, c.getCacheDir().getPath(), Tools.folders());
        ready = error.isEmpty();
    }

    static boolean ready() {
        return ready;
    }

    static synchronized void shutdown() {
        if (!ready) return;
        ready = false;
        stop();
    }

    static class Reply {
        int status;
        String mime;
        byte[] body;
    }

    static Reply call(String path, byte[] body) {
        ensure();
        Reply r = new Reply();
        if (!ready) {
            r.status = 200;
            r.mime = "application/json";
            r.body = ("{\"error\":" + org.json.JSONObject.quote(error) + "}").getBytes(StandardCharsets.UTF_8);
            return r;
        }
        byte[] b = request(path, body);
        r.status = (b[0] & 255) << 8 | (b[1] & 255);
        int n = b[2] & 255;
        r.mime = new String(b, 3, n, StandardCharsets.UTF_8);
        r.body = java.util.Arrays.copyOfRange(b, 3 + n, b.length);
        return r;
    }

    /* נקראות מתוך הליבה */
    public static String text(String op, String a, String b) throws Exception {
        return Tools.text(op, a, b);
    }

    public static byte[] bytes(String op, byte[] d) throws Exception {
        return Tools.bytes(op, d);
    }
}
