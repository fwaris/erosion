package dev.erosion.host;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.graphics.Color;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.MotionEvent;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.SeekBar;
import android.widget.TextView;
import org.json.JSONArray;

public final class SampleProbe extends Instrumentation {
  private Activity activity;
  private String kind;

  private boolean motionOnly, subscriptionsOnly;
  @Override public void onCreate(Bundle args) {
    super.onCreate(args);
    motionOnly = args != null && "motion".equals(args.getString("suite"));
    subscriptionsOnly = args != null && "subscriptions".equals(args.getString("suite"));
    start();
  }

  View find(String id) {
    return activity.getWindow().getDecorView().findViewWithTag(id);
  }
  View required(String id) {
    View view = find(id);
    require(view != null, "Missing " + id);
    return view;
  }
  void click(String key) { required("button/" + key).performClick(); }
  void require(boolean condition, String failure) { if (!condition) throw new AssertionError(failure); }

  @Override public void onStart() {
    Bundle result = new Bundle();
    try {
      String name = getTargetContext().getPackageName();
      kind = getTargetContext().getPackageManager().getApplicationInfo(name,128).metaData.getString("rust.app");
      Intent start = getTargetContext().getPackageManager().getLaunchIntentForPackage(name);
      require(start != null, "No launcher for " + name);
      start.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
      activity = startActivitySync(start);
      waitForIdleSync();
      if (motionOnly) {
        measureMotion(result);
        finish(Activity.RESULT_OK,result);
        return;
      }
      if ("gallery".equals(kind)) SubscriptionProbe.run();
      if (subscriptionsOnly) {
        result.putString("stream","PASS native subscription checks");
        finish(Activity.RESULT_OK,result);
        return;
      }
      if ("gallery".equals(kind)) checkPluginControls();
      runOnMainSync(this::exercise);
      if ("gallery".equals(kind)) {
        exerciseUtilities();
        exerciseMonitor();
      }
      result.putString("stream","PASS " + kind + "\n");
      finish(Activity.RESULT_OK,result);
    } catch (Throwable error) {
      result.putString("stream","FAIL " + android.util.Log.getStackTraceString(error) + "\n");
      finish(Activity.RESULT_CANCELED,result);
    }
  }

  private void exerciseMotion() {
    click("motion");
    View card = required("text/card");
    View first = required("text/first");
    EditText editor = (EditText)required("field/motion-draft");
    editor.requestFocus();
    editor.setText("draft");
    editor.setSelection(2);
    click("animate");
    required("text/notice");
    require(editor.hasFocus() && editor.getSelectionStart() == 2, "Reflow lost editor focus or selection");
    click("pulse");
    click("shake");
    click("animate");
    require(find("text/notice") == null, "Departing notice still in live tree");
    click("animate");
    require(find("text/first") == first && find("text/card") == card, "Motion replaced a keyed view");
    activity.onBackPressed();
  }

  private void checkCanvasPath() {
    InkView view = new InkView(activity, "probe", event -> {});
    view.layout(0, 0, 64, 64);
    JSONArray commands = new JSONArray()
        .put(ErosionActivity.obj("op","move","x",8,"y",32))
        .put(ErosionActivity.obj("op","quad","cx",32,"cy",0,"x",56,"y",32))
        .put(ErosionActivity.obj("op","cubic","cx1",56,"cy1",56,"cx2",8,"cy2",56,"x",8,"y",32))
        .put(ErosionActivity.obj("op","close"));
    JSONArray shapes = new JSONArray()
        .put(ErosionActivity.obj("shape","path","path",commands,"paint","fill","color","#00FF00"))
        .put(ErosionActivity.obj("shape","path","path",commands,"paint","stroke","color","#FF0000","width",4));
    view.bind(ErosionActivity.obj("width",64,"height",64,"shapes",shapes));
    Bitmap image = Bitmap.createBitmap(64,64,Bitmap.Config.ARGB_8888);
    view.draw(new Canvas(image));
    require(image.getPixel(32,32) == Color.GREEN, "Missing path fill");
    require(image.getPixel(32,16) == Color.RED, "Missing quadratic outline");
    require(image.getPixel(32,50) == Color.RED, "Missing cubic outline");
    require(image.getPixel(32,8) == 0, "Unexpected fill outside path");
  }

