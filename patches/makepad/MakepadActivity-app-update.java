    // Kumkaj: app updates through Google Play (Play In-App Updates, flexible
    // flow). The app asks with kumkajAppUpdate(cmd) from Rust and reads a
    // short answer; Play's own sheet asks the person, downloads in the
    // background, and installs only when the app says "complete" (after the
    // person tapped Restart). Inserted before copyToClipboard by
    // scripts/apply-android-activity-bridge.sh; the Play library jars are
    // compiled in by the same script (patches/makepad/play-app-update/).
    private static final int KUMKAJ_UPDATE_REQUEST = 0x4b55;
    private volatile String kumkajUpdateState = "idle";
    private com.google.android.play.core.appupdate.AppUpdateManager kumkajUpdateManager;
    private com.google.android.play.core.appupdate.AppUpdateInfo kumkajUpdateInfo;

    public String kumkajAppUpdate(String cmd) {
        try {
            if ("installer".equals(cmd)) {
                return kumkajInstaller();
            }
            if ("state".equals(cmd)) {
                return kumkajUpdateState;
            }
            if ("check".equals(cmd)) {
                kumkajUpdateState = "checking";
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        kumkajUpdateCheck(false);
                    }
                });
                return "checking";
            }
            if ("start".equals(cmd)) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        if (kumkajUpdateInfo == null) {
                            kumkajUpdateCheck(true);
                        } else {
                            kumkajUpdateStart();
                        }
                    }
                });
                return kumkajUpdateState;
            }
            if ("complete".equals(cmd)) {
                runOnUiThread(new Runnable() {
                    @Override
                    public void run() {
                        try {
                            if (kumkajUpdateManager != null) {
                                // Play installs and opens the app again.
                                kumkajUpdateManager.completeUpdate();
                            }
                        } catch (Throwable e) {
                            Log.e(LOG_TAG, "completeUpdate failed", e);
                            kumkajUpdateState = "error:" + e.getClass().getSimpleName();
                        }
                    }
                });
                return kumkajUpdateState;
            }
        } catch (Throwable e) {
            Log.e(LOG_TAG, "kumkajAppUpdate failed", e);
            return "error:" + e.getClass().getSimpleName();
        }
        return "error:unknown";
    }

    // Who installed this copy: com.android.vending is Google Play.
    private String kumkajInstaller() {
        String pkg = getPackageName();
        String who = null;
        try {
            if (android.os.Build.VERSION.SDK_INT >= 30) {
                android.content.pm.InstallSourceInfo info = getPackageManager().getInstallSourceInfo(pkg);
                who = info.getInstallingPackageName();
            } else {
                who = getPackageManager().getInstallerPackageName(pkg);
            }
        } catch (Throwable e) {
            Log.e(LOG_TAG, "installer lookup failed", e);
        }
        return who == null ? "" : who;
    }

    private void kumkajUpdateCheck(final boolean thenStart) {
        try {
            if (kumkajUpdateManager == null) {
                kumkajUpdateManager = com.google.android.play.core.appupdate.AppUpdateManagerFactory.create(this);
                kumkajUpdateManager.registerListener(new com.google.android.play.core.install.InstallStateUpdatedListener() {
                    @Override
                    public void onStateUpdate(com.google.android.play.core.install.InstallState s) {
                        kumkajUpdateState = kumkajInstallState(s.installStatus(), s.bytesDownloaded(), s.totalBytesToDownload(), s.installErrorCode());
                    }
                });
            }
            kumkajUpdateManager.getAppUpdateInfo()
                .addOnSuccessListener(new com.google.android.gms.tasks.OnSuccessListener<com.google.android.play.core.appupdate.AppUpdateInfo>() {
                    @Override
                    public void onSuccess(com.google.android.play.core.appupdate.AppUpdateInfo info) {
                        kumkajUpdateInfo = info;
                        int status = info.installStatus();
                        int avail = info.updateAvailability();
                        if (status != com.google.android.play.core.install.model.InstallStatus.UNKNOWN
                            && status != com.google.android.play.core.install.model.InstallStatus.CANCELED
                            && status != com.google.android.play.core.install.model.InstallStatus.FAILED
                            && status != com.google.android.play.core.install.model.InstallStatus.INSTALLED) {
                            kumkajUpdateState = kumkajInstallState(status, info.bytesDownloaded(), info.totalBytesToDownload(), 0);
                        } else if (avail == com.google.android.play.core.install.model.UpdateAvailability.UPDATE_AVAILABLE
                            && info.isUpdateTypeAllowed(com.google.android.play.core.install.model.AppUpdateType.FLEXIBLE)) {
                            kumkajUpdateState = "available:" + info.availableVersionCode();
                            if (thenStart) {
                                kumkajUpdateStart();
                            }
                        } else if (avail == com.google.android.play.core.install.model.UpdateAvailability.UPDATE_AVAILABLE) {
                            // Play holds it back for now (e.g. a staged rollout or a
                            // flexible update not allowed yet): the Play listing can.
                            kumkajUpdateState = "listing:" + info.availableVersionCode();
                        } else {
                            kumkajUpdateState = "none";
                        }
                    }
                })
                .addOnFailureListener(new com.google.android.gms.tasks.OnFailureListener() {
                    @Override
                    public void onFailure(Exception e) {
                        // Not installed from Play, no Play Store, offline, …
                        Log.w(LOG_TAG, "getAppUpdateInfo failed: " + e);
                        kumkajUpdateState = "error:" + e.getClass().getSimpleName();
                    }
                });
        } catch (Throwable e) {
            Log.e(LOG_TAG, "update check failed", e);
            kumkajUpdateState = "error:" + e.getClass().getSimpleName();
        }
    }

    private void kumkajUpdateStart() {
        try {
            if (kumkajUpdateManager == null || kumkajUpdateInfo == null) {
                kumkajUpdateState = "error:not_checked";
                return;
            }
            boolean shown = kumkajUpdateManager.startUpdateFlowForResult(
                kumkajUpdateInfo,
                this,
                com.google.android.play.core.appupdate.AppUpdateOptions
                    .newBuilder(com.google.android.play.core.install.model.AppUpdateType.FLEXIBLE)
                    .build(),
                KUMKAJ_UPDATE_REQUEST);
            if (!shown) {
                kumkajUpdateState = "listing:0";
            }
            // An info is good for one flow only: check again for the next.
            kumkajUpdateInfo = null;
        } catch (Throwable e) {
            Log.e(LOG_TAG, "startUpdateFlow failed", e);
            kumkajUpdateState = "listing:0";
        }
    }

    private static String kumkajInstallState(int status, long done, long total, int error) {
        switch (status) {
            case com.google.android.play.core.install.model.InstallStatus.PENDING:
                return "downloading:0";
            case com.google.android.play.core.install.model.InstallStatus.DOWNLOADING:
                return "downloading:" + (total > 0 ? (int) (done * 100 / total) : 0);
            case com.google.android.play.core.install.model.InstallStatus.DOWNLOADED:
                return "downloaded";
            case com.google.android.play.core.install.model.InstallStatus.INSTALLING:
                return "installing";
            case com.google.android.play.core.install.model.InstallStatus.INSTALLED:
                return "none";
            case com.google.android.play.core.install.model.InstallStatus.CANCELED:
                return "canceled";
            case com.google.android.play.core.install.model.InstallStatus.FAILED:
                return "error:install_" + error;
            default:
                return "idle";
        }
    }

