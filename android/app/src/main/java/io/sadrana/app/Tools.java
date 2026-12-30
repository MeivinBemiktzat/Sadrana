package io.sadrana.app;

import android.Manifest;
import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.StatusBarManager;
import android.content.ActivityNotFoundException;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageManager;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.drawable.Icon;
import android.media.AudioFormat;
import android.media.AudioRecord;
import android.media.MediaRecorder;
import android.net.Uri;
import android.os.Build;
import android.os.Environment;
import android.os.PowerManager;
import android.os.storage.StorageManager;
import android.os.storage.StorageVolume;
import android.provider.DocumentsContract;
import android.provider.Settings;
import android.security.keystore.KeyGenParameterSpec;
import android.security.keystore.KeyProperties;
import android.webkit.MimeTypeMap;
import androidx.core.content.FileProvider;
import com.googlecode.tesseract.android.TessBaseAPI;
import java.io.ByteArrayOutputStream;
import java.io.DataOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.nio.ByteBuffer;
import java.nio.ByteOrder;
import java.nio.charset.StandardCharsets;
import java.security.KeyStore;
import java.security.cert.Certificate;
import java.util.Collections;
import java.util.Locale;
import javax.crypto.Cipher;
import javax.crypto.KeyGenerator;
import javax.crypto.SecretKey;
import javax.crypto.spec.GCMParameterSpec;
import org.json.JSONArray;
import org.json.JSONObject;

/** כל מה שהליבה מבקשת ממערכת ההפעלה. חריגה חוזרת למשתמש כהודעה. */
final class Tools {
    static final String[] VERBS = {"ask", "rename", "read", "tools", "private"};
    static volatile WeakReference<Activity> front = new WeakReference<>(null);
    static volatile WeakReference<Activity> quick = new WeakReference<>(null);
    static final int REQ = 71;

    static class Say extends Exception {
        Say(String m) {
            super(m);
        }
    }

    static Context ctx() {
        return Core.app;
    }

    static SharedPreferences prefs() {
        return ctx().getSharedPreferences("shell", 0);
    }

    static String text(String op, String a, String b) throws Exception {
        switch (op) {
            case "open": open(new File(a)); return "";
            case "reveal": reveal(new File(a)); return "";
            case "url": view(new Intent(Intent.ACTION_VIEW, Uri.parse(a)), "לא נמצא דפדפן במכשיר"); return "";
            case "autostart":
                if (!a.isEmpty()) prefs().edit().putBoolean("autostart", a.equals("1")).apply();
                return prefs().getBoolean("autostart", false) ? "1" : "0";
            case "apply": apply(a, b); return "";
            case "install": install(new File(a)); return "";
            case "quick": closeQuick(a.equals("1")); return "";
            case "features": return features().toString();
            case "command": return command(a);
            case "volumes": return volumes().toString();
            case "notify": message(a, b); return "";
            default: throw new Say("הפעולה אינה זמינה באנדרואיד");
        }
    }

    static byte[] bytes(String op, byte[] d) throws Exception {
        switch (op) {
            case "seal": return seal(d);
            case "unseal": return unseal(d);
            case "certs": return certs();
            case "ocr": return ocr(d);
            case "rec_start": recStart(); return null;
            case "rec_stop": return recStop(true);
            case "rec_cancel": recStop(false); return null;
            default: throw new Say("הפעולה אינה זמינה באנדרואיד");
        }
    }

    /* ---------- קבצים ---------- */

    static String mime(File f) {
        String n = f.getName();
        int i = n.lastIndexOf('.');
        String m = i < 0 ? null : MimeTypeMap.getSingleton().getMimeTypeFromExtension(n.substring(i + 1).toLowerCase(Locale.ROOT));
        return m == null ? "*/*" : m;
    }

