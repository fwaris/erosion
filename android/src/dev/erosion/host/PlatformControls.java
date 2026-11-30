package dev.erosion.host;

import android.app.Activity;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Bitmap;
import android.graphics.BitmapFactory;
import android.graphics.RectF;
import android.graphics.Typeface;
import android.util.Base64;
import android.util.SparseArray;
import android.graphics.Color;
import android.graphics.Paint;
import android.graphics.Path;
import android.os.Bundle;
import android.speech.RecognitionListener;
import android.speech.RecognizerIntent;
import android.speech.SpeechRecognizer;
import android.content.Intent;
import android.view.MotionEvent;
import android.view.View;
import android.widget.FrameLayout;
import java.util.ArrayList;
import org.json.JSONArray;
import org.json.JSONObject;

interface NativeEvent {
  void send(JSONObject event);
}
interface NativeMap {
  void bind(JSONObject node, boolean dark);
  boolean patchOverlays(JSONArray changes) throws org.json.JSONException;
}

interface NativeVideo {
  void bind(String source, long generation);
  void pause();
  void fullscreen();
  void release();
}

final class InkView extends View {
  private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
  private final NativeEvent events;
  private final String key;
  private final SparseArray<Bitmap> images = new SparseArray<>();
  private JSONArray shapes = new JSONArray();
  private float documentWidth = 1, documentHeight = 1;
  private boolean ink;
  private int activePointer = -1;

  InkView(Context context, String key, NativeEvent events) {
    super(context);
    this.key = key;
    this.events = events;
  }

  void bind(JSONObject node) {
    documentWidth = node.optInt("width", 1);
    documentHeight = node.optInt("height", 1);
    ink = node.optBoolean("ink");
    setFocusable(node.has("accessibility_actions"));
    setContentDescription(node.optString("label"));
    replace(node.optJSONArray("shapes"));
  }

  void replace(JSONArray value) {
    shapes = value;
    images.clear();
    for (int i = 0; value != null && i < value.length(); i++) {
      JSONObject shape = value.optJSONObject(i);
      if (shape != null && "image".equals(shape.optString("shape"))) {
        try {
          byte[] png = Base64.decode(shape.optString("png"), Base64.DEFAULT);
          images.put(i, BitmapFactory.decodeByteArray(png, 0, png.length));
        } catch (IllegalArgumentException ignored) { /* Malformed image payload. */ }
      }
    }
    invalidate();
  }

  private float scale() {
    return Math.max(0.01f, Math.min(getWidth() / documentWidth, getHeight() / documentHeight));
  }

  private float left() { return (getWidth() - documentWidth * scale()) / 2; }
  private float top() { return (getHeight() - documentHeight * scale()) / 2; }

  @Override protected void onDraw(Canvas canvas) {
    super.onDraw(canvas);
    canvas.save();
    canvas.translate(left(), top());
    canvas.scale(scale(), scale());
    canvas.clipRect(0, 0, documentWidth, documentHeight);
    for (int i = 0; shapes != null && i < shapes.length(); i++) {
      JSONObject shape = shapes.optJSONObject(i);
      if ("image".equals(shape.optString("shape"))) {
        Bitmap image = images.get(i);
        if (image != null) {
          float x = number(shape,"x"), y = number(shape,"y");
          canvas.drawBitmap(image, null, new RectF(x, y, x+number(shape,"width"), y+number(shape,"height")), null);
        }
        continue;
      }
      paint.setColor(Color.parseColor(shape.optString("color")));
      if ("text".equals(shape.optString("shape"))) {
        paint.setStyle(Paint.Style.FILL);
        paint.setTextSize(number(shape, "size"));
        JSONObject font = shape.optJSONObject("font");
        String family = font == null ? "sans-serif" : font.optString("family", "sans-serif");
        String style = font == null ? "normal" : font.optString("style");
        int face = style.equals("bold") ? Typeface.BOLD :
            (style.equals("italic") || style.equals("oblique")) ? Typeface.ITALIC : Typeface.NORMAL;
        paint.setTypeface(Typeface.create(family, face));
        paint.setTextAlign(Paint.Align.LEFT);
        String text = shape.optString("text");
        float ax = font == null ? 0.5f : number(font,"anchor_x");
        float ay = font == null ? 0.5f : number(font,"anchor_y");
        canvas.save();
        canvas.translate(number(shape,"x"), number(shape,"y"));
        if (font != null) canvas.rotate(number(font,"rotation"));
        canvas.drawText(text, -ax * paint.measureText(text),
            -paint.ascent() - ay * (paint.descent() - paint.ascent()), paint);
        canvas.restore();
      } else if ("rect".equals(shape.optString("shape"))) {
        paint.setStyle(Paint.Style.FILL);
        float x = number(shape, "x"), y = number(shape, "y");
        canvas.drawRect(x, y, x + number(shape, "width"), y + number(shape, "height"), paint);
      } else if ("path".equals(shape.optString("shape"))) {
        Path path = canvasPath(shape.optJSONArray("path"));
        if ("fill".equals(shape.optString("paint"))) {
          paint.setStyle(Paint.Style.FILL);
        } else {
          if (number(shape, "width") <= 0) continue;
          setStroke(number(shape, "width"));
        }
        canvas.drawPath(path, paint);
      } else {
        JSONArray points = shape.optJSONArray("points");
        if (points == null || points.length() == 0) continue;
        setStroke(number(shape, "width"));
        Path path = new Path();
        JSONObject first = points.optJSONObject(0);
        float x = number(first, "x"), y = number(first, "y");
        path.moveTo(x, y);
        if (points.length() == 1) path.lineTo(x + .01f, y);
        for (int j = 1; j < points.length(); j++) {
          JSONObject point = points.optJSONObject(j);
          path.lineTo(number(point, "x"), number(point, "y"));
        }
        canvas.drawPath(path, paint);
      }
    }
    canvas.restore();
  }

