package vn.goat.p0trial;

import android.app.Activity;
import android.os.Bundle;
import android.webkit.WebView;
import java.io.*;

public class Trial extends Activity {
    private WebView web;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        web = new WebView(this);
        setContentView(web);
        web.setBackgroundColor(0xff101d24);
        web.getSettings().setJavaScriptEnabled(true);
        web.getSettings().setAllowFileAccess(false);
        web.getSettings().setAllowContentAccess(false);
        web.getSettings().setBlockNetworkLoads(true);
        try (InputStream in = getAssets().open("trial.html")) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buffer = new byte[8192];
            int count;
            while ((count = in.read(buffer)) != -1) out.write(buffer, 0, count);
            web.loadDataWithBaseURL("https://goat.invalid/", out.toString("UTF-8"), "text/html", "UTF-8", null);
        } catch (IOException e) { throw new IllegalStateException(e); }
    }
    @Override protected void onPause() { web.pauseTimers(); super.onPause(); }
    @Override protected void onResume() { super.onResume(); web.resumeTimers(); }
    @Override public void onBackPressed() {
        web.evaluateJavascript("window.goBack && goBack()", value -> {
            if (!"true".equals(value)) finish();
        });
    }
}
