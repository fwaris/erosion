package dev.erosion.host;

import static dev.erosion.host.ErosionActivity.obj;

import android.app.*;
import android.os.Bundle;
import android.view.MotionEvent;
import android.widget.FrameLayout;
import java.util.*;
import org.json.*;
import org.maplibre.android.MapLibre;
import org.maplibre.android.annotations.*;
import org.maplibre.android.camera.CameraUpdateFactory;
import org.maplibre.android.geometry.LatLng;
import org.maplibre.android.maps.*;
import org.maplibre.android.style.layers.*;
import org.maplibre.android.style.expressions.Expression;
import static org.maplibre.android.style.layers.PropertyFactory.*;

public final class NativeMapSurface
    extends FrameLayout implements NativeMap, Application.ActivityLifecycleCallbacks {
  private final Activity host;
  private final NativeEvent events;
  private final String key;
  private final String style;
  private MapView view;
  private MapLibreMap map;
  private JSONObject latest;
  private static final class CircleOverlay {
    Polygon polygon;
    LatLng center;
    double radius;
    int color;
  }
  private final List<CircleOverlay> circles = new ArrayList<>();
  private final List<Polyline> lines = new ArrayList<>();
  private boolean dark;
  private Boolean appliedDark;
  private long revision = Long.MIN_VALUE;
  private boolean running;
  private final Map<String, Icon> glyphIcons = new HashMap<>();

  private Icon glyphIcon(String glyph) {
    Icon cached = glyphIcons.get(glyph);
    if (cached != null) return cached;
    int side = Math.round(32 * getResources().getDisplayMetrics().density);
    android.graphics.Bitmap bitmap = android.graphics.Bitmap.createBitmap(side, side, android.graphics.Bitmap.Config.ARGB_8888);
    android.graphics.Paint paint = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
    paint.setTextAlign(android.graphics.Paint.Align.CENTER);
    paint.setTextSize(side * .8f);
    paint.setColor(android.graphics.Color.WHITE);
    paint.setShadowLayer(side * .06f, 0, 0, android.graphics.Color.BLACK);
    new android.graphics.Canvas(bitmap).drawText(glyph, side / 2f, (side - paint.ascent() - paint.descent()) / 2f, paint);
    Icon icon = IconFactory.getInstance(host).fromBitmap(bitmap);
    glyphIcons.put(glyph, icon);
    return icon;
  }
  private final Map<Integer, Marker> markers = new HashMap<>();
  private final Map<Long, Integer> ids = new HashMap<>();
  public NativeMapSurface(Activity host, String key, NativeEvent events) {
    super(host);
    this.host = host;
    this.events = events;
    this.key = key;
    MapLibre.getInstance(host.getApplicationContext());
    try {
      style = host.getPackageManager()
                  .getApplicationInfo(host.getPackageName(), 128)
                  .metaData.getString("rust.mapStyle");
    } catch (android.content.pm.PackageManager.NameNotFoundException e) {
      throw new IllegalStateException(e);
    }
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
      ready.setStyle(style.startsWith("https:") ? style : "asset://" + style, loaded -> {
        if (view != surface)
          return;
        map = ready;
        ready.setOnMarkerClickListener(marker -> {
          Integer id = ids.get(marker.getId());
          if (id != null)
            post(() -> events.send(obj("kind", "pick", "key", key, "id", id)));
          return true;
        });
        int[] lastHeading = {-1};
        ready.addOnCameraMoveListener(() -> {
          if (map != ready) return;
          int heading = (int)Math.round(ready.getCameraPosition().bearing + 360.0) % 360;
          if (lastHeading[0] == heading) return;
          lastHeading[0] = heading;
          events.send(obj("kind", "map_heading", "key", key, "degrees", heading));
        });
        ready.addOnCameraIdleListener(() -> {
          if (map != ready)
            return;
          org.maplibre.android.camera.CameraPosition camera = ready.getCameraPosition();
          if (camera.target != null)
            events.send(obj("kind", "map_idle", "key", key, "center",
                obj("latitude", camera.target.getLatitude(), "longitude",
                    camera.target.getLongitude()),
                "zoom", camera.zoom));
        });
        apply();
      });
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
    ids.clear();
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
  public boolean patchOverlays(JSONArray changes) throws org.json.JSONException {
    JSONArray overlays = latest == null ? null : latest.optJSONArray("overlays");
    if (overlays == null) return false;
    for (int i = 0; i < changes.length(); i++) {
      JSONArray change = changes.getJSONArray(i);
      int index = change.getInt(0);
      if (index < 0 || index >= overlays.length()) return false;
      overlays.put(index, change.getJSONObject(1));
    }
    apply();
    return true;
  }
  private static LatLng point(JSONObject json) {
    if (json == null) return null;
    double lat=json.optDouble("latitude"), lon=json.optDouble("longitude");
    if (!Double.isFinite(lat) || !Double.isFinite(lon) || Math.abs(lat)>90 || Math.abs(lon)>180) return null;
    return new LatLng(lat,lon);
  }
  // Repaint the bundled map in place so gestures, annotations and camera position survive.
  private void applyAppearance() {
    if (!"field-map.json".equals(style) || Boolean.valueOf(dark).equals(appliedDark)) return;
    Style loaded = map.getStyle();
    if (loaded == null) return;
    String ground = dark ? "#303b36" : "#E9E6D2";
    String road = dark ? "#66746c" : "#FFFBEE";
    String main = dark ? "#c18d62" : "#CFB68B";
    String ink = dark ? "#eceddd" : "#49504d";
    loaded.getLayer("land").setProperties(backgroundColor(ground));
    loaded.getLayer("street-edges").setProperties(lineColor(dark ? "#222d28" : "#A9AC91"));
    loaded.getLayer("streets").setProperties(lineColor(road));
    loaded.getLayer("main-roads").setProperties(lineColor(main));
    loaded.getLayer("parks").setProperties(fillColor(dark ? "#405d49" : "#B2C79A"));
    loaded.getLayer("water").setProperties(fillColor(dark ? "#304c58" : "#A0C6C4"));
    loaded.getLayer("boundaries").setProperties(lineColor(dark ? "#858f83" : "#9a9a90"));
    loaded.getLayer("roads").setProperties(lineColor(Expression.switchCase(
        Expression.in(Expression.get("class"), Expression.literal(new String[]{"primary","trunk","motorway"})),
        Expression.color(android.graphics.Color.parseColor(main)),Expression.color(android.graphics.Color.parseColor(road)))));
    loaded.getLayer("street-names").setProperties(textColor(ink),textHaloColor(dark ? ground : road));
    loaded.getLayer("places").setProperties(textColor(dark ? ink : "#363d39"),textHaloColor(dark ? ground : road));
    appliedDark = dark;
  }
  private void apply() {
    if (map == null || latest == null)
      return;
    applyAppearance();
    long next = latest.optLong("recenter");
    if (next != revision) {
      revision = next;
      LatLng center=point(latest.optJSONObject("center"));
      double zoom=latest.optDouble("zoom");
      if (center!=null && Double.isFinite(zoom)) map.moveCamera(CameraUpdateFactory.newLatLngZoom(center,zoom));
    }
    JSONArray overlays = latest.optJSONArray("overlays");
    int count = 0;
    int lineCount = 0;
    for (int i = 0; overlays != null && i < overlays.length(); i++) {
      JSONObject overlay = overlays.optJSONObject(i);
      if (overlay == null) continue;
      String hex = overlay.optString("color");
      if (hex.length() != 7 || hex.charAt(0) != '#') continue;
      int color;
      try { color = android.graphics.Color.parseColor(hex); }
      catch (IllegalArgumentException invalid) { continue; }
      String kind = overlay.optString("kind");
      boolean guide = "line_with_endpoint".equals(kind);
      if (guide || "polyline".equals(kind)) {
        List<LatLng> points = new ArrayList<>();
        if (guide) {
          LatLng start = point(overlay.optJSONObject("start")), end = point(overlay.optJSONObject("end"));
          if (start == null || end == null) continue;
          points.add(start);
          points.add(end);
          if (count == circles.size()) circles.add(new CircleOverlay());
          updateCircle(circles.get(count++), end, overlay.optDouble("radius_m"), color);
        } else {
          JSONArray coordinates = overlay.optJSONArray("points");
          for (int j = 0; coordinates != null && j < coordinates.length(); j++) {
            LatLng vertex = point(coordinates.optJSONObject(j));
            if (vertex != null) points.add(vertex);
          }
        }
        if (points.size() < 2) continue;
        if (lineCount == lines.size()) {
          lines.add(map.addPolyline(new PolylineOptions().addAll(points).color(color).width(4)));
        } else {
          Polyline line = lines.get(lineCount);
          if (!points.equals(line.getPoints())) line.setPoints(points);
          if (color != line.getColor()) line.setColor(color);
        }
        lineCount++;
        continue;
      }
      if (!"circle".equals(overlay.optString("kind"))) continue;
      if (count == circles.size()) circles.add(new CircleOverlay());
      updateCircle(circles.get(count++), point(overlay.optJSONObject("center")), overlay.optDouble("radius_m"), color);
    }
    while (lines.size() > lineCount) map.removePolyline(lines.remove(lines.size() - 1));
    while (circles.size() > count) {
      CircleOverlay removed = circles.remove(circles.size() - 1);
      if (removed.polygon != null) map.removePolygon(removed.polygon);
    }
    Set<Integer> gone = new HashSet<>(markers.keySet());
    JSONArray pins = latest.optJSONArray("pins");
    for (int i = 0; i < pins.length(); i++) {
      JSONObject item = pins.optJSONObject(i);
      int id = item.optInt("id");
      LatLng pos = point(item.optJSONObject("point"));
      if (pos==null) continue;
      gone.remove(id);
      String title = item.optString("title");
      Icon icon = item.has("glyph") ? glyphIcon(item.optString("glyph")) : IconFactory.getInstance(host).defaultMarker();
      Marker marker = markers.get(id);
      if (marker == null) {
        MarkerOptions options = new MarkerOptions().position(pos).title(title);
        options.icon(icon);
        marker = map.addMarker(options);
        markers.put(id, marker);
        ids.put(marker.getId(), id);
      } else {
        if (icon != null && !icon.equals(marker.getIcon())) marker.setIcon(icon);
        if (!pos.equals(marker.getPosition()))
          marker.setPosition(pos);
        if (!title.equals(marker.getTitle()))
          marker.setTitle(title);
      }
    }
    for (int id : gone) {
      Marker marker = markers.remove(id);
      ids.remove(marker.getId());
      map.removeMarker(marker);
    }
  }
  private void updateCircle(CircleOverlay overlay, LatLng center, double radius, int color) {
    if (Objects.equals(center, overlay.center) && radius == overlay.radius && color == overlay.color) return;
    overlay.center = center;
    overlay.radius = radius;
    overlay.color = color;
    if (center == null || !Double.isFinite(radius) || radius <= 0) {
      if (overlay.polygon != null) map.removePolygon(overlay.polygon);
      overlay.polygon = null;
      return;
    }
    List<LatLng> ring = new ArrayList<>();
    double arc = radius / 6371000.0, lat = Math.toRadians(center.getLatitude());
    for (int i = 0; i < 64; i++) {
      double angle = i * Math.PI / 32;
      double end = Math.asin(Math.sin(lat)*Math.cos(arc)+Math.cos(lat)*Math.sin(arc)*Math.cos(angle));
      double lon = Math.atan2(Math.sin(angle)*Math.sin(arc)*Math.cos(lat),Math.cos(arc)-Math.sin(lat)*Math.sin(end));
      ring.add(new LatLng(Math.toDegrees(end),center.getLongitude()+Math.toDegrees(lon)));
    }
    if (overlay.polygon == null) overlay.polygon = map.addPolygon(new PolygonOptions().addAll(ring).fillColor(color).alpha(0.25f));
    else {
      overlay.polygon.setPoints(ring);
      overlay.polygon.setFillColor(color);
    }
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
