package com.erosion.fieldcatch;

import android.animation.ObjectAnimator;
import android.animation.ValueAnimator;
import android.app.Dialog;
import android.content.res.ColorStateList;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.ColorDrawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.view.Gravity;
import android.view.View;
import android.view.Window;
import android.widget.FrameLayout;
import android.widget.ImageButton;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;
import org.json.JSONObject;

final class FieldCallDialog extends Dialog {
    private static final int PANEL = 0xff202b27, CONTROL = 0xff394740;
    private static final int ANSWER = 0xff276446, HANG_UP = 0xffae3837;
    final long callId;
    final String phase;
    private final FieldCatchActivity host;
    private final LinearLayout controls;
    private final View hostContent;
    private final View.OnLayoutChangeListener resize = (v,l,t,r,b,ol,ot,or,ob) -> sizeWindow();
    private ImageButton mic, camera, flip;
    private ObjectAnimator pulse;

    FieldCallDialog(FieldCatchActivity activity, JSONObject state) {
        super(activity);
        host = activity;
        hostContent = host.findViewById(android.R.id.content);
        callId = state.optLong("id");
        phase = state.optString("phase");
        boolean active = phase.equals("active"), incoming = phase.equals("incoming");
        String title = active ? "Video call" : incoming ? "Incoming video call" : "Calling your partner…";
        requestWindowFeature(Window.FEATURE_NO_TITLE);
        setTitle(title);
        getWindow().setBackgroundDrawable(new ColorDrawable(Color.TRANSPARENT));
        getWindow().setDimAmount(.62f);

        LinearLayout panel = new LinearLayout(host);
        panel.setOrientation(LinearLayout.VERTICAL);
        panel.setGravity(Gravity.CENTER_HORIZONTAL);
        panel.setPadding(dp(16), dp(14), dp(16), dp(14));
        panel.setBackground(rounded(PANEL, 28));
        panel.setClipToOutline(true);
        TextView heading = new TextView(host);
        heading.setText(title);
        heading.setTextSize(20);
        heading.setTextColor(Color.WHITE);
        heading.setTypeface(Typeface.DEFAULT, Typeface.BOLD);
        heading.setGravity(Gravity.CENTER);
        heading.setAccessibilityHeading(true);
        panel.addView(heading, -1, -2);

        FrameLayout stage = new FrameLayout(host);
        LinearLayout.LayoutParams stageParams = new LinearLayout.LayoutParams(-1, 0, 1);
        stageParams.setMargins(0, dp(12), 0, dp(12));
        panel.addView(stage, stageParams);
        if (active) {
            stage.setBackgroundColor(Color.BLACK);
            stage.addView(host.rtcView(false), new FrameLayout.LayoutParams(-1, -1));
            FrameLayout.LayoutParams inset = new FrameLayout.LayoutParams(dp(80), dp(100), Gravity.TOP | Gravity.END);
            inset.topMargin = dp(8);
            inset.setMarginEnd(dp(8));
            stage.addView(host.rtcView(true), inset);
        } else {
            ImageView ringing = new ImageView(host);
            ringing.setImageResource(dev.erosion.host.R.drawable.toolbar_video_camera);
            ringing.setColorFilter(Color.WHITE);
            ringing.setPadding(dp(17), dp(17), dp(17), dp(17));
            ringing.setBackground(rounded(CONTROL, 40));
            ringing.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
            stage.addView(ringing, new FrameLayout.LayoutParams(dp(72), dp(72), Gravity.CENTER));
            if (ValueAnimator.areAnimatorsEnabled()) {
                pulse = ObjectAnimator.ofFloat(ringing, View.ALPHA, 1f, .45f);
                pulse.setDuration(750);
                pulse.setRepeatCount(ValueAnimator.INFINITE);
                pulse.setRepeatMode(ValueAnimator.REVERSE);
            }
        }
        controls = new LinearLayout(host);
        controls.setGravity(Gravity.CENTER);
        panel.addView(controls, -1, -2);
        if (active) {
            mic = action("mic", "Mute mic", dev.erosion.host.R.drawable.toolbar_mic, CONTROL);
            camera = action("camera", "Turn camera off", dev.erosion.host.R.drawable.toolbar_video_camera, CONTROL);
            flip = action("switch-camera", "Switch camera", R.drawable.call_flip_camera, CONTROL);
        } else if (incoming) {
            action("accept", "Accept call", R.drawable.call_answer, ANSWER);
        }
        action("end-video", active ? "End video" : incoming ? "Decline call" : "Cancel call", R.drawable.call_end, HANG_UP);
        setContentView(panel);
        setOnCancelListener(d -> host.callAction(callId, "end-video"));
        update(state);
    }

    private int dp(int n) { return Math.round(n * host.getResources().getDisplayMetrics().density); }

    private GradientDrawable rounded(int color, int radius) {
        GradientDrawable shape = new GradientDrawable();
        shape.setCornerRadius(dp(radius));
        shape.setColor(color);
        return shape;
    }

    private ImageButton action(String key, String label, int icon, int color) {
        ImageButton button = new ImageButton(host);
        button.setScaleType(ImageView.ScaleType.CENTER);
        button.setBackground(new RippleDrawable(ColorStateList.valueOf(0x44ffffff), rounded(color, 28), null));
        button.setColorFilter(Color.WHITE);
        button.setOnClickListener(v -> host.callAction(callId, key));
        bind(button, label, icon, true);
        LinearLayout.LayoutParams params = new LinearLayout.LayoutParams(dp(52), dp(52));
        if (controls.getChildCount() > 0) params.setMarginStart(dp(8));
        controls.addView(button, params);
        return button;
    }

    private static void bind(ImageButton button, String label, int icon, boolean enabled) {
        button.setImageResource(icon);
        button.setContentDescription(label);
        button.setTooltipText(label);
        button.setEnabled(enabled);
        button.setAlpha(enabled ? 1f : .45f);
    }

    void update(JSONObject state) {
        if (mic == null) return;
        boolean busy = state.optBoolean("pending"), on = state.optBoolean("camera"), audible = state.optBoolean("mic");
        bind(mic, audible ? "Mute mic" : "Unmute mic",
                audible ? dev.erosion.host.R.drawable.toolbar_mic : dev.erosion.host.R.drawable.toolbar_mic_muted, !busy);
        bind(camera, on ? "Turn camera off" : "Turn camera on",
                on ? dev.erosion.host.R.drawable.toolbar_video_camera : R.drawable.call_camera_off, !busy);
        bind(flip, "Switch camera", R.drawable.call_flip_camera, on && !busy && host.canFlip());
    }

    private void sizeWindow() {
        int w = hostContent.getWidth(), h = hostContent.getHeight();
        if (w <= 0 || h <= 0) return;
        boolean active = phase.equals("active");
        getWindow().setLayout(Math.min(w - dp(24), dp(active ? 760 : 440)),
                Math.min(h - dp(16), active ? Math.round(h * .90f) : dp(300)));
    }

    @Override protected void onStart() {
        super.onStart();
        sizeWindow();
        hostContent.addOnLayoutChangeListener(resize);
        if (pulse != null) pulse.start();
    }

    @Override protected void onStop() {
        hostContent.removeOnLayoutChangeListener(resize);
        if (pulse != null) pulse.cancel();
        super.onStop();
    }
}