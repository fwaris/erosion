package dev.erosion.carousel;

import android.app.Activity;
import android.view.*;
import android.widget.*;
import dev.erosion.carousel.CarouselPluginBindings.*;
import dev.erosion.host.PluginControls.*;
import java.util.*;
import org.json.JSONException;

public final class CarouselPlugin implements CarouselPluginBindings.TypedFactory {
  public CarouselPluginBindings.TypedMount makeControl(Activity activity, CarouselPluginBindings.Events events) {
    return new Pager(activity, events);
  }

  private static final class Pager extends LinearLayout implements TypedMount {
    final SwipeArea pages;
    final android.graphics.drawable.GradientDrawable panel = new android.graphics.drawable.GradientDrawable();
    final TextView position;
    final Button previous, next;
    final Events events;
    List<Slot> slots = Collections.emptyList();
    int index;
    float pageOffset;
    android.animation.ValueAnimator snap;

    void place(float offset) {
      pageOffset = Math.max(0, Math.min(slots.size() - 1, offset));
      for (int i = 0; i < slots.size(); i++) {
        View slide = slots.get(i).view;
        float delta = i - pageOffset;
        slide.setTranslationX(delta * pages.getWidth());
        slide.setVisibility(Math.abs(delta) < 1 ? VISIBLE : INVISIBLE);
        slide.setImportantForAccessibility(i == index ? IMPORTANT_FOR_ACCESSIBILITY_AUTO
            : IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
      }
    }
    void stopSnap() {
      if (snap != null) snap.cancel();
      snap = null;
    }
    void settle() {
      stopSnap();
      if (pageOffset == index || pages.getWidth() == 0) { place(index); return; }
      snap = android.animation.ValueAnimator.ofFloat(pageOffset, index);
      snap.setDuration(210);
      snap.setInterpolator(new android.view.animation.DecelerateInterpolator());
      snap.addUpdateListener(a -> place((float)a.getAnimatedValue()));
      snap.start();
    }
    int dp(int value) { return Math.round(value * getResources().getDisplayMetrics().density); }
    Pager(Activity activity, Events events) {
      super(activity);
      this.events = events;
      setOrientation(VERTICAL);
      pages = new SwipeArea(activity);
      panel.setCornerRadius(dp(14));
      pages.setBackground(panel);
      pages.setClipToOutline(true);
      pages.setPadding(dp(16), dp(12), dp(16), dp(12));
      addView(pages, new LayoutParams(-1, dp(220)));
      LinearLayout bar = new LinearLayout(activity);
      bar.setGravity(Gravity.CENTER);
      addView(bar, new LayoutParams(-1, -2));
      previous = arrow(activity, "‹", "Previous");
      next = arrow(activity, "›", "Next");
      position = new TextView(activity);
      position.setGravity(Gravity.CENTER);
      bar.addView(previous, new LayoutParams(dp(48), dp(48)));
      bar.addView(position, new LayoutParams(-2, -2));
      bar.addView(next, new LayoutParams(dp(48), dp(48)));
      previous.setOnClickListener(v -> select(index - 1));
      next.setOnClickListener(v -> select(index + 1));
    }
    private Button arrow(Activity activity, String glyph, String label) {
      Button button = new Button(activity, null, android.R.attr.borderlessButtonStyle);
      button.setText(glyph);
      button.setTextSize(28);
      button.setPadding(0, 0, 0, 0);
      button.setContentDescription(label);
      return button;
    }
    @Override public void appearanceChanged(boolean dark) {
      panel.setColor(dark ? 0xff29251f : 0xfffaf4e9);
      panel.setStroke(dp(dark ? 2 : 1), dark ? 0xfff3bd71 : 0xffac9788);
      int ink = dark ? 0xffffd39d : 0xff754431;
      int[][] states = { {-android.R.attr.state_enabled}, {} };
      android.content.res.ColorStateList colors = new android.content.res.ColorStateList(
          states, new int[] { (ink & 0x00ffffff) | 0x66000000, ink });
      previous.setTextColor(colors);
      next.setTextColor(colors);
      position.setTextColor(dark ? 0xffe7dccd : 0xff605349);
    }
    public View view() {
      return this;
    }
    public void apply(Props props, List<Slot> children) {
      Set<View> kept = new HashSet<>();
      for (Slot slot : children) kept.add(slot.view);
      for (int i = pages.getChildCount() - 1; i >= 0; i--)
        if (!kept.contains(pages.getChildAt(i)))
          pages.removeViewAt(i);
      boolean reordered = slots.size() != children.size();
      for (int i = 0; !reordered && i < children.size(); i++)
        reordered = !slots.get(i).key.equals(children.get(i).key);
      int oldIndex = index;
      slots = children;
      index = 0;
      for (int i = 0; i < slots.size(); i++) {
        Slot slot = slots.get(i);
        if (slot.view.getParent() == null)
          pages.addView(slot.view, new FrameLayout.LayoutParams(-1, -2, Gravity.CENTER_VERTICAL));
        if (slot.key.equals(props.selected))
          index = i;
      }
      if (reordered || oldIndex != index) {
        pages.dragValid = false;
        if (reordered) { stopSnap(); place(index); }
        else settle();
      } else place(pageOffset);
      position.setText(slots.isEmpty() ? "No slides" : (index + 1) + " of " + slots.size());
      previous.setEnabled(index > 0);
      next.setEnabled(index + 1 < slots.size());
    }
    void select(int i) {
      if (i >= 0 && i < slots.size() && i != index)
        events.emitSelectionChanged(slots.get(i).key);
    }
    private final class SwipeArea extends FrameLayout {
      private final int slop;
      private float startX, startY;
      private boolean horizontal, vertical, dragValid;
      private float origin;
      @Override protected void onSizeChanged(int w, int h, int oldW, int oldH) {
        super.onSizeChanged(w, h, oldW, oldH);
        place(pageOffset);
      }
      SwipeArea(Activity activity) {
        super(activity);
        slop = ViewConfiguration.get(activity).getScaledTouchSlop();
        setClickable(true);
      }

      @Override public boolean dispatchTouchEvent(MotionEvent event) {
        int action = event.getActionMasked();
        float dx = event.getX() - startX, dy = event.getY() - startY;
        if (action == MotionEvent.ACTION_DOWN) {
          startX = event.getX();
          startY = event.getY();
          horizontal = vertical = false;
          dragValid = true;
          getParent().requestDisallowInterceptTouchEvent(true);
        } else if (action == MotionEvent.ACTION_MOVE && !horizontal && !vertical
            && Math.max(Math.abs(dx), Math.abs(dy)) > slop) {
          horizontal = Math.abs(dx) > Math.abs(dy);
          vertical = !horizontal;
          if (horizontal) {
            stopSnap();
            origin = pageOffset;
            MotionEvent cancel = MotionEvent.obtain(event);
            cancel.setAction(MotionEvent.ACTION_CANCEL);
            super.dispatchTouchEvent(cancel);
            cancel.recycle();
          } else {
            getParent().requestDisallowInterceptTouchEvent(false);
          }
        }
        if (horizontal && dragValid && action == MotionEvent.ACTION_MOVE && getWidth() > 0)
          place(origin - dx / getWidth());
        if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) {
          getParent().requestDisallowInterceptTouchEvent(false);
          if (horizontal && dragValid) {
            float distance = Math.abs(dx);
            long elapsed = Math.max(1, event.getEventTime() - event.getDownTime());
            boolean commit = distance >= getWidth() * .25f ||
                (distance >= dp(28) && distance / elapsed >= dp(1) * .5f);
            settle();
            if (action == MotionEvent.ACTION_UP && commit) select(index + (dx < 0 ? 1 : -1));
          }
        }
        return horizontal || super.dispatchTouchEvent(event);
      }
    }
    public void dispose() {
      stopSnap();
      slots = Collections.emptyList();
    }
  }
}