  private void measureMotion(Bundle result) {
    runOnMainSync(this::exerciseMotion);
    press("motion");
    SystemClock.sleep(400);
    java.util.List<Long> frames = new java.util.ArrayList<>();
    android.view.Window.OnFrameMetricsAvailableListener listener = (window, metrics, dropped) ->
        frames.add(metrics.getMetric(android.view.FrameMetrics.TOTAL_DURATION));
    runOnMainSync(() -> activity.getWindow().addOnFrameMetricsAvailableListener(listener,
        new android.os.Handler(android.os.Looper.getMainLooper())));
    android.util.Log.i("GalleryMotion", "begin");
    for (int i = 0; i < 12; i++) {
      press("animate");
      SystemClock.sleep(400);
    }
    android.util.Log.i("GalleryMotion", "end");
    runOnMainSync(() -> {
      activity.getWindow().removeOnFrameMetricsAvailableListener(listener);
      View card = required("text/card");
      require(Math.abs(card.getAlpha()-0.75f) < 0.01 && Math.abs(card.getScaleX()-0.9f) < 0.01,
          "Card did not settle at the declared target");
      require(Math.abs(card.getRotation()-4f) < 0.01, "Rotation did not reach target");
    });
    java.util.Collections.sort(frames);
    require(!frames.isEmpty(), "No displayed frames captured");
    result.putString("stream", "PASS gallery motion frames=" + frames.size()
        + " medianMs=" + frames.get(frames.size()/2)/1e6
        + " p95Ms=" + frames.get((int)Math.ceil(frames.size()*0.95)-1)/1e6 + "\n");
  }

  private void swipeSlide(boolean left) {
    android.graphics.Rect area = new android.graphics.Rect();
    runOnMainSync(() -> {
      ViewGroup carousel = (ViewGroup)required("plugin_control/dev.erosion.carousel/carousel@1/products");
      require(carousel.getChildAt(0).getGlobalVisibleRect(area), "Slide must be onscreen");
    });
    long start = SystemClock.uptimeMillis();
    for (int i=0;i<=12;i++) {
      float progress = i / 12f;
      float x = area.left + area.width() * (left ? .8f-.6f*progress : .2f+.6f*progress);
      int action = i==0 ? MotionEvent.ACTION_DOWN : i==12 ? MotionEvent.ACTION_UP : MotionEvent.ACTION_MOVE;
      MotionEvent event = MotionEvent.obtain(start,SystemClock.uptimeMillis(),action,x,area.exactCenterY(),0);
      event.setSource(android.view.InputDevice.SOURCE_TOUCHSCREEN);
      sendPointerSync(event);
      event.recycle();
      if (i == 6) {
        waitForIdleSync();
        runOnMainSync(() -> {
          ViewGroup carousel = (ViewGroup)required("plugin_control/dev.erosion.carousel/carousel@1/products");
          ViewGroup viewport = (ViewGroup)carousel.getChildAt(0);
          int partial = 0;
          for (int j = 0; j < viewport.getChildCount(); j++) {
            View slide = viewport.getChildAt(j);
            float shift = Math.abs(slide.getTranslationX());
            if (slide.isShown() && shift > 0 && shift < viewport.getWidth()) partial++;
          }
          require(partial == 2, "Both slides should be visible while the finger is down");
        });
      }
      SystemClock.sleep(14);
    }
    waitForIdleSync();
  }
  private View carouselAction(String label) {
    java.util.ArrayList<View> views = new java.util.ArrayList<>();
    required("plugin_control/dev.erosion.carousel/carousel@1/products").findViewsWithText(views,label,View.FIND_VIEWS_WITH_CONTENT_DESCRIPTION);
    require(views.size()==1, "Expected one carousel action " + label);
    return views.get(0);
  }

