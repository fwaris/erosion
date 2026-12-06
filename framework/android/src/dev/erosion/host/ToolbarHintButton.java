package dev.erosion.host;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.ViewGroup;
import android.view.ViewTreeObserver;
import android.widget.ImageButton;
import android.widget.TextView;
import org.json.JSONObject;

/** A passive annotation in the decor overlay, positioned from this button's measured bounds. */
final class ToolbarHintButton extends ImageButton implements ViewTreeObserver.OnGlobalLayoutListener {
  private Bubble bubble;
  private ViewGroup decor;

  ToolbarHintButton(Context context) { super(context); }

  @Override public void onInitializeAccessibilityNodeInfo(android.view.accessibility.AccessibilityNodeInfo info) {
    super.onInitializeAccessibilityNodeInfo(info);
    if (bubble != null) info.setHintText(bubble.getText());
  }

  private int dp(int units) {
    return Math.round(units * getResources().getDisplayMetrics().density);
  }

  void setHintBubble(JSONObject spec, String label) {
    setContentDescription(label);
    if (spec == null) {
      removeBubble();
      bubble = null;
      return;
    }
    if (bubble == null) bubble = new Bubble(getContext());
    bubble.bind(spec);
    if (isAttachedToWindow()) attachBubble();
  }

  @Override protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    if (bubble != null) attachBubble();
  }

  private void attachBubble() {
    if (decor == null) {
      decor = (ViewGroup)getRootView();
      decor.getOverlay().add(bubble);
      decor.getViewTreeObserver().addOnGlobalLayoutListener(this);
    }
    onGlobalLayout();
  }

  @Override public void onGlobalLayout() {
    if (decor == null || decor.getWidth() == 0) return;
    int[] anchor = new int[2], origin = new int[2];
    getLocationInWindow(anchor);
    decor.getLocationInWindow(origin);
    int center = anchor[0] - origin[0] + getWidth()/2;
    int top = anchor[1] - origin[1] + getHeight();
    int gap = dp(6);
    bubble.measure(MeasureSpec.makeMeasureSpec(Math.max(1, decor.getWidth()-2*gap), MeasureSpec.AT_MOST),
        MeasureSpec.UNSPECIFIED);
    int w = bubble.getMeasuredWidth();
    int left = Math.max(gap, Math.min(center-w/2, decor.getWidth()-gap-w));
    bubble.tip = center-left;
    bubble.layout(left, top, left+w, top+bubble.getMeasuredHeight());
    bubble.invalidate();
  }

  private void removeBubble() {
    if (decor == null) return;
    decor.getViewTreeObserver().removeOnGlobalLayoutListener(this);
    decor.getOverlay().remove(bubble);
    decor = null;
  }

  @Override protected void onDetachedFromWindow() {
    removeBubble();
    super.onDetachedFromWindow();
  }

  private final class Bubble extends TextView {
    final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    int tip, radius, tailHeight;
    Path tail;
    Bubble(Context context) {
      super(context);
      setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }
    void bind(JSONObject spec) {
      setText(spec.optString("text"));
      setTextColor(android.graphics.Color.parseColor(spec.optString("ink")));
      fill.setColor(android.graphics.Color.parseColor(spec.optString("fill")));
      radius = dp(spec.optInt("radius"));
      tailHeight = dp(spec.optInt("tail_height"));
      int x = dp(spec.optInt("horizontal_padding")), y = dp(spec.optInt("vertical_padding"));
      setPadding(x, y + tailHeight, x, y);
      tail = InkView.canvasPath(spec.optJSONArray("tail"));
    }
    @Override protected void onDraw(Canvas canvas) {
      canvas.drawRoundRect(0,tailHeight,getWidth(),getHeight(),radius,radius,fill);
      canvas.save();
      canvas.translate(tip, 0);
      float scale = getResources().getDisplayMetrics().density;
      canvas.scale(scale, scale);
      canvas.drawPath(tail,fill);
      canvas.restore();
      super.onDraw(canvas);
    }
  }
}
