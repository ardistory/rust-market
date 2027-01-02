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

/** Full-screen alert shown over the lock screen when a price alert triggers. */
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
        String symbol = intent.getStringExtra("symbol");
        String message = intent.getStringExtra("message");
        String current = intent.getStringExtra("current");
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
        tag.setText("PRICE ALERT");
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
            currentView.setText("Current " + current);
            currentView.setTextColor(Color.rgb(52, 211, 153));
            currentView.setTextSize(TypedValue.COMPLEX_UNIT_SP, 22);
            currentView.setTypeface(Typeface.MONOSPACE, Typeface.BOLD);
            currentView.setGravity(Gravity.CENTER);
            currentView.setPadding(0, (int) (18 * density), 0, (int) (30 * density));
            root.addView(currentView);
        }

        Button open = new Button(this);
        open.setText("Open Rust Market");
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

        Button dismiss = new Button(this);
        dismiss.setText("Dismiss");
        dismiss.setTextColor(Color.rgb(203, 213, 225));
        dismiss.setTextSize(TypedValue.COMPLEX_UNIT_SP, 16);
        GradientDrawable dismissBg = new GradientDrawable();
        dismissBg.setColor(Color.rgb(30, 41, 59));
        dismissBg.setCornerRadius(14 * density);
        dismiss.setBackground(dismissBg);
        dismiss.setOnClickListener(v -> {
            AlertService.requestStopRinging(this);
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
