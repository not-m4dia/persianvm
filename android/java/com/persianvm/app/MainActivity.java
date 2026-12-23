package com.persianvm.app;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.view.ViewGroup;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;

/**
 * PersianVM — Android shell.
 *
 * The Rust side (src/lib.rs + src/android.rs, compiled as libpersianvm.so)
 * boots the exact same loopback HTTP server used by the desktop builds and
 * returns its local URL; this Activity renders that URL inside the system
 * WebView. The UI, the Persian font and every API command are identical to
 * the Windows / Linux versions. Virtual machines run on the built-in v86
 * engine (WebAssembly x86 emulator) served by the same local server — no
 * external QEMU is needed on Android.
 */
public class MainActivity extends Activity {
    private static final int FILE_CHOOSER_REQUEST = 7001;
    private WebView webView;
    private ValueCallback<Uri[]> fileChooserCallback;

    @SuppressLint("SetJavaScriptEnabled")
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);

        webView = new WebView(this);
        WebSettings settings = webView.getSettings();
        settings.setJavaScriptEnabled(true);
        settings.setDomStorageEnabled(true);
        settings.setUseWideViewPort(true);
        settings.setLoadWithOverviewMode(true);
        settings.setBuiltInZoomControls(true);
        settings.setDisplayZoomControls(false);
        settings.setSupportZoom(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        webView.setBackgroundColor(Color.WHITE);
        // Keep the layout stable even when the user has enlarged the system
        // font scale (very common on phones) — the UI scales itself instead.
        settings.setTextZoom(100);
        webView.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView view,
                                             ValueCallback<Uri[]> callback,
                                             FileChooserParams params) {
                // Used by the UI to import disk/ISO images from the device
                // storage. The page streams the picked content:// URI to the
                // local server itself (POST /api/upload-image).
                if (fileChooserCallback != null) {
                    fileChooserCallback.onReceiveValue(null);
                }
                fileChooserCallback = callback;
                Intent intent = new Intent(Intent.ACTION_GET_CONTENT);
                intent.addCategory(Intent.CATEGORY_OPENABLE);
                intent.setType("*/*");
                try {
                    startActivityForResult(
                            Intent.createChooser(intent, "انتخاب فایل دیسک یا ISO"),
                            FILE_CHOOSER_REQUEST);
                    return true;
                } catch (Exception error) {
                    // Cancel the WebView callback ourselves and report that we
                    // handled it — returning false here can leave the file
                    // input wedged on some WebView builds.
                    fileChooserCallback.onReceiveValue(null);
                    fileChooserCallback = null;
                    return true;
                }
            }
        });

        setContentView(webView, new ViewGroup.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT));

        String url = startServer(getFilesDir().getAbsolutePath());
        if (url != null && url.startsWith("http")) {
            webView.loadUrl(url);
        } else {
            String message = (url == null) ? "unknown error" : url;
            webView.loadDataWithBaseURL(null,
                "<html><body style='background:#ffffff;color:#111111;direction:rtl'>"
                + "<p style='font-size:18px;line-height:1.8;padding:24px;font-family:sans-serif'>"
                + "راه‌اندازی سرور داخلی PersianVM ناموفق بود:<br><code>" + message + "</code></p>"
                + "</body></html>",
                "text/html", "utf-8", null);
        }
    }

    @Override
    public void onBackPressed() {
        if (webView != null && webView.canGoBack()) {
            webView.goBack();
        } else {
            super.onBackPressed();
        }
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        if (requestCode == FILE_CHOOSER_REQUEST && fileChooserCallback != null) {
            Uri[] results = null;
            if (resultCode == RESULT_OK && data != null && data.getData() != null) {
                results = new Uri[]{data.getData()};
            }
            fileChooserCallback.onReceiveValue(results);
            fileChooserCallback = null;
            return;
        }
        super.onActivityResult(requestCode, resultCode, data);
    }

    @Override
    protected void onDestroy() {
        if (webView != null) {
            webView.destroy();
            webView = null;
        }
        super.onDestroy();
    }

    private static native String startServer(String filesDir);

    static {
        System.loadLibrary("persianvm");
    }
}