  private void checkPluginControls() {
    final String web = "plugin_control/dev.erosion.webview/webview@1/manual";
    press("plugin-controls");
    android.webkit.WebView[] mounted = new android.webkit.WebView[1];
    waitFor(() -> ((android.webkit.WebView)required(web)).getContentHeight()>350, "Bundled WebView document");
    runOnMainSync(() -> {
      mounted[0]=(android.webkit.WebView)required(web);
      mounted[0].scrollTo(0,80);
      int offset=mounted[0].getScrollY();
      require(offset>0,"Bundled document did not scroll");
      click("buy-boots");
      require("Count: 1".contentEquals(required("button/increment").getContentDescription()),"Slide button should dispatch once");
      require(mounted[0]==required(web) && mounted[0].getScrollY()==offset,"Unrelated update replaced or scrolled WebView");
      click("rotate-slides");
      require(mounted[0]==required(web),"Reordering rebuilt unrelated web content");
      click("remove-slide");
      require(find("button/buy-boots")==null,"Removed slide still mounted");
    });
    // The order is gloves, guide after removing boots. Use the native accessibility
    // buttons, then queue another selection immediately before tearing down the mount.
    runOnMainSync(() -> carouselAction("Next").performClick());
    waitFor(() -> ((TextView)required("text/selection")).getText().toString().equals("Sizing guide"),"Native next");
    runOnMainSync(() -> carouselAction("Previous").performClick());
    waitFor(() -> ((TextView)required("text/selection")).getText().toString().equals("Field gloves"),"Native previous");
    swipeSlide(true);
    waitFor(() -> ((TextView)required("text/selection")).getText().toString().equals("Sizing guide"),"Carousel swipe");
    runOnMainSync(() -> {
      ViewGroup carousel = (ViewGroup)required("plugin_control/dev.erosion.carousel/carousel@1/products");
      View viewport = carousel.getChildAt(0);
      View guide = required("plugin_control/dev.erosion.webview/webview@1/slide-guide");
      int[] frame = new int[2], document = new int[2];
      viewport.getLocationOnScreen(frame);
      guide.getLocationOnScreen(document);
      int inset = Math.round(12 * activity.getResources().getDisplayMetrics().density);
      int top = document[1] - frame[1];
      require(guide.getHeight() > 0 && top >= inset &&
          viewport.getHeight() - top - guide.getHeight() >= inset, "Sizing guide overlaps carousel border");
    });
    swipeSlide(false);
    waitFor(() -> ((TextView)required("text/selection")).getText().toString().equals("Field gloves"),"Swipe starting on WebView");
    runOnMainSync(() -> {
      ViewGroup carousel = (ViewGroup)required("plugin_control/dev.erosion.carousel/carousel@1/products");
      int height=Math.round(220*activity.getResources().getDisplayMetrics().density);
      require(carousel.getChildAt(0).getHeight()==height,"Slide viewport changed height");
    });
    press("test-load-error");
    waitFor(() -> ((TextView)required("text/page-status")).getText().toString().startsWith("Could not load:"),"Typed load failure");
    press("test-redirect");
    waitFor(() -> ((TextView)required("text/page-status")).getText().toString().contains("Blocked https://example.invalid/blocked"),"Blocked redirect");
    runOnMainSync(() -> {
      activity.onBackPressed();
      click("plugin-controls");
      require(mounted[0]!=required(web),"Reopened exhibit reused a retired WebView");
      carouselAction("Next").performClick();
      activity.onBackPressed();
      click("plugin-controls");
    });
    waitForIdleSync();
    runOnMainSync(() -> {
      require(((TextView)required("text/selection")).getText().toString().equals("Field boots"),"Retired carousel delivered to replacement");
      activity.onBackPressed();
    });
  }