  private static float number(JSONObject object, String key) { return (float) object.optDouble(key, 0); }

  private void setStroke(float width) {
    paint.setStyle(Paint.Style.STROKE);
    paint.setStrokeCap(Paint.Cap.ROUND);
    paint.setStrokeJoin(Paint.Join.ROUND);
    paint.setStrokeWidth(width);
  }

  private static Path canvasPath(JSONArray commands) {
    Path path = new Path();
    for (int i = 0; commands != null && i < commands.length(); i++) {
      JSONObject cmd = commands.optJSONObject(i);
      float x = number(cmd, "x"), y = number(cmd, "y");
      switch (cmd.optString("op")) {
        case "move": path.moveTo(x, y); break;
        case "line": path.lineTo(x, y); break;
        case "quad": path.quadTo(number(cmd, "cx"), number(cmd, "cy"), x, y); break;
        case "cubic":
          path.cubicTo(number(cmd, "cx1"), number(cmd, "cy1"),
              number(cmd, "cx2"), number(cmd, "cy2"), x, y);
          break;
        case "close": path.close(); break;
      }
    }
    return path;
  }

  private JSONObject point(float x, float y) {
    return ErosionActivity.obj("x", Math.max(0, Math.min(documentWidth, (x-left())/scale())),
        "y", Math.max(0, Math.min(documentHeight, (y-top())/scale())));
  }

  @Override public boolean onTouchEvent(MotionEvent event) {
    int action = event.getActionMasked();
    if (action == MotionEvent.ACTION_DOWN) {
      activePointer = event.getPointerId(0);
      // Drawing needs the whole stroke. Let the enclosing scroll view claim a
      // drag on display-only and tap-only canvases (and cancel a pending tap).
      if (ink) getParent().requestDisallowInterceptTouchEvent(true);
    }
    if (activePointer < 0) return false;
    int index = event.findPointerIndex(activePointer);
    if (index < 0 && action != MotionEvent.ACTION_CANCEL) return true;
    JSONArray points = new JSONArray();
    String phase;
    switch (action) {
      case MotionEvent.ACTION_DOWN: phase = "begin"; break;
      case MotionEvent.ACTION_MOVE:
        if (!ink) return true;
        phase = "move";
        for (int i = 0; i < event.getHistorySize(); i++)
          points.put(point(event.getHistoricalX(index, i), event.getHistoricalY(index, i)));
        break;
      case MotionEvent.ACTION_POINTER_UP:
        if (index != event.getActionIndex()) return true;
        // The primary pointer completed while another finger remains down.
      case MotionEvent.ACTION_UP: phase = "end"; break;
      case MotionEvent.ACTION_CANCEL: phase = "cancel"; break;
      default: return true;
    }
    if (index >= 0) points.put(point(event.getX(index), event.getY(index)));
    if (phase.equals("end") || phase.equals("cancel")) activePointer = -1;
    events.send(ErosionActivity.obj("kind", "pointer", "key", key, "phase", phase, "points", points));
    return true;
  }
}

final class SpeechInput {
  private final Activity activity;
  private SpeechRecognizer recognizer;
  boolean isActive() { return recognizer != null; }

  SpeechInput(Activity activity) { this.activity = activity; }

