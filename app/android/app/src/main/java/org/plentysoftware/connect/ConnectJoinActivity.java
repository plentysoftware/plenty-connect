package org.plentysoftware.connect;

import android.app.Activity;
import android.content.Intent;
import android.net.Uri;
import android.os.Bundle;
import java.io.File;
import java.io.FileOutputStream;
import java.nio.charset.StandardCharsets;

/**
 * A join link (from the phone's camera, a tapped link, or another Plenty app) on its way to the app's one screen.
 * Android hands a link to a screen that's already open without changing what it was opened with, and the app is one
 * NativeActivity, so the link is left in the app's own files ("opened-link") for the app to read when it comes to
 * the front (or starts), and the app's screen is brought forward. 0.22.0's name, which other apps may open directly.
 */
public class ConnectJoinActivity extends Activity {
    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        Uri link = getIntent() == null ? null : getIntent().getData();
        if (link != null && "plentyconnect".equalsIgnoreCase(link.getScheme())) {
            try (FileOutputStream out = new FileOutputStream(new File(getFilesDir(), "opened-link"))) {
                out.write(link.toString().getBytes(StandardCharsets.UTF_8));
            } catch (Exception e) {
                // nothing to do: the app opens without the link
            }
        }
        Intent open = new Intent(this, android.app.NativeActivity.class);
        open.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
        startActivity(open);
        finish();
    }
}
