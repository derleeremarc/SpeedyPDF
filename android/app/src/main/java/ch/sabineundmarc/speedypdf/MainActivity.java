package ch.sabineundmarc.speedypdf;

import android.app.NativeActivity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.ContentValues;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.ParcelFileDescriptor;
import android.print.PageRange;
import android.print.PrintAttributes;
import android.print.PrintDocumentAdapter;
import android.print.PrintDocumentInfo;
import android.print.PrintManager;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

import androidx.core.content.FileProvider;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Dünne Android-Schicht für SpeedyPDF. Die gesamte App läuft in Rust (libspeedypdf.so);
 * diese Klasse stellt nur Dinge bereit, die es nur über Java-APIs gibt:
 * Dateiauswahl, Speichern, Drucken, Teilen, Zwischenablage, Galerie, „Öffnen mit“,
 * Systemränder und die Texteingabe der Bildschirmtastatur.
 */
public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("pdfium");
        System.loadLibrary("speedypdf");
    }

    private static final int REQ_CREATE = 9001;
    private byte[] pendingSave;
    private String pendingSaveName;

    // Rückrufe nach Rust (src/platform/android.rs)
    private static native void nativeOnFile(int purpose, int index, int count, String name, String uri, byte[] data);
    private static native void nativeOnSaved(String uri, String name, boolean ok);
    private static native void nativeOnMessage(String msg);
    private static native void nativeOnInsets(int left, int top, int right, int bottom, int ime);
    // Texteingabe der Bildschirmtastatur (inkl. Umlaute, Autokorrektur, Diktat)
    private static native void nativeOnText(String text);
    private static native void nativeOnKey(int key); // 1 = Rücktaste, 2 = Enter, 3 = Entf, 4 = Zurück (Vollbild)

    private KeyboardView keyboardView;

    /**
     * Unsichtbare View mit eigener InputConnection. NativeActivity selbst bietet keine,
     * daher könnte Gboard sonst nur einfache Tastencodes senden (keine Umlaute).
     */
    private static class KeyboardView extends View {
        /** Passwortfeld: keine Vorschläge, nichts lernen */
        boolean password;

        KeyboardView(Context c) {
            super(c);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo out) {
            if (password) {
                out.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD;
                out.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN
                        | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING;
            } else {
                out.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_FLAG_MULTI_LINE
                        | InputType.TYPE_TEXT_FLAG_CAP_SENTENCES;
                out.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN;
            }
            return new BaseInputConnection(this, false) {
                private String composing = "";

                /** Ersetzt den bisher gesendeten Zwischentext durch neuen Text. */
                private void replace(String text) {
                    int common = 0;
                    while (common < composing.length() && common < text.length()
                            && composing.charAt(common) == text.charAt(common)) common++;
                    for (int i = common; i < composing.length(); i++) nativeOnKey(1);
                    if (common < text.length()) nativeOnText(text.substring(common));
                }

                @Override
                public boolean commitText(CharSequence text, int newCursorPosition) {
                    replace(text.toString());
                    composing = "";
                    return true;
                }

                @Override
                public boolean setComposingText(CharSequence text, int newCursorPosition) {
                    String t = text.toString();
                    replace(t);
                    composing = t;
                    return true;
                }

                @Override
                public boolean finishComposingText() {
                    composing = "";
                    return true;
                }

                @Override
                public boolean deleteSurroundingText(int before, int after) {
                    for (int i = 0; i < before; i++) nativeOnKey(1);
                    for (int i = 0; i < after; i++) nativeOnKey(3);
                    return true;
                }

                @Override
                public boolean sendKeyEvent(KeyEvent e) {
                    if (e.getAction() != KeyEvent.ACTION_DOWN) return true;
                    switch (e.getKeyCode()) {
                        case KeyEvent.KEYCODE_DEL: nativeOnKey(1); break;
                        case KeyEvent.KEYCODE_ENTER: nativeOnKey(2); break;
                        case KeyEvent.KEYCODE_FORWARD_DEL: nativeOnKey(3); break;
                        default:
                            int u = e.getUnicodeChar(e.getMetaState());
                            if (u > 0) nativeOnText(new String(Character.toChars(u)));
                    }
                    return true;
                }

                @Override
                public boolean performEditorAction(int action) {
                    nativeOnKey(2);
                    return true;
                }
            };
        }
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        // Randlos: Status-/Navigationsleiste und Tastatur als Abstände an Rust melden
        getWindow().getDecorView().setOnApplyWindowInsetsListener((v, insets) -> {
            android.graphics.Insets sys = insets.getInsets(
                    android.view.WindowInsets.Type.systemBars() | android.view.WindowInsets.Type.displayCutout());
            android.graphics.Insets ime = insets.getInsets(android.view.WindowInsets.Type.ime());
            nativeOnInsets(sys.left, sys.top, sys.right, sys.bottom, ime.bottom);
            return v.onApplyWindowInsets(insets);
        });
        keyboardView = new KeyboardView(this);
        addContentView(keyboardView, new ViewGroup.LayoutParams(1, 1));
        handleViewIntent(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        handleViewIntent(intent);
    }

    /** „Öffnen mit SpeedyPDF“ aus anderen Apps. */
    private void handleViewIntent(Intent intent) {
        if (intent == null) return;
        final java.util.List<Uri> uris = new java.util.ArrayList<>();
        if (Intent.ACTION_VIEW.equals(intent.getAction())) {
            if (intent.getData() != null) uris.add(intent.getData());
        } else if (Intent.ACTION_SEND.equals(intent.getAction())) {
            Uri u = intent.getParcelableExtra(Intent.EXTRA_STREAM);
            if (u != null) uris.add(u);
        } else if (Intent.ACTION_SEND_MULTIPLE.equals(intent.getAction())) {
            java.util.ArrayList<Uri> list = intent.getParcelableArrayListExtra(Intent.EXTRA_STREAM);
            if (list != null) uris.addAll(list);
        }
        if (uris.isEmpty()) return;
        // geteilte Bilder werden zu einer PDF zusammengefasst (Purpose::Open erkennt sie)
        new Thread(() -> {
            for (int k = 0; k < uris.size(); k++) deliver(1, k, uris.size(), uris.get(k));
        }).start();
        intent.setAction(null);
    }

    // ------------------------------------------------------------------
    // Dateiauswahl

    public void pickFiles(int purpose, String mime, boolean multiple) {
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_OPEN_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            if (mime.contains("|")) {
                i.setType("*/*");
                i.putExtra(Intent.EXTRA_MIME_TYPES, mime.split("[|]"));
            } else {
                i.setType(mime);
            }
            i.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, multiple);
            try {
                startActivityForResult(i, purpose);
            } catch (Exception e) {
                nativeOnMessage(e.toString());
            }
        });
    }

    public void createFile(String name, byte[] data) {
        pendingSave = data;
        pendingSaveName = name;
        runOnUiThread(() -> {
            Intent i = new Intent(Intent.ACTION_CREATE_DOCUMENT);
            i.addCategory(Intent.CATEGORY_OPENABLE);
            i.setType("application/pdf");
            i.putExtra(Intent.EXTRA_TITLE, name);
            try {
                startActivityForResult(i, REQ_CREATE);
            } catch (Exception e) {
                nativeOnMessage(e.toString());
            }
        });
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (resultCode != RESULT_OK || data == null) {
            pendingSave = null;
            return;
        }
        if (requestCode == REQ_CREATE) {
            final Uri uri = data.getData();
            final byte[] bytes = pendingSave;
            pendingSave = null;
            new Thread(() -> {
                boolean ok = uri != null && bytes != null && write(uri, bytes);
                if (ok) keepPermission(uri);
                nativeOnSaved(uri == null ? "" : uri.toString(), uri == null ? pendingSaveName : displayName(uri), ok);
            }).start();
            return;
        }
        final java.util.List<Uri> uris = new java.util.ArrayList<>();
        if (data.getClipData() != null) {
            ClipData c = data.getClipData();
            for (int k = 0; k < c.getItemCount(); k++) uris.add(c.getItemAt(k).getUri());
        } else if (data.getData() != null) {
            uris.add(data.getData());
        }
        final int purpose = requestCode;
        new Thread(() -> {
            for (int k = 0; k < uris.size(); k++) {
                keepPermission(uris.get(k));
                deliver(purpose, k, uris.size(), uris.get(k));
            }
        }).start();
    }

    private void deliver(int purpose, int index, int count, Uri uri) {
        try (InputStream in = getContentResolver().openInputStream(uri)) {
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[65536];
            int n;
            while ((n = in.read(buf)) > 0) out.write(buf, 0, n);
            nativeOnFile(purpose, index, count, displayName(uri), uri.toString(), out.toByteArray());
        } catch (Exception e) {
            nativeOnMessage(e.toString());
        }
    }

    private void keepPermission(Uri uri) {
        try {
            getContentResolver().takePersistableUriPermission(uri,
                    Intent.FLAG_GRANT_READ_URI_PERMISSION | Intent.FLAG_GRANT_WRITE_URI_PERMISSION);
        } catch (Exception ignored) {
            // nicht jeder Anbieter erlaubt dauerhafte Rechte
        }
    }

    private String displayName(Uri uri) {
        try (Cursor c = getContentResolver().query(uri, new String[]{OpenableColumns.DISPLAY_NAME}, null, null, null)) {
            if (c != null && c.moveToFirst()) return c.getString(0);
        } catch (Exception ignored) {
        }
        String s = uri.getLastPathSegment();
        return s == null ? "Dokument.pdf" : s;
    }

    private boolean write(Uri uri, byte[] data) {
        try (OutputStream out = getContentResolver().openOutputStream(uri, "wt")) {
            out.write(data);
            return true;
        } catch (Exception e) {
            return false;
        }
    }

    /** Zurückschreiben an den Ort, von dem das Dokument geöffnet wurde. */
    public boolean writeUri(String uri, byte[] data) {
        return write(Uri.parse(uri), data);
    }

    // ------------------------------------------------------------------
    // Zwischenablage

    public void setClipboard(String text) {
        runOnUiThread(() -> {
            ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            cm.setPrimaryClip(ClipData.newPlainText("SpeedyPDF", text));
        });
    }

    public String getClipboard() {
        ClipboardManager cm = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
        if (cm == null || !cm.hasPrimaryClip()) return null;
        ClipData c = cm.getPrimaryClip();
        if (c == null || c.getItemCount() == 0) return null;
        CharSequence t = c.getItemAt(0).coerceToText(this);
        return t == null ? null : t.toString();
    }

    // ------------------------------------------------------------------
    // Vollbild

    private boolean fullscreen;
    private Object backCallback; // android.window.OnBackInvokedCallback (ab Android 13)

    /** Status- und Navigationsleiste aus-/einblenden; „Zurück“ verlässt dann das Vollbild. */
    public void setFullscreen(boolean on) {
        runOnUiThread(() -> {
            if (on == fullscreen) return;
            fullscreen = on;
            android.view.Window w = getWindow();
            if (android.os.Build.VERSION.SDK_INT >= 30) {
                android.view.WindowInsetsController c = w.getInsetsController();
                if (c != null) {
                    if (on) {
                        c.setSystemBarsBehavior(android.view.WindowInsetsController.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE);
                        c.hide(android.view.WindowInsets.Type.systemBars());
                    } else {
                        c.show(android.view.WindowInsets.Type.systemBars());
                    }
                }
            } else {
                int flags = on
                        ? View.SYSTEM_UI_FLAG_IMMERSIVE_STICKY | View.SYSTEM_UI_FLAG_FULLSCREEN
                                | View.SYSTEM_UI_FLAG_HIDE_NAVIGATION | View.SYSTEM_UI_FLAG_LAYOUT_STABLE
                                | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION
                        : View.SYSTEM_UI_FLAG_LAYOUT_STABLE | View.SYSTEM_UI_FLAG_LAYOUT_FULLSCREEN
                                | View.SYSTEM_UI_FLAG_LAYOUT_HIDE_NAVIGATION;
                w.getDecorView().setSystemUiVisibility(flags);
            }
            if (android.os.Build.VERSION.SDK_INT >= 33) {
                android.window.OnBackInvokedDispatcher d = getOnBackInvokedDispatcher();
                if (on) {
                    android.window.OnBackInvokedCallback cb = () -> nativeOnKey(4);
                    backCallback = cb;
                    d.registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT, cb);
                } else if (backCallback != null) {
                    d.unregisterOnBackInvokedCallback((android.window.OnBackInvokedCallback) backCallback);
                    backCallback = null;
                }
            }
        });
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (fullscreen) {
            nativeOnKey(4);
            return;
        }
        super.onBackPressed();
    }

    // ------------------------------------------------------------------
    // Tastatur

    public void showKeyboard(boolean show, boolean password) {
        runOnUiThread(() -> {
            InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
            if (show) {
                keyboardView.password = password;
                keyboardView.requestFocus();
                imm.restartInput(keyboardView);
                imm.showSoftInput(keyboardView, 0);
            } else {
                imm.hideSoftInputFromWindow(keyboardView.getWindowToken(), 0);
                keyboardView.clearFocus();
            }
        });
    }

    // ------------------------------------------------------------------
    // Drucken, Teilen, Galerie

    public void printPdf(String name, byte[] data) {
        runOnUiThread(() -> {
            PrintManager pm = (PrintManager) getSystemService(Context.PRINT_SERVICE);
            pm.print(name, new PrintDocumentAdapter() {
                @Override
                public void onLayout(PrintAttributes oldA, PrintAttributes newA, CancellationSignal cancel,
                                     LayoutResultCallback cb, Bundle extras) {
                    if (cancel.isCanceled()) {
                        cb.onLayoutCancelled();
                        return;
                    }
                    cb.onLayoutFinished(new PrintDocumentInfo.Builder(name + ".pdf")
                            .setContentType(PrintDocumentInfo.CONTENT_TYPE_DOCUMENT).build(), true);
                }

                @Override
                public void onWrite(PageRange[] pages, ParcelFileDescriptor dest, CancellationSignal cancel,
                                    WriteResultCallback cb) {
                    try (FileOutputStream out = new FileOutputStream(dest.getFileDescriptor())) {
                        out.write(data);
                        cb.onWriteFinished(new PageRange[]{PageRange.ALL_PAGES});
                    } catch (Exception e) {
                        cb.onWriteFailed(e.toString());
                    }
                }
            }, null);
        });
    }

    public void sharePdf(String name, byte[] data) {
        try {
            File dir = new File(getCacheDir(), "share");
            dir.mkdirs();
            File f = new File(dir, name);
            try (FileOutputStream out = new FileOutputStream(f)) {
                out.write(data);
            }
            Uri uri = FileProvider.getUriForFile(this, getPackageName() + ".files", f);
            Intent i = new Intent(Intent.ACTION_SEND);
            i.setType("application/pdf");
            i.putExtra(Intent.EXTRA_STREAM, uri);
            i.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            runOnUiThread(() -> startActivity(Intent.createChooser(i, name)));
        } catch (Exception e) {
            nativeOnMessage(e.toString());
        }
    }

    /** Exportiertes Seitenbild in Bilder/SpeedyPDF ablegen. */
    public boolean saveImage(String name, String mime, byte[] data) {
        try {
            ContentValues v = new ContentValues();
            v.put(MediaStore.Images.Media.DISPLAY_NAME, name);
            v.put(MediaStore.Images.Media.MIME_TYPE, mime);
            v.put(MediaStore.Images.Media.RELATIVE_PATH, "Pictures/SpeedyPDF");
            Uri uri = getContentResolver().insert(MediaStore.Images.Media.EXTERNAL_CONTENT_URI, v);
            if (uri == null) return false;
            return write(uri, data);
        } catch (Exception e) {
            return false;
        }
    }
}