  void start(long generation, NativeEvent output) {
    cancel();
    if (!SpeechRecognizer.isRecognitionAvailable(activity)) {
      emit(output, generation, "unavailable", "");
      return;
    }
    SpeechRecognizer session = SpeechRecognizer.createSpeechRecognizer(activity);
    recognizer = session;
    session.setRecognitionListener(new RecognitionListener() {
      public void onReadyForSpeech(Bundle params) { report("listening", ""); }
      public void onBeginningOfSpeech() {}
      public void onRmsChanged(float value) {}
      public void onBufferReceived(byte[] buffer) {}
      public void onEndOfSpeech() {}
      public void onEvent(int eventType, Bundle params) {}
      public void onError(int code) {
        finish(code == SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS ? "denied" : "error", "");
      }
      public void onPartialResults(Bundle bundle) { report("partial", first(bundle)); }
      public void onResults(Bundle bundle) { finish("final", first(bundle)); }
      private void finish(String state, String value) {
        if (recognizer != session) return;
        recognizer = null;
        session.destroy();
        emit(output, generation, state, value);
      }
      private void report(String state, String value) {
        if (recognizer == session) emit(output, generation, state, value);
      }
    });
    Intent intent = new Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
        .putExtra(RecognizerIntent.EXTRA_LANGUAGE, "en-US")
        .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true);
    try { session.startListening(intent); }
    catch (RuntimeException error) { cancel(); emit(output, generation, "unavailable", ""); }
  }

  private static String first(Bundle bundle) {
    ArrayList<String> results = bundle.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION);
    return results == null || results.isEmpty() ? "" : results.get(0);
  }

  static void emit(NativeEvent output, long generation, String state, String value) {
    output.send(ErosionActivity.obj("kind", "speech", "generation", generation, "state", state, "text", value));
  }

  void finish() { if (recognizer != null) recognizer.stopListening(); }
  void cancel() {
    SpeechRecognizer session = recognizer;
    recognizer = null;
    if (session != null) {
      session.cancel();
      session.destroy();
    }
  }
}

/** Measures intrinsic child widths and wraps before a child exceeds the available line. */
final class FlowLayout extends android.view.ViewGroup {
  int gap;
  int itemWidth;
  FlowLayout(Context context) { super(context); }

  @Override protected void onMeasure(int widthSpec, int heightSpec) {
    int width = MeasureSpec.getSize(widthSpec);
    for (int i = 0; i < getChildCount(); i++) {
      View child = getChildAt(i);
      MarginLayoutParams m = (MarginLayoutParams) child.getLayoutParams();
      if (itemWidth > 0) {
        int w = Math.min(itemWidth, Math.max(0, width - getPaddingLeft() - getPaddingRight() - m.getMarginStart() - m.getMarginEnd()));
        child.measure(MeasureSpec.makeMeasureSpec(w, MeasureSpec.EXACTLY),
            getChildMeasureSpec(heightSpec, getPaddingTop() + getPaddingBottom() + m.topMargin + m.bottomMargin, m.height));
      } else measureChildWithMargins(child, widthSpec, 0, heightSpec, 0);
    }
    setMeasuredDimension(resolveSize(width, widthSpec), resolveSize(lines(width, false), heightSpec));
  }

  @Override protected void onLayout(boolean changed, int l, int t, int r, int b) {
    lines(r - l, true);
  }

  private int lines(int width, boolean place) {
    int available = Math.max(0, width - getPaddingLeft() - getPaddingRight());
    int used = 0, lineHeight = 0, y = getPaddingTop();
    for (int i = 0; i < getChildCount(); i++) {
      View child = getChildAt(i);
      int w = child.getMeasuredWidth(), h = child.getMeasuredHeight();
      MarginLayoutParams m = (MarginLayoutParams) child.getLayoutParams();
      int outerWidth = w + m.getMarginStart() + m.getMarginEnd();
      if (used > 0 && used + gap + outerWidth > available) {
        y += lineHeight + gap;
        used = lineHeight = 0;
      }
      if (used > 0) used += gap;
      used += m.getMarginStart();
      int x = getLayoutDirection() == LAYOUT_DIRECTION_RTL
          ? width - getPaddingRight() - used - w : getPaddingLeft() + used;
      if (place) child.layout(x, y + m.topMargin, x + w, y + m.topMargin + h);
      used += w + m.getMarginEnd();
      lineHeight = Math.max(lineHeight, h + m.topMargin + m.bottomMargin);
    }
    return y + lineHeight + getPaddingBottom();
  }
}
