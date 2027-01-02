package dev.rustmarket;

import android.app.Activity;
import android.content.Intent;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.GradientDrawable;
import android.os.Build;
import android.os.Bundle;
import android.util.Log;
import android.util.TypedValue;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Full-screen alert shown over the lock screen when an alert triggers. */
public class AlertActivity extends Activity {
    private static final String TAG = "RustMarketAlert";

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        if (Build.VERSION.SDK_INT >= 27) {
            setShowWhenLocked(true);
            setTurnScreenOn(true);
        }
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON
                | WindowManager.LayoutParams.FLAG_DISMISS_KEYGUARD
                | WindowManager.LayoutParams.FLAG_SHOW_WHEN_LOCKED
                | WindowManager.LayoutParams.FLAG_TURN_SCREEN_ON);
        renderSafely(getIntent());
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        renderSafely(intent);
    }

    private void renderSafely(Intent intent) {
        try {
            render(intent);
        } catch (RuntimeException e) {
            Log.e(TAG, "Could not render full-screen alert", e);
            AlertService.requestStopRinging(this);
            finish();
        }
    }

    private void render(Intent intent) {
        L10n l10n = L10n.forContext(this);
        String symbol = intent != null ? intent.getStringExtra("symbol") : null;
        String message = intent != null ? intent.getStringExtra("message") : null;
        String current = intent != null ? intent.getStringExtra("current") : null;
        String key = intent != null ? intent.getStringExtra(AlertService.EXTRA_KEY) : null;
        int notifId = intent != null ? intent.getIntExtra(AlertService.EXTRA_NOTIF_ID, -1) : -1;
        if (symbol == null) symbol = "Price Alert";
        if (message == null) message = "A price alert was triggered.";

        float density = getResources().getDisplayMetrics().density;
        int pad = (int) (28 * density);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setGravity(Gravity.CENTER);
        root.setBackgroundColor(Color.rgb(11, 18, 32));
        root.setPadding(pad, pad, pad, pad);

        TextView tag = new TextView(this);
        tag.setText(l10n.alertTag());
        tag.setTextColor(Color.rgb(129, 140, 248));
        tag.setTextSize(TypedValue.COMPLEX_UNIT_SP, 13);
        tag.setTypeface(Typeface.DEFAULT_BOLD);
        tag.setLetterSpacing(0.16f);
        tag.setGravity(Gravity.CENTER);
        root.addView(tag);

        TextView symbolView = new TextView(this);
        symbolView.setText(symbol);
        symbolView.setTextColor(Color.WHITE);
        symbolView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 40);
        symbolView.setTypeface(Typeface.DEFAULT_BOLD);
        symbolView.setGravity(Gravity.CENTER);
        symbolView.setPadding(0, (int) (12 * density), 0, (int) (8 * density));
        root.addView(symbolView);

        TextView messageView = new TextView(this);
        messageView.setText(message);
        messageView.setTextColor(Color.rgb(226, 232, 240));
        messageView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 18);
        messageView.setGravity(Gravity.CENTER);
        root.addView(messageView);

        if (current != null) {
            TextView currentView = new TextView(this);
            currentView.setText(l10n.currentPrefix() + current);
            currentView.setTextColor(Color.rgb(52, 211, 153));
            currentView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
            currentView.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
            currentView.setGravity(Gravity.CENTER);
            currentView.setPadding(0, (int) (18 * density), 0, (int) (30 * density));
            root.addView(currentView);
        }

        Button open = new Button(this);
        open.setText(l10n.openApp());
        open.setTextColor(Color.WHITE);
        open.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        open.setTypeface(Typeface.DEFAULT_BOLD);
        GradientDrawable openBg = new GradientDrawable();
        openBg.setColor(Color.rgb(79, 70, 229));
        openBg.setCornerRadius(14 * density);
        open.setBackground(openBg);
        open.setOnClickListener(v -> {
            AlertService.requestStopRinging(this);
            Intent launch = new Intent(this, MainActivity.class);
            launch.setFlags(Intent.FLAG_ACTIVITY_NEW_TASK
                    | Intent.FLAG_ACTIVITY_CLEAR_TOP
                    | Intent.FLAG_ACTIVITY_SINGLE_TOP);
            startActivity(launch);
            finish();
        });
        root.addView(open, new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, (int) (52 * density)));

        if (key != null && !key.isEmpty()) {
            LinearLayout snoozeRow = new LinearLayout(this);
            snoozeRow.setOrientation(LinearLayout.HORIZONTAL);
            LinearLayout.LayoutParams rowParams = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT, LinearLayout.LayoutParams.WRAP_CONTENT);
            rowParams.topMargin = (int) (12 * density);

            Button snooze15 = new Button(this);
            snooze15.setText(l10n.snooze15());
            snooze15.setTextColor(Color.rgb(226, 232, 240));
            snooze15.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
            GradientDrawable snoozeBg = new GradientDrawable();
            snoozeBg.setColor(Color.rgb(30, 41, 59));
            snoozeBg.setCornerRadius(14 * density);
            snooze15.setBackground(snoozeBg);
            snooze15.setOnClickListener(v -> {
                AlertService.requestSnooze(this, key, 15, notifId);
                finish();
            });
            LinearLayout.LayoutParams leftParams = new LinearLayout.LayoutParams(
                    0, (int) (50 * density), 1f);
            leftParams.rightMargin = (int) (6 * density);
            snoozeRow.addView(snooze15, leftParams);

            Button snooze60 = new Button(this);
            snooze60.setText(l10n.snooze60());
            snooze60.setTextColor(Color.rgb(226, 232, 240));
            snooze60.setTextSize(TypedValue.COMPLEX_UNIT_SP, 15);
            snooze60.setBackground(snoozeBg);
            snooze60.setOnClickListener(v -> {
                AlertService.requestSnooze(this, key, 60, notifId);
                finish();
            });
            LinearLayout.LayoutParams rightParams = new LinearLayout.LayoutParams(
                    0, (int) (50 * density), 1f);
            rightParams.leftMargin = (int) (6 * density);
            snoozeRow.addView(snooze60, rightParams);
            root.addView(snoozeRow, rowParams);
        }

        Button dismiss = new Button(this);
        dismiss.setText(l10n.actionDismiss());
        dismiss.setTextColor(Color.rgb(203, 213, 225));
        dismiss.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        GradientDrawable dismissBg = new GradientDrawable();
        dismissBg.setColor(Color.rgb(30, 41, 59));
        dismissBg.setCornerRadius(14 * density);
        dismiss.setBackground(dismissBg);
        dismiss.setOnClickListener(v -> {
            AlertService.requestDismiss(this, key, notifId);
            finish();
        });
        LinearLayout.LayoutParams dismissParams = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT, (int) (52 * density));
        dismissParams.topMargin = (int) (12 * density);
        root.addView(dismiss, dismissParams);

        setContentView(root);
    }

    @Override
    protected void onDestroy() {
        if (isFinishing()) AlertService.requestStopRinging(this);
        super.onDestroy();
    }
}
