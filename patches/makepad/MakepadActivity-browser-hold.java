    // Kumkaj: keep the app from being frozen while a sign-in page is open in
    // the browser (KumkajBrowserHoldJob). Inserted before copyToClipboard by
    // scripts/apply-android-activity-bridge.sh.
    public void holdForBrowser(boolean on) {
        KumkajBrowserHoldJob.hold(getApplicationContext(), on);
    }