  private void exercise() {
    switch(kind) {
      case "field-catch":
        View actions = activity.getActionBar().getCustomView();
        int[] toolbar = new int[2], firstLine = new int[2];
        actions.getLocationInWindow(toolbar);
        required("text/match-format").getLocationInWindow(firstLine);
        require(firstLine[1] >= toolbar[1] + actions.getHeight(),
            "Lobby content overlaps the native toolbar");
        required("action_card/open-join").performClick();
        CharSequence page = activity.getTitle();
        require("Field Catch player terms".contentEquals(page) || "Join a Field".contentEquals(page),
            "Expected the first-use terms or the join sheet, saw " + page);
        activity.onBackPressed();
        require("Field Catch".contentEquals(activity.getTitle()), "Back did not return to the lobby");
        required("action_card/create");
        break;
      case "gallery":
        View field = required("field/search");
        click("accent");
        require(field == find("field/search"),"Theme replaced field");
        click("accent");
        click("layout");
        int contentWidth = activity.findViewById(android.R.id.content).getWidth();
        boolean wide = contentWidth / activity.getResources().getDisplayMetrics().density >= 600;
        required((wide ? "row/" : "column/") + "adaptive");
        for (String letter : new String[]{"A", "B", "C"}) {
          TextView panel = (TextView)required("text/adaptive-" + letter);
          android.graphics.drawable.GradientDrawable fill =
              (android.graphics.drawable.GradientDrawable)panel.getBackground();
          float bg = android.graphics.Color.luminance(fill.getColor().getDefaultColor());
          float fg = android.graphics.Color.luminance(panel.getCurrentTextColor());
          require((Math.max(bg,fg)+0.05)/(Math.min(bg,fg)+0.05) >= 4.5, "Low panel label contrast");
        }
        ViewGroup flow = (ViewGroup) required("flow/wrap");
        float density = activity.getResources().getDisplayMetrics().density;
        View styledRow = required("row/row");
        ViewGroup.MarginLayoutParams margins = (ViewGroup.MarginLayoutParams) styledRow.getLayoutParams();
        require(margins.getMarginStart() == Math.round(4 * density) &&
            margins.bottomMargin == Math.round(2 * density), "Row margins");
        require(styledRow.getPaddingTop() == Math.round(12 * density) &&
            styledRow.getPaddingStart() == Math.round(6 * density) &&
            styledRow.getPaddingBottom() == Math.round(8 * density), "Row content insets");
        styledRow.setLayoutDirection(View.LAYOUT_DIRECTION_RTL);
        require(styledRow.getPaddingRight() == Math.round(6 * density) &&
            styledRow.getPaddingLeft() == Math.round(10 * density), "Directional insets in RTL");
        styledRow.setLayoutDirection(View.LAYOUT_DIRECTION_INHERIT);
        require(styledRow.getForeground() != null, "Row outline");
        for (int logicalWidth : new int[]{150,1600}) {
          int width = Math.round(logicalWidth * density);
          flow.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
              View.MeasureSpec.makeMeasureSpec(0, View.MeasureSpec.UNSPECIFIED));
          flow.layout(0, 0, width, flow.getMeasuredHeight());
          View last = flow.getChildAt(flow.getChildCount()-1);
          require(last.getWidth() == Math.round(88 * density), "Panel lost its fixed width");
          require((last.getTop() > flow.getChildAt(0).getTop()) == (logicalWidth == 150),
              "Unexpected wrapping at width " + logicalWidth);
          require(flow.getMeasuredHeight() >= last.getBottom(),"Wrapped row clipped");
        }
        activity.onBackPressed();
        click("projects");
        click("project-0");
        click("edit-task");
        ((android.widget.EditText)required("field/task-draft")).setText("Unsaved task");
        activity.onBackPressed();
        click("edit-task");
        require(((TextView)required("field/task-draft")).getText().toString().equals("Plant the seedlings"),
            "Back kept a discarded editor draft");
        ((android.widget.EditText)required("field/task-draft")).setText("Water the garden");
        click("save-task");
        require(((TextView)required("text/task")).getText().toString().equals("Water the garden"),
            "Saved task did not reach the detail screen");
        activity.onBackPressed();
        activity.onBackPressed();
        exerciseMotion();
        click("inputs");
        require(required("slider/slider") instanceof SeekBar,"Expected a native SeekBar");
        activity.onBackPressed();
        click("list");
        required("list/rows");
        click("insert");
        require(((android.widget.ListView)required("list/rows")).getCount()==1001,"Stable list insert failed");
        activity.onBackPressed();
        checkCanvasPath();
        click("ink");
        require(required("canvas/ink") instanceof InkView,"Gallery drawing exhibit did not mount");
        activity.onBackPressed();
        click("video");
        require(required("video/clip") instanceof NativeVideo,"Gallery clip exhibit did not mount");
        break;
      case "falling-blocks":
        click("play");
        View board = required("canvas/board");
        click("left");
        click("drop");
        click("pause");
        require(((TextView)required("text/state")).getText().toString().equals("Paused"),"Pause failed");
        require(board == find("canvas/board"),"Board surface was remounted");
        break;
      default: throw new AssertionError(kind);
    }
  }

  private void press(String key) { runOnMainSync(() -> click(key)); }
  private void waitFor(java.util.function.BooleanSupplier expectation,String label) {
    long end=SystemClock.elapsedRealtime()+10000;
    boolean[] ok={false};
    while(!ok[0] && SystemClock.elapsedRealtime()<end){
      runOnMainSync(()->ok[0]=expectation.getAsBoolean());
      SystemClock.sleep(60);
    }
    require(ok[0],label);
  }
  private void expectResult(String section, String value) {
    waitFor(()->{
      TextView result = (TextView)find("text/"+section+"-result");
      return result != null && result.getText().toString().equals(value);
    },"Expected "+value);
  }
  private String batchCount() {
    return ((TextView)required("text/batch-count")).getText().toString();
  }
  private void exerciseMonitor() {
    runOnMainSync(() -> activity.onBackPressed());
    press("monitor");
    waitFor(() -> find("button/previous-sample") != null && find("button/previous-sample").isEnabled(),
        "Expected two ALDR samples");
    press("toggle-feed");
    String[] paused = {null};
    String[] selected = {null};
    runOnMainSync(() -> {
      paused[0] = batchCount();
      View chart = required("canvas/aldr-chart");
      require(chart.getContentDescription().toString().contains("ALDR price history"), "Missing accessible chart name");
      click("previous-sample");
      selected[0] = ((TextView)required("text/chart-value")).getText().toString();
      require(selected[0].startsWith("Selected"), "Missing selected quote");
      click("next-sample");
      require(!selected[0].contentEquals(((TextView)required("text/chart-value")).getText()), "Next kept the same quote");
      click("previous-sample");
    });
    SystemClock.sleep(1300);
    runOnMainSync(() -> require(batchCount().equals(paused[0]), "Paused feed updated"));
    press("toggle-feed");
    waitFor(() -> !batchCount().equals(paused[0]), "Feed did not resume");
    runOnMainSync(() -> require(selected[0].contentEquals(((TextView)required("text/chart-value")).getText()),
        "Live feed moved selection"));
    Intent home = new Intent(Intent.ACTION_MAIN).addCategory(Intent.CATEGORY_HOME)
        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
    getTargetContext().startActivity(home);
    waitFor(() -> !activity.hasWindowFocus(), "Gallery did not background");
    waitForIdleSync();
    runOnMainSync(() -> paused[0] = batchCount());
    SystemClock.sleep(1500);
    runOnMainSync(() -> require(batchCount().equals(paused[0]), "Background feed updated"));
    Intent reopen = getTargetContext().getPackageManager()
        .getLaunchIntentForPackage(getTargetContext().getPackageName());
    reopen.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK | Intent.FLAG_ACTIVITY_REORDER_TO_FRONT);
    getTargetContext().startActivity(reopen);
    waitFor(() -> !batchCount().equals(paused[0]), "Foreground feed did not update");
    ActivityMonitor monitor = addMonitor(activity.getClass().getName(), null, false);
    runOnMainSync(() -> activity.recreate());
    Activity replacement = waitForMonitorWithTimeout(monitor, 10000);
    removeMonitor(monitor);
    require(replacement != null, "Gallery activity did not reattach");
    activity = replacement;
    waitForIdleSync();
    runOnMainSync(() -> paused[0] = batchCount());
    waitFor(() -> !batchCount().equals(paused[0]), "Reattached feed did not update");
    runOnMainSync(() -> {
      activity.onBackPressed();
      click("monitor");
      require(batchCount().endsWith(": 0"), "Reopened monitor retained quotes");
      activity.onBackPressed();
    });
  }

  private void exerciseUtilities(){
    runOnMainSync(()->activity.onBackPressed());
    press("device");
    if (!activity.getSystemService(android.app.KeyguardManager.class).isDeviceSecure()) {
      press("unlock");
      expectResult("authentication","Set up a screen lock in device settings, then try again.");
    }
    press("copy"); expectResult("clipboard","Copied “Gallery sample”.");
    press("store"); expectResult("storage","Sample saved.");
    press("read"); expectResult("storage","Stored value: Gallery sample");
    waitFor(activity::hasWindowFocus, "Gallery did not regain focus for clipboard access");
    press("paste"); expectResult("clipboard","Clipboard text: Gallery sample");
    expectResult("storage","Stored value: Gallery sample");
    press("delete"); expectResult("storage","Sample deleted.");
    press("read"); expectResult("storage","No stored value returned.");
    runOnMainSync(()->{
      click("paste");
      activity.onBackPressed();
      click("device");
    });
    waitForIdleSync();
    runOnMainSync(()->require(find("text/clipboard-result")==null, "Previous visit supplied a result"));
  }
}
