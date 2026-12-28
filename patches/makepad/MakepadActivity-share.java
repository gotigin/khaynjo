    // Kumkaj: receipt share sheet, open a link, and Storage Access Framework reads and names.
    // Inserted before copyToClipboard by scripts/apply-android-activity-bridge.sh.
    public void shareText(final String text) {
        final String body = text == null ? "" : text;
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Intent send = new Intent(Intent.ACTION_SEND);
                    send.setType("text/plain");
                    send.putExtra(Intent.EXTRA_TEXT, body);
                    startActivity(Intent.createChooser(send, "Share receipt"));
                } catch (Throwable e) {
                    Log.e(LOG_TAG, "shareText failed", e);
                }
            }
        });
    }

    // Opens `url` in the system browser (ACTION_VIEW): Cloud shop + provider sign-in.
    public void openUrl(final String url) {
        final String href = url == null ? "" : url.trim();
        if (href.isEmpty()) {
            return;
        }
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                try {
                    Intent view = new Intent(Intent.ACTION_VIEW, Uri.parse(href));
                    view.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
                    startActivity(view);
                } catch (Throwable e) {
                    Log.e(LOG_TAG, "openUrl failed", e);
                }
            }
        });
    }

    public byte[] readContentUri(String uri) {
        if (uri == null || !uri.startsWith("content://")) {
            return null;
        }
        InputStream in = null;
        try {
            in = getContentResolver().openInputStream(Uri.parse(uri));
            if (in == null) {
                return null;
            }
            ByteArrayOutputStream out = new ByteArrayOutputStream();
            byte[] buf = new byte[8192];
            int n;
            while ((n = in.read(buf)) >= 0) {
                out.write(buf, 0, n);
            }
            return out.toByteArray();
        } catch (Throwable e) {
            Log.e(LOG_TAG, "readContentUri failed", e);
            return null;
        } finally {
            if (in != null) {
                try {
                    in.close();
                } catch (Throwable ignored) {
                }
            }
        }
    }

    // The name a picked content:// URI shows for itself (OpenableColumns.DISPLAY_NAME,
    // e.g. "gas-bill.pdf"), so an attached file keeps it. Null when there is none.
    public String contentUriName(String uri) {
        if (uri == null || !uri.startsWith("content://")) {
            return null;
        }
        android.database.Cursor c = null;
        try {
            c = getContentResolver().query(Uri.parse(uri),
                new String[] { android.provider.OpenableColumns.DISPLAY_NAME }, null, null, null);
            if (c != null && c.moveToFirst() && !c.isNull(0)) {
                return c.getString(0);
            }
            return null;
        } catch (Throwable e) {
            Log.e(LOG_TAG, "contentUriName failed", e);
            return null;
        } finally {
            if (c != null) {
                try {
                    c.close();
                } catch (Throwable ignored) {
                }
            }
        }
    }