    private static void view(Intent i, String missing) throws Say {
        Activity a = front.get();
        try {
            if (a != null) a.startActivity(i);
            else ctx().startActivity(i.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
        } catch (ActivityNotFoundException | SecurityException e) {
            throw new Say(missing);
        }
    }

    static void open(File f) throws Exception {
        if (f.isDirectory()) {
            reveal(f);
            return;
        }
        Uri u = FileProvider.getUriForFile(ctx(), "io.sadrana.app.files", f);
        view(new Intent(Intent.ACTION_VIEW).setDataAndType(u, mime(f)).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION), "לא נמצאה אפליקציה שפותחת קובץ מסוג זה");
    }

    static void reveal(File f) throws Exception {
        File d = f.isDirectory() ? f : f.getParentFile();
        String p = d.getPath(), home = Environment.getExternalStorageDirectory().getPath(), id;
        if (p.equals(home) || p.startsWith(home + "/")) id = "primary:" + (p.length() > home.length() ? p.substring(home.length() + 1) : "");
        else if (p.startsWith("/storage/")) {
            String r = p.substring(9);
            int i = r.indexOf('/');
            id = i < 0 ? r + ":" : r.substring(0, i) + ":" + r.substring(i + 1);
        } else throw new Say("התיקייה אינה נגישה לאפליקציית הקבצים");
        Uri u = DocumentsContract.buildDocumentUri("com.android.externalstorage.documents", id);
        view(new Intent(Intent.ACTION_VIEW).setDataAndType(u, DocumentsContract.Document.MIME_TYPE_DIR).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "לא נמצאה במכשיר אפליקציית קבצים שמציגה תיקיות. אפשר לפתוח את התיקייה במסך הקבצים של סדרנא");
    }

    static JSONArray volumes() throws Exception {
        JSONArray v = new JSONArray();
        StorageManager m = (StorageManager) ctx().getSystemService(Context.STORAGE_SERVICE);
        for (StorageVolume s : m.getStorageVolumes()) {
            String st = s.getState();
            if (!Environment.MEDIA_MOUNTED.equals(st) && !Environment.MEDIA_MOUNTED_READ_ONLY.equals(st)) continue;
            String p = null;
            if (s.isPrimary()) p = Environment.getExternalStorageDirectory().getPath();
            else if (Build.VERSION.SDK_INT >= 30) p = s.getDirectory() == null ? null : s.getDirectory().getPath();
            else if (s.getUuid() != null) p = "/storage/" + s.getUuid();
            if (p != null) v.put(new JSONObject().put("path", p).put("name", s.isPrimary() ? "אחסון המכשיר" : s.getDescription(ctx())).put("usb", s.isRemovable()));
        }
        return v;
    }

    static String folders() {
        JSONArray v = new JSONArray();
        String[][] f = {{"downloads", "ההורדות", Environment.DIRECTORY_DOWNLOADS}, {"documents", "המסמכים", Environment.DIRECTORY_DOCUMENTS}, {"camera", "המצלמה", Environment.DIRECTORY_DCIM}, {"pictures", "התמונות", Environment.DIRECTORY_PICTURES}, {"music", "המוזיקה", Environment.DIRECTORY_MUSIC}, {"videos", "הסרטונים", Environment.DIRECTORY_MOVIES}};
        for (String[] x : f) v.put(new JSONArray().put(x[0]).put(x[1]).put(Environment.getExternalStoragePublicDirectory(x[2]).getPath()));
        return v.toString();
    }

    /* ---------- הרשאות והגדרות ---------- */

    static boolean has(String p) {
        return ctx().checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED;
    }

    static boolean files() {
        return Build.VERSION.SDK_INT >= 30 ? Environment.isExternalStorageManager() : has(Manifest.permission.WRITE_EXTERNAL_STORAGE);
    }

    static JSONObject features() throws Exception {
        PowerManager p = (PowerManager) ctx().getSystemService(Context.POWER_SERVICE);
        NotificationManager n = (NotificationManager) ctx().getSystemService(Context.NOTIFICATION_SERVICE);
        return new JSONObject().put("record", true).put("hotkey", "tile").put("share", true).put("sdk", Build.VERSION.SDK_INT).put("release", Build.VERSION.RELEASE)
            .put("perms", new JSONObject().put("files", files()).put("notify", n.areNotificationsEnabled()).put("mic", has(Manifest.permission.RECORD_AUDIO)).put("battery", p.isIgnoringBatteryOptimizations(ctx().getPackageName())).put("install", Build.VERSION.SDK_INT < 26 || ctx().getPackageManager().canRequestPackageInstalls()));
    }

