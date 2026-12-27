package dev.makepad.android;

import android.app.job.JobInfo;
import android.app.job.JobParameters;
import android.app.job.JobScheduler;
import android.app.job.JobService;
import android.content.ComponentName;
import android.content.Context;
import android.os.Build;
import android.util.Log;

/**
 * Kumkaj: keeps the app from being frozen while a sign-in page is open in
 * the browser. The page's answer comes back to a listener on 127.0.0.1 in
 * this app (RFC 8252); Android 11+ freezes an app that is not on screen, so
 * the browser waited on a frozen listener until the person switched back by
 * hand (vivo V2311, Android 15, 2026-12-26). A running job keeps the process
 * out of the frozen (cached) state. These are ordinary jobs: no foreground
 * service, no notification, no permission. They only wait; the app cancels
 * them once the answer arrived, failed or was given up.
 *
 * Two jobs: an expedited one (API 31+) starts at once, but Android may stop
 * it after a few minutes; a regular one may start a moment later and may run
 * for up to 10 minutes, longer than the app's 5-minute wait for the page.
 * Before API 31 only the regular one (no freezer there by default).
 */
public class KumkajBrowserHoldJob extends JobService {
    private static final String TAG = "Makepad";
    private static final int EXPEDITED_ID = 0x4b4a4231; // "KJB1"
    private static final int REGULAR_ID = 0x4b4a4232;   // "KJB2"

    public static void hold(Context context, boolean on) {
        try {
            JobScheduler js = (JobScheduler) context.getSystemService(Context.JOB_SCHEDULER_SERVICE);
            if (js == null) {
                return;
            }
            if (!on) {
                js.cancel(EXPEDITED_ID);
                js.cancel(REGULAR_ID);
                return;
            }
            ComponentName self = new ComponentName(context, KumkajBrowserHoldJob.class);
            // A job that asks for no network leaves the app cut off from the
            // internet while it is not on screen: the code exchange and the
            // account calls right after the page answered failed with "Can't
            // reach Khaynjo Cloud" (vivo, Android 15). Any network will do.
            if (Build.VERSION.SDK_INT >= 31) {
                js.schedule(new JobInfo.Builder(EXPEDITED_ID, self)
                        .setExpedited(true)
                        .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                        .build());
            }
            js.schedule(new JobInfo.Builder(REGULAR_ID, self)
                    .setRequiredNetworkType(JobInfo.NETWORK_TYPE_ANY)
                    .build());
        } catch (Throwable e) {
            Log.e(TAG, "KumkajBrowserHoldJob.hold failed", e);
        }
    }

    @Override
    public boolean onStartJob(JobParameters params) {
        // Keep running until the app cancels the job.
        return true;
    }

    @Override
    public boolean onStopJob(JobParameters params) {
        return false;
    }
}
