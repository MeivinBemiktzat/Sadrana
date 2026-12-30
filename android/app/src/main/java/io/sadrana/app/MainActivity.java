package io.sadrana.app;

import android.content.ClipData;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import android.view.DragAndDropPermissions;
import android.view.DragEvent;
import java.lang.ref.WeakReference;
import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

public class MainActivity extends Page {
    @Override
    String path() {
        return "/";
    }

    @Override
    protected void onCreate(Bundle b) {
        Tools.front = new WeakReference<>(this);
        super.onCreate(b);
        CoreService.start(this);
        web.setOnDragListener((v, e) -> {
            switch (e.getAction()) {
                case DragEvent.ACTION_DRAG_STARTED: return e.getLocalState() == null;
                case DragEvent.ACTION_DRAG_ENTERED: tell("drag", "{\"on\":true,\"count\":1}"); return true;
                case DragEvent.ACTION_DRAG_EXITED: tell("drag", "{\"on\":false}"); return true;
                case DragEvent.ACTION_DROP:
                    DragAndDropPermissions p = requestDragAndDropPermissions(e);
                    List<Uri> u = uris(e.getClipData());
                    Core.pool.execute(() -> {
                        JSONArray f = Uris.paths(this, u);
                        tell("drag", "{\"on\":false,\"paths\":" + f + "}");
                        if (p != null) p.release();
                    });
                    return true;
                default: return true;
            }
        });
        if (b == null) handle(getIntent());
    }

    static void tell(String k, String v) {
        Core.pool.execute(() -> {
            Core.ensure();
            Core.tell(k, v);
        });
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        handle(i);
    }

    @Override
    protected void onResume() {
        super.onResume();
        Tools.front = new WeakReference<>(this);
        // הרשאה שאושרה במסך ההגדרות של המכשיר
        tell("settings", "{}");
    }

    private static List<Uri> uris(ClipData c) {
        List<Uri> v = new ArrayList<>();
        for (int i = 0; c != null && i < c.getItemCount(); i++) if (c.getItemAt(i).getUri() != null) v.add(c.getItemAt(i).getUri());
        return v;
    }

    private void handle(Intent i) {
        if (i == null || i.getAction() == null || (i.getFlags() & Intent.FLAG_ACTIVITY_LAUNCHED_FROM_HISTORY) != 0) return;
        if (i.getAction().equals("io.sadrana.app.CHAT")) {
            tell("do", "{\"verb\":\"go\",\"hash\":\"#/chat\"}");
            return;
        }
        if (!i.getAction().startsWith(Intent.ACTION_SEND)) return;
        String c = i.getComponent() == null ? "" : i.getComponent().getClassName();
        String verb = c.contains(".do.") ? c.substring(c.lastIndexOf('.') + 1) : "ask";
        List<Uri> u = uris(i.getClipData());
        if (u.isEmpty() && i.getParcelableExtra(Intent.EXTRA_STREAM) instanceof Uri x) u.add(x);
        if (u.isEmpty()) return;
        Core.pool.execute(() -> {
            Core.ensure();
            try {
                Core.tell("do", new JSONObject().put("verb", verb).put("paths", Uris.paths(this, u)).toString());
            } catch (org.json.JSONException e) {
                Core.tell("error", "{}");
            }
        });
    }

    @Override
    void leave() {
        tell("lock", "{}");
        if (Tools.prefs().getBoolean("keep", true)) moveTaskToBack(true);
        else finish();
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        if (isFinishing() && !Tools.prefs().getBoolean("keep", true)) CoreService.quit(this);
        else tell("lock", "{}");
    }
}
