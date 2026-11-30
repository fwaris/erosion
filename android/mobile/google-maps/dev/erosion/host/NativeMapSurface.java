package dev.erosion.host;

import static dev.erosion.host.ErosionActivity.obj;

import android.app.*;
import android.os.Bundle;
import android.view.MotionEvent;
import android.widget.FrameLayout;
import java.util.*;
import org.json.*;
import com.google.android.gms.maps.*;
import com.google.android.gms.maps.model.*;

public final class NativeMapSurface extends FrameLayout implements NativeMap, Application.ActivityLifecycleCallbacks {
  private final Activity host;
  private final String key;
  private final NativeEvent events;
  private final Map<Integer, Marker> markers = new HashMap<>();
  private final Map<String, BitmapDescriptor> glyphIcons = new HashMap<>();
  private final Map<Integer, Polyline> lines = new HashMap<>();
  private final Map<Integer, Circle> circles = new HashMap<>();
  private MapView view;
  private GoogleMap map;
  private JSONObject latest;
  private long revision = Long.MIN_VALUE;
  private boolean dark;
  private Boolean appliedDark;
  private boolean running;

  private BitmapDescriptor glyphIcon(String glyph) {
    BitmapDescriptor cached = glyphIcons.get(glyph);
    if (cached != null) return cached;
    int side = Math.round(32 * getResources().getDisplayMetrics().density);
    android.graphics.Bitmap bitmap = android.graphics.Bitmap.createBitmap(side, side, android.graphics.Bitmap.Config.ARGB_8888);
    android.graphics.Paint paint = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
    paint.setTextAlign(android.graphics.Paint.Align.CENTER);
    paint.setTextSize(side * .8f);
    paint.setColor(android.graphics.Color.WHITE);
    paint.setShadowLayer(side * .06f, 0, 0, android.graphics.Color.BLACK);
    new android.graphics.Canvas(bitmap).drawText(glyph, side / 2f, (side - paint.ascent() - paint.descent()) / 2f, paint);
    BitmapDescriptor icon = BitmapDescriptorFactory.fromBitmap(bitmap);
    glyphIcons.put(glyph, icon);
    return icon;
  }
  public NativeMapSurface(Activity host, String key, NativeEvent events) {
    super(host);
    this.host = host;
    this.key = key;
    this.events = events;
  }
  @Override
  public boolean dispatchTouchEvent(MotionEvent event) {
    int action = event.getActionMasked();
    if (action == MotionEvent.ACTION_DOWN) getParent().requestDisallowInterceptTouchEvent(true);
    boolean handled = super.dispatchTouchEvent(event);
    if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL)
      getParent().requestDisallowInterceptTouchEvent(false);
    return handled;
  }
  @Override
  protected void onAttachedToWindow() {
    super.onAttachedToWindow();
    host.getApplication().registerActivityLifecycleCallbacks(this);
    MapView surface = new MapView(host);
    view = surface;
    addView(view, new LayoutParams(-1, -1));
    surface.onCreate(null);
    resume();
    surface.getMapAsync(ready -> {
      if (view != surface)
        return;
      map = ready;
      // Keep Google's attribution clear of the game controls at the bottom of the map.
      int bottom = Math.round(124 * getResources().getDisplayMetrics().density);
      ready.setPadding(0, 0, 0, key.equals("field") ? bottom : 0);
      ready.getUiSettings().setMapToolbarEnabled(false);
      ready.getUiSettings().setZoomControlsEnabled(false);
      ready.setOnMarkerClickListener(marker -> {
        Object id = marker.getTag();
        if (id instanceof Integer) post(() -> events.send(obj("kind", "pick", "key", key, "id", id)));
        return true;
      });
      int[] lastHeading = {-1};
      ready.setOnCameraMoveListener(() -> {
        if (map != ready) return;
        int heading = (int)Math.round(ready.getCameraPosition().bearing + 360.0) % 360;
        if (lastHeading[0] == heading) return;
        lastHeading[0] = heading;
        events.send(obj("kind", "map_heading", "key", key, "degrees", heading));
      });
      ready.setOnCameraIdleListener(() -> {
        if (map != ready) return;
        CameraPosition camera = ready.getCameraPosition();
        events.send(obj("kind", "map_idle", "key", key, "center",
            obj("latitude", camera.target.latitude, "longitude", camera.target.longitude), "zoom", camera.zoom));
      });
      apply();
    });
  }
  @Override
  protected void onDetachedFromWindow() {
    host.getApplication().unregisterActivityLifecycleCallbacks(this);
    pause();
    map = null;
    appliedDark = null;
    circles.clear();
    markers.clear();
    lines.clear();
    glyphIcons.clear();
    revision = Long.MIN_VALUE;
    if (view != null) {
      view.onDestroy();
      removeView(view);
      view = null;
    }
    super.onDetachedFromWindow();
  }
  public void bind(JSONObject node, boolean dark) {
    this.dark = dark;
    latest = node;
    apply();
  }
  public boolean patchOverlays(JSONArray changes) throws JSONException {
    JSONArray overlays = latest == null ? null : latest.optJSONArray("overlays");
    if (overlays == null) return false;
    for (int i = 0; i < changes.length(); i++) {
      JSONArray change = changes.getJSONArray(i);
      int index = change.getInt(0);
      if (index < 0 || index >= overlays.length()) return false;
      JSONObject item = change.getJSONObject(1);
      overlays.put(index, item);
      if (map != null) renderOverlay(index, item);
    }
    return true;
  }
  private static LatLng point(JSONObject json) {
    if (json == null) return null;
    double lat=json.optDouble("latitude"), lon=json.optDouble("longitude");
    if (!Double.isFinite(lat) || !Double.isFinite(lon) || Math.abs(lat)>90 || Math.abs(lon)>180) return null;
    return new LatLng(lat,lon);
  }
  private void apply() {
    if (map == null || latest == null) return;
    if (!Objects.equals(appliedDark, dark)) {
      map.setMapColorScheme(dark ? MapColorScheme.DARK : MapColorScheme.LIGHT);
      appliedDark = dark;
    }
    long next = latest.optLong("recenter");
    LatLng center = point(latest.optJSONObject("center"));
    float zoom = (float)latest.optDouble("zoom");
    if (next != revision && center != null && Float.isFinite(zoom)) {
      map.moveCamera(CameraUpdateFactory.newLatLngZoom(center, zoom));
      revision = next;
    }
    JSONArray overlays = latest.optJSONArray("overlays");
    int count = overlays == null ? 0 : overlays.length();
    for (int i = 0; i < count; i++) renderOverlay(i, overlays.optJSONObject(i));
    for (int i : new HashSet<>(lines.keySet())) if (i >= count) lines.remove(i).remove();
    for (int i : new HashSet<>(circles.keySet())) if (i >= count) circles.remove(i).remove();
    Set<Integer> gone = new HashSet<>(markers.keySet());
    JSONArray pins = latest.optJSONArray("pins");
    for (int i = 0; pins != null && i < pins.length(); i++) {
      JSONObject pin = pins.optJSONObject(i);
      if (pin == null) continue;
      LatLng position = point(pin.optJSONObject("point"));
      if (position == null) continue;
      int id = pin.optInt("id");
      gone.remove(id);
      String title = pin.optString("title");
      BitmapDescriptor icon = pin.has("glyph") ? glyphIcon(pin.optString("glyph")) : null;
      Marker marker = markers.get(id);
      if (marker == null) {
        marker = map.addMarker(new MarkerOptions().position(position).title(title).icon(icon));
        if (marker == null) continue;
        marker.setTag(id);
        markers.put(id, marker);
      } else {
        if (!position.equals(marker.getPosition())) marker.setPosition(position);
        if (!title.equals(marker.getTitle())) marker.setTitle(title);
        marker.setIcon(icon);
      }
    }
    for (int id : gone) markers.remove(id).remove();
  }

  private void renderOverlay(int index, JSONObject item) {
    List<LatLng> points = new ArrayList<>();
    LatLng center = null;
    double radius = 0;
    int color = 0;
    if (item != null) {
      try { color = android.graphics.Color.parseColor(item.optString("color")); }
      catch (IllegalArgumentException invalid) { item = null; }
    }
    if (item != null) {
      radius = item.optDouble("radius_m");
      switch (item.optString("kind")) {
        case "line_with_endpoint":
          LatLng start = point(item.optJSONObject("start"));
          LatLng end = point(item.optJSONObject("end"));
          if (start != null && end != null) {
            points.add(start);
            points.add(end);
            center = end;
          }
          break;
        case "polyline":
          JSONArray path = item.optJSONArray("points");
          for (int i = 0; path != null && i < path.length(); i++) {
            LatLng vertex = point(path.optJSONObject(i));
            if (vertex != null) points.add(vertex);
          }
          break;
        case "circle":
          center = point(item.optJSONObject("center"));
          break;
      }
    }
    float density = getResources().getDisplayMetrics().density;
    Polyline line = lines.get(index);
    if (points.size() >= 2) {
      if (line == null) lines.put(index, map.addPolyline(new PolylineOptions().addAll(points).color(color).width(4 * density)));
      else {
        if (!points.equals(line.getPoints())) line.setPoints(points);
        if (line.getColor() != color) line.setColor(color);
      }
    } else if (line != null) lines.remove(index).remove();

    Circle circle = circles.get(index);
    if (center != null && Double.isFinite(radius) && radius > 0) {
      int fill = (color & 0x00ffffff) | 0x40000000;
      if (circle == null) circles.put(index, map.addCircle(new CircleOptions().center(center).radius(radius)
          .fillColor(fill).strokeColor(color).strokeWidth(density)));
      else {
        if (!center.equals(circle.getCenter())) circle.setCenter(center);
        if (radius != circle.getRadius()) circle.setRadius(radius);
        if (fill != circle.getFillColor()) {
          circle.setFillColor(fill);
          circle.setStrokeColor(color);
        }
      }
    } else if (circle != null) circles.remove(index).remove();
  }
  private void resume() {
    if (!running && view != null) {
      view.onStart();
      view.onResume();
      running = true;
    }
  }
  private void pause() {
    if (running && view != null) {
      view.onPause();
      view.onStop();
      running = false;
    }
  }
  public void onActivityResumed(Activity a) {
    if (a == host)
      resume();
  }
  public void onActivityPaused(Activity a) {
    if (a == host)
      pause();
  }
  public void onActivityStarted(Activity a) {}
  public void onActivityStopped(Activity a) {}
  public void onActivityCreated(Activity a, Bundle b) {}
  public void onActivityDestroyed(Activity a) {}
  public void onActivitySaveInstanceState(Activity a, Bundle b) {}
}
