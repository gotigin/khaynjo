    // Kumkaj: receipt share sheet, open a link, and Storage Access Framework reads.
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