    static void ask(String... p) throws Say {
        Activity a = front.get();
        if (a == null) throw new Say("יש לפתוח את סדרנא כדי לאשר את ההרשאה");
        a.runOnUiThread(() -> a.requestPermissions(p, REQ));
    }

    static String command(String n) throws Exception {
        Uri me = Uri.parse("package:" + ctx().getPackageName());
        switch (n) {
            case "files":
                if (Build.VERSION.SDK_INT >= 30) {
                    try {
                        view(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION, me), "");
                    } catch (Say e) {
                        view(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION), "אשרו לסדרנא גישה לכל הקבצים במסך ההרשאות של המכשיר");
                    }
                } else ask(Manifest.permission.WRITE_EXTERNAL_STORAGE, Manifest.permission.READ_EXTERNAL_STORAGE);
                return "";
            case "notify":
                if (Build.VERSION.SDK_INT >= 33 && !has(Manifest.permission.POST_NOTIFICATIONS) && !prefs().getBoolean("asked_notify", false)) {
                    prefs().edit().putBoolean("asked_notify", true).apply();
                    ask(Manifest.permission.POST_NOTIFICATIONS);
                } else if (Build.VERSION.SDK_INT >= 26) view(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, ctx().getPackageName()), "");
                else view(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, me), "");
                return "";
            case "mic": ask(Manifest.permission.RECORD_AUDIO); return "";
            case "battery": view(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, me), "המכשיר אינו מאפשר לשנות את ההגדרה מכאן"); return "";
            case "app": view(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, me), ""); return "";
            case "tile":
                if (Build.VERSION.SDK_INT < 33) throw new Say("פתחו את ההגדרות המהירות בגלילה מלמעלה, היכנסו לעריכה, וגררו לשם את האריח חיפוש מהיר");
                Activity a = front.get();
                if (a == null) throw new Say("יש לפתוח את סדרנא");
                a.runOnUiThread(() -> ((StatusBarManager) a.getSystemService(Context.STATUS_BAR_SERVICE)).requestAddTileService(new ComponentName(a, QuickTile.class), a.getString(R.string.quick), Icon.createWithResource(a, R.drawable.ic_search), a.getMainExecutor(), r -> {}));
                return "";
            default: throw new Say("הפעולה אינה זמינה באנדרואיד");
        }
    }

    static void apply(String k, String v) {
        switch (k) {
            case "context_menu":
                for (String x : VERBS) ctx().getPackageManager().setComponentEnabledSetting(new ComponentName(ctx(), "io.sadrana.app.do." + x), v.equals("true") ? PackageManager.COMPONENT_ENABLED_STATE_ENABLED : PackageManager.COMPONENT_ENABLED_STATE_DEFAULT, PackageManager.DONT_KILL_APP);
                break;
            case "hotkey": prefs().edit().putBoolean("quick_notice", !v.isEmpty() && !v.equals("null")).apply(); CoreService.refresh(400); break;
            case "keep_tray": prefs().edit().putBoolean("keep", !v.equals("false")).apply(); CoreService.refresh(400); break;
            case "lang": case "automations_paused": CoreService.refresh(400); break;
            case "theme": prefs().edit().putString("theme", v).apply(); look(); break;
            case "font_size": prefs().edit().putString("font", v).apply(); look(); break;
            default:
        }
    }

    static void look() {
        for (WeakReference<Activity> w : new WeakReference[] {front, quick}) {
            Activity a = w.get();
            if (a instanceof Page) a.runOnUiThread(((Page) a)::look);
        }
    }

    static void closeQuick(boolean main) {
        Activity a = quick.get();
        if (a != null) a.runOnUiThread(() -> {
            if (main) a.startActivity(new Intent(a, MainActivity.class).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK));
            a.finish();
        });
    }

    /* ---------- התראות ---------- */

    static void channels(Context c) {
        if (Build.VERSION.SDK_INT < 26) return;
        NotificationManager m = (NotificationManager) c.getSystemService(Context.NOTIFICATION_SERVICE);
        m.createNotificationChannel(new NotificationChannel("on", c.getString(R.string.ch_on), NotificationManager.IMPORTANCE_LOW));
        m.createNotificationChannel(new NotificationChannel("msg", c.getString(R.string.ch_msg), NotificationManager.IMPORTANCE_DEFAULT));
    }

    static Notification.Builder note(Context c, String ch) {
        Notification.Builder b = Build.VERSION.SDK_INT >= 26 ? new Notification.Builder(c, ch) : new Notification.Builder(c);
        return b.setSmallIcon(R.drawable.ic_stat).setColor(c.getColor(R.color.brand)).setContentIntent(PendingIntent.getActivity(c, 1, new Intent(c, MainActivity.class), PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT));
    }

    static void message(String t, String x) {
        NotificationManager m = (NotificationManager) ctx().getSystemService(Context.NOTIFICATION_SERVICE);
        m.notify((int) (System.currentTimeMillis() / 100 % 1000000) + 10, note(ctx(), "msg").setContentTitle(t).setContentText(x).setStyle(new Notification.BigTextStyle().bigText(x)).setAutoCancel(true).build());
    }

    /* ---------- עדכון ---------- */

    static void install(File f) throws Exception {
        if (Build.VERSION.SDK_INT >= 26 && !ctx().getPackageManager().canRequestPackageInstalls()) {
            view(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES, Uri.parse("package:" + ctx().getPackageName())), "אשרו לסדרנא להתקין אפליקציות בהגדרות המכשיר");
            throw new Say("אשרו לסדרנא להתקין עדכונים במסך שנפתח, חזרו לכאן ולחצו שוב על עדכון");
        }
        PackageInstaller pi = ctx().getPackageManager().getPackageInstaller();
        PackageInstaller.SessionParams p = new PackageInstaller.SessionParams(PackageInstaller.SessionParams.MODE_FULL_INSTALL);
        p.setAppPackageName(ctx().getPackageName());
        if (Build.VERSION.SDK_INT >= 31) p.setRequireUserAction(PackageInstaller.SessionParams.USER_ACTION_NOT_REQUIRED);
        try (PackageInstaller.Session s = pi.openSession(pi.createSession(p))) {
            try (InputStream i = new FileInputStream(f); OutputStream o = s.openWrite("sadrana", 0, f.length())) {
                byte[] b = new byte[1 << 16];
                for (int n; (n = i.read(b)) > 0; ) o.write(b, 0, n);
                s.fsync(o);
            }
            s.commit(PendingIntent.getBroadcast(ctx(), 3, new Intent(ctx(), Inner.class).setAction("installed"), PendingIntent.FLAG_UPDATE_CURRENT | (Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : 0)).getIntentSender());
        }
    }

    /* ---------- סודות ותעודות ---------- */

    private static synchronized SecretKey key() throws Exception {
        KeyStore k = KeyStore.getInstance("AndroidKeyStore");
        k.load(null);
        if (k.getKey("sadrana", null) instanceof SecretKey s) return s;
        KeyGenerator g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore");
        g.init(new KeyGenParameterSpec.Builder("sadrana", KeyProperties.PURPOSE_ENCRYPT | KeyProperties.PURPOSE_DECRYPT).setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE).setKeySize(256).build());
        return g.generateKey();
    }

    static byte[] seal(byte[] d) throws Exception {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.ENCRYPT_MODE, key());
        byte[] iv = c.getIV(), x = c.doFinal(d);
        return ByteBuffer.allocate(1 + iv.length + x.length).put((byte) iv.length).put(iv).put(x).array();
    }

    static byte[] unseal(byte[] d) throws Exception {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(Cipher.DECRYPT_MODE, key(), new GCMParameterSpec(128, d, 1, d[0]));
        return c.doFinal(d, 1 + d[0], d.length - 1 - d[0]);
    }

    static byte[] certs() throws Exception {
        KeyStore k = KeyStore.getInstance("AndroidCAStore");
        k.load(null, null);
        ByteArrayOutputStream b = new ByteArrayOutputStream();
        DataOutputStream o = new DataOutputStream(b);
        for (String a : Collections.list(k.aliases())) {
            Certificate c = k.getCertificate(a);
            if (c == null) continue;
            byte[] x = c.getEncoded();
            o.writeInt(x.length);
            o.write(x);
        }
        return b.toByteArray();
    }

    /* ---------- זיהוי טקסט במכשיר: עברית ואנגלית ---------- */

    private static final Object OCR = new Object();

    static byte[] ocr(byte[] jpeg) throws Exception {
        synchronized (OCR) {
            File d = new File(ctx().getNoBackupFilesDir(), "ocr/tessdata");
            d.mkdirs();
            for (String l : new String[] {"heb", "eng"}) {
                File f = new File(d, l + ".traineddata");
                if (f.length() > 0) continue;
                File t = new File(d, l + ".tmp");
                try (InputStream i = ctx().getAssets().open("ocr/" + l + ".traineddata"); OutputStream o = new FileOutputStream(t)) {
                    byte[] b = new byte[1 << 16];
                    for (int n; (n = i.read(b)) > 0; ) o.write(b, 0, n);
                }
                t.renameTo(f);
            }
            TessBaseAPI a = new TessBaseAPI();
            if (!a.init(d.getParent(), "heb+eng")) throw new Say("רכיב זיהוי הטקסט לא נטען");
            try {
                Bitmap b = BitmapFactory.decodeByteArray(jpeg, 0, jpeg.length);
                if (b == null) throw new Say("התמונה אינה קריאה");
                a.setImage(b);
                String s = a.getUTF8Text();
                b.recycle();
                return (s == null ? "" : s).getBytes(StandardCharsets.UTF_8);
            } finally {
                a.recycle();
            }
        }
    }

    /* ---------- הקלטה ---------- */

    private static final int RATE = 16000;
    private static AudioRecord mic;
    private static ByteArrayOutputStream pcm;
    private static Thread reader;

    static synchronized void recStart() throws Exception {
        if (!has(Manifest.permission.RECORD_AUDIO)) {
            ask(Manifest.permission.RECORD_AUDIO);
            throw new Say("אשרו לסדרנא להשתמש במיקרופון, ולחצו שוב על כפתור ההכתבה");
        }
        recStop(false);
        int n = Math.max(AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT), RATE);
        AudioRecord r = new AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, n);
        if (r.getState() != AudioRecord.STATE_INITIALIZED) {
            r.release();
            throw new Say("המיקרופון אינו זמין כעת. ייתכן שאפליקציה אחרת משתמשת בו");
        }
        ByteArrayOutputStream o = new ByteArrayOutputStream();
        r.startRecording();
        mic = r;
        pcm = o;
        reader = new Thread(() -> {
            byte[] b = new byte[4096];
            // עד שתי דקות
            for (int k; o.size() < RATE * 2 * 125 && (k = r.read(b, 0, b.length)) > 0; ) o.write(b, 0, k);
        });
        reader.start();
    }

    static synchronized byte[] recStop(boolean keep) throws Exception {
        if (mic == null) {
            if (keep) throw new Say("לא נמצאה הקלטה פעילה");
            return null;
        }
        mic.stop();
        reader.join(1500);
        mic.release();
        mic = null;
        byte[] d = pcm.toByteArray();
        pcm = null;
        if (!keep) return null;
        ByteBuffer b = ByteBuffer.allocate(44 + d.length).order(ByteOrder.LITTLE_ENDIAN);
        b.put("RIFF".getBytes()).putInt(36 + d.length).put("WAVEfmt ".getBytes()).putInt(16).putShort((short) 1).putShort((short) 1).putInt(RATE).putInt(RATE * 2).putShort((short) 2).putShort((short) 16).put("data".getBytes()).putInt(d.length).put(d);
        return b.array();
    }
}
