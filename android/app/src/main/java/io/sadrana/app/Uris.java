package io.sadrana.app;

import android.content.Context;
import android.database.Cursor;
import android.net.Uri;
import android.os.Environment;
import android.os.ParcelFileDescriptor;
import android.provider.OpenableColumns;
import android.system.Os;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.List;
import org.json.JSONArray;

/** קובץ ששותף מגיע ככתובת פנימית. ברוב המקרים אפשר למצוא את מקומו האמיתי; אם לא, הוא מועתק לתיקייה מוכרת. */
final class Uris {
    static JSONArray paths(Context c, List<Uri> v) {
        JSONArray r = new JSONArray();
        int bad = 0;
        for (Uri u : v) {
            String p = path(c, u);
            if (p == null) bad++;
            else r.put(p);
        }
        if (bad > 0) Core.tell("error", "{\"text\":\"חלק מהקבצים ששותפו לא היו נגישים\"}");
        return r;
    }

    static String path(Context c, Uri u) {
        if ("file".equals(u.getScheme())) return u.getPath();
        try (ParcelFileDescriptor f = c.getContentResolver().openFileDescriptor(u, "r")) {
            String p = Os.readlink("/proc/self/fd/" + f.getFd());
            // אותו אחסון מופיע במערכת בכמה נקודות עיגון
            p = p.replaceFirst("^/(mnt/user/\\d+/emulated|mnt/pass_through/\\d+/emulated|data/media|storage/emulated)/(\\d+)/", "/storage/emulated/$2/").replaceFirst("^/mnt/(media_rw|user/\\d+|pass_through/\\d+)/", "/storage/");
            if (p.startsWith("/storage/") && new File(p).isFile()) return p;
        } catch (Exception e) {
            // ממשיכים להעתקה
        }
        String n = "file";
        try (Cursor q = c.getContentResolver().query(u, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (q != null && q.moveToFirst() && q.getString(0) != null) n = q.getString(0).replaceAll("[/\\\\:*?\"<>|\\p{Cntrl}]", " ").trim();
        } catch (Exception e) {
            // שם ברירת מחדל
        }
        File d = new File(Environment.getExternalStoragePublicDirectory(Environment.DIRECTORY_DOWNLOADS), "סדרנא");
        d.mkdirs();
        int i = n.lastIndexOf('.');
        String s = i > 0 ? n.substring(0, i) : n, x = i > 0 ? n.substring(i) : "";
        File f = new File(d, n);
        for (int k = 2; f.exists(); k++) f = new File(d, s + " (" + k + ")" + x);
        try (InputStream in = c.getContentResolver().openInputStream(u); OutputStream o = new FileOutputStream(f)) {
            byte[] b = new byte[1 << 16];
            for (int k; (k = in.read(b)) > 0; ) o.write(b, 0, k);
            return f.getPath();
        } catch (Exception e) {
            f.delete();
            return null;
        }
    }
}
