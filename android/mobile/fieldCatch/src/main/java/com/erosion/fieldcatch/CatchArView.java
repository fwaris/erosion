package com.erosion.fieldcatch;

import android.Manifest;
import android.content.pm.PackageManager;
import android.hardware.*;
import android.view.Gravity;
import com.google.ar.core.Camera;
import android.widget.*;
import com.google.ar.core.*;
import com.google.ar.sceneform.*;
import com.google.ar.sceneform.math.*;
import com.google.ar.sceneform.rendering.*;
import org.json.*;

// A Field Catch-only ARCore camera surface with opt-in view sharing.
final class CatchArView extends FrameLayout implements SensorEventListener {
    static final int CAMERA_REQUEST = 2106;
    private static final double MAX_HEADING_ERROR = Math.toRadians(35);
    private static final long ROTATION_BRIDGE_MS = 1500;
    private static final long MAX_ROTATION_AGE_MS = 250;
    private static final double APPROXIMATE_HEADING = Math.toRadians(25);
    private final FieldCatchActivity host;
    private long lastShared;
    private boolean copyPending;
    private final TextView hint, arrow;
    private final CatchArOverlay overlay;
    private final float[] projection = new float[16];
    private final Button roughHeading;
    private final SensorManager sensors;
    private final float[] orientation = new float[9];
    private long headingTime;
    private boolean headingGood, aligned, approximateAlignment, allowRoughHeading;
    private float headingError = -1;
    private double yaw;
    private float originX, groundY, initialGroundY, originZ;
    private ArSceneView ar;
    private JSONObject data;
    private Pose deviceRotation, trackedDeviceRotation, trackedCamera, displayRotation;
    private long trackedAt;
    private String guidanceMode;
    private final float[] rotation = new float[4];

    CatchArView(FieldCatchActivity host) {
        super(host);
        this.host = host;
        sensors = (SensorManager)host.getSystemService(android.content.Context.SENSOR_SERVICE);
        setBackgroundColor(0xff161e1a);
        hint = label(16); arrow = label(30);
        arrow.setText("↑"); arrow.setVisibility(INVISIBLE);
        addView(hint,new LayoutParams(-1,-2,Gravity.TOP));
        addView(arrow,new LayoutParams(-2,-2));
        overlay = new CatchArOverlay(host);
        addView(overlay, 0, new LayoutParams(-1, -1));
        roughHeading = new Button(host);
        roughHeading.setText("Use rough heading");
        roughHeading.setVisibility(GONE);
        roughHeading.setOnClickListener(ignored -> {
            allowRoughHeading = true;
            roughHeading.setVisibility(GONE);
        });
        LayoutParams action = new LayoutParams(-2, -2, Gravity.BOTTOM | Gravity.CENTER_HORIZONTAL);
        action.bottomMargin = Math.round(16 * getResources().getDisplayMetrics().density);
        addView(roughHeading, action);
    }
    private int dp(int size) {
        return Math.round(size * getResources().getDisplayMetrics().density);
    }
    private TextView label(int size) {
        TextView t = new TextView(host);
        t.setTextColor(0xffffffff); t.setBackgroundColor(0xaa161e1a);
        t.setPadding(8,8,8,8); t.setGravity(Gravity.CENTER); t.setTextSize(size);
        return t;
    }
    private String flightId;
    private long flightStartedMs, flightDurationMs, flightStepMs;
    private JSONArray flightPoints;
    void bind(JSONObject props) {
        if (data != null && data.optBoolean("share_view") && !props.optBoolean("share_view")) {
            host.stopArShare();
        }
        String phase = props.optString("phase");
        if (data == null || !phase.equals(data.optString("phase"))) {
            android.util.Log.i("FieldCatchAR", "Game phase: " + phase);
        }
        data = props;
        JSONObject path = props.optJSONObject("flight_path");
        if (path == null) {
            flightId = null;
            flightPoints = null;
        } else {
            long now = android.os.SystemClock.elapsedRealtime();
            long elapsed = path.optLong("elapsed_ms");
            String id = path.optString("id");
            if (!id.equals(flightId)) {
                flightPoints = path.optJSONArray("points");
                flightStepMs = Math.max(1, path.optLong("step_ms"));
                flightDurationMs = path.optLong("duration_ms");
                flightStartedMs = now - elapsed;
                flightId = id;
                android.util.Log.i("FieldCatchAR", "Started local ball flight playback");
            } else if (elapsed > now - flightStartedMs + flightStepMs) {
                // Catch up to a newer host snapshot without rewinding on a late one.
                flightStartedMs = now - elapsed;
            }
        }
    }
    @Override protected void onAttachedToWindow() {
        super.onAttachedToWindow();
        hint.setText("Checking AR support…");
        checkSupport();
    }
    private void checkSupport() {
        if (!isAttachedToWindow()) return;
        ArCoreApk.Availability availability = ArCoreApk.getInstance().checkAvailability(host);
        if (availability.isTransient()) {postDelayed(this::checkSupport,300);return;}
        if (!availability.isSupported()) {hint.setText("AR tracking unavailable on this device. Use Back to map.");return;}
        if (host.checkSelfPermission(Manifest.permission.CAMERA)!=PackageManager.PERMISSION_GRANTED) {
            host.requestPermissions(new String[]{Manifest.permission.CAMERA}, CAMERA_REQUEST);
            return;
        }
        start();
    }
    void permissionResult(boolean granted) {
        if (!isAttachedToWindow()) return;
        if (granted) start(); else hint.setText("Camera access denied. Use Back to map.");
    }
    private void start() {
        if (ar != null || !isAttachedToWindow()) return;
        Session session=null;
        try {
            if (ArCoreApk.getInstance().requestInstall(host,true)==ArCoreApk.InstallStatus.INSTALL_REQUESTED) {
                hint.setText("After AR services install, reopen View in AR."); return;
            }
            Sensor sensor=sensors.getDefaultSensor(Sensor.TYPE_ROTATION_VECTOR);
            if(sensor==null){hint.setText("Compass unavailable. Use Back to map.");return;}
            session=new Session(host);
            Config config=session.getConfig();
            config.setUpdateMode(Config.UpdateMode.LATEST_CAMERA_IMAGE);
            config.setPlaneFindingMode(Config.PlaneFindingMode.HORIZONTAL);
            session.configure(config);
            ArSceneView surface=new ArSceneView(host);
            ar=surface;
            addView(surface,0,new LayoutParams(-1,-1));
            surface.setSession(session); session=null;
            // Field Catch reads tracked planes for ground height and draws its own
            // landing overlay. Disable Sceneform's mesh and shadow renderables
            // after setSession applies the ARCore configuration, before any frame.
            surface.getPlaneRenderer().setEnabled(false);
            sensors.registerListener(this,sensor,SensorManager.SENSOR_DELAY_GAME);
            hide("Move slowly to establish tracking.");
            surface.getScene().addOnUpdateListener(frameTime->refresh());
            surface.resume();
        } catch(Exception | LinkageError e) {
            android.util.Log.w("FieldCatchAR", "Could not start AR session", e);
            if(session!=null)session.close();
            release();hint.setText("AR camera unavailable. Use Back to map.");
        }
    }
    public void onSensorChanged(SensorEvent event){
        SensorManager.getRotationMatrixFromVector(orientation,event.values);
        headingTime = event.timestamp / 1_000_000;
        SensorManager.getQuaternionFromVector(rotation, event.values);
        deviceRotation = Pose.makeRotation(rotation[1], rotation[2], rotation[3], rotation[0]);
        headingError = event.values.length >= 5 ? event.values[4] : -1;
        // Some rotation-vector sensors give a useful numerical estimate even
        // when the generic accuracy status is unavailable.
        headingGood = Float.isFinite(headingError) && headingError >= 0
            ? headingError <= MAX_HEADING_ERROR
            : event.accuracy >= SensorManager.SENSOR_STATUS_ACCURACY_MEDIUM;
    }
    public void onAccuracyChanged(Sensor sensor, int accuracy) {}
    private void hide(String message) {
        hide(message, false);
    }
    private void hide(String message, boolean canUseRoughHeading) {
        setHint(message);
        arrow.setVisibility(INVISIBLE);
        overlay.hideBall();
        overlay.clearLanding();
        roughHeading.setVisibility(canUseRoughHeading ? VISIBLE : GONE);
    }
    private void setHint(String message) {
        if (!message.contentEquals(hint.getText())) hint.setText(message);
    }
    private void reportGuidance(String mode) {
        if (mode.equals(guidanceMode)) return;
        guidanceMode = mode;
        android.util.Log.i("FieldCatchAR", "Guidance: " + mode);
    }
    private void guideWhileTrackingPaused(String reason, String message) {
        if (!"flight".equals(data.optString("phase"))) {
            reportGuidance(reason);
            hide(message);
            return;
        }
        long now = android.os.SystemClock.elapsedRealtime();
        if (trackedDeviceRotation != null && aligned && now - trackedAt <= ROTATION_BRIDGE_MS
            && now - headingTime <= MAX_ROTATION_AGE_MS) {
            // Follow handset rotation briefly, holding the last tracked camera position.
            // The fallback neither moves the world anchor nor treats GPS as a camera pose.
            Pose change = trackedDeviceRotation.inverse().compose(deviceRotation);
            Pose view = trackedCamera.compose(change).compose(displayRotation).inverse();
            overlay.clearLanding();
            String direction = guideToBall(view, ballTarget(), false, true);
            setHint((direction == null ? "Follow the ball" : direction) + " · Position estimated");
            reportGuidance("rotation-only (" + reason + ")");
        } else {
            hide("Ball in flight · " + message);
            reportGuidance("flight without pose (" + reason + ")");
        }
        shareFrame();
    }
    private Vector3 world(double east,double up,double north){
        return new Vector3(originX+(float)(east*Math.cos(yaw)+north*Math.sin(yaw)),groundY+(float)up,
            originZ+(float)(east*Math.sin(yaw)-north*Math.cos(yaw)));
    }
    private void refresh(){
        if(ar==null||data==null)return;
        Frame frame=ar.getArFrame();
        if (frame == null) {
            guideWhileTrackingPaused("no frame", "Waiting for AR camera tracking.");
            return;
        }
        Camera camera = frame.getCamera();
        if (camera.getTrackingState() != TrackingState.TRACKING) {
            TrackingFailureReason reason = camera.getTrackingFailureReason();
            String message;
            switch (reason) {
                case INSUFFICIENT_LIGHT: message = "Try a brighter area."; break;
                case INSUFFICIENT_FEATURES: message = "Point at textured ground or a nearby landmark."; break;
                case EXCESSIVE_MOTION: message = "Move the phone more slowly."; break;
                default: message = "Tracking limited. Move slowly or use Back to map."; break;
            }
            guideWhileTrackingPaused(reason.name(), message);
            return;
        }
        Pose pose=camera.getPose();
        if(!aligned){
            long headingAge = android.os.SystemClock.elapsedRealtime() - headingTime;
            if (headingTime == 0 || headingAge < 0 || headingAge > 2500) {
                hide("Waiting for compass data. Keep the phone upright or use Back to map.");
                return;
            }
            if (!headingGood && !allowRoughHeading) {
                hide("Compass is uncertain. Move away from metal, or use a rough heading and check the map.", true);
                return;
            }
            long age=System.currentTimeMillis()-data.optLong("fix_ms");
            if(age<0||age>5000){hide("Waiting for a fresh precise location.");return;}
            if(Math.hypot(orientation[2],orientation[5])<0.25){hide("Hold the phone upright to align north.");return;}
            GeomagneticField field=new GeomagneticField((float)data.optDouble("latitude"),(float)data.optDouble("longitude"),0,System.currentTimeMillis());
            double northHeading=Math.atan2(-orientation[2],-orientation[5])+Math.toRadians(field.getDeclination());
            float[] ahead=pose.rotateVector(new float[]{0,0,-1});
            yaw=Math.atan2(ahead[0],-ahead[2])-northHeading;
            JSONArray observer=data.optJSONArray("observer");
            Vector3 offset=world(observer.optDouble(0),0,observer.optDouble(1));
            originX=pose.tx()-offset.x;originZ=pose.tz()-offset.z;groundY=initialGroundY=pose.ty()-1.5f;
            approximateAlignment = !headingGood || !Float.isFinite(headingError) || headingError < 0 || headingError > APPROXIMATE_HEADING;
            aligned = true;
            roughHeading.setVisibility(GONE);
            android.util.Log.i("FieldCatchAR", approximateAlignment ? "Aligned with approximate heading" : "Aligned with compass heading");
        }
        float closest=Float.MAX_VALUE;
        float floor=groundY;
        for(Plane plane:ar.getSession().getAllTrackables(Plane.class)){
            float y=plane.getCenterPose().ty(),delta=Math.abs(y-groundY);
            if(plane.getTrackingState()==TrackingState.TRACKING && plane.getType()==Plane.Type.HORIZONTAL_UPWARD_FACING && y<pose.ty()-0.5f && delta<closest && Math.abs(y-initialGroundY)<0.75f){closest=delta;floor=y;}
        }
        groundY=floor;
        Pose displayPose = camera.getDisplayOrientedPose();
        Pose view = displayPose.inverse();
        camera.getProjectionMatrix(projection, 0, 0.05f, 120f);
        long now = android.os.SystemClock.elapsedRealtime();
        if (deviceRotation != null && now - headingTime <= MAX_ROTATION_AGE_MS) {
            trackedAt = now;
            trackedDeviceRotation = deviceRotation;
            trackedCamera = pose;
            displayRotation = pose.inverse().compose(displayPose).extractRotation();
        }
        reportGuidance("world tracking");
        JSONArray end = data.optJSONArray("landing");
        boolean landed = end != null;
        if (landed) {
            Vector3 center = world(end.optDouble(0), 0.05, end.optDouble(1));
            overlay.setLanding(center, (float)data.optDouble("radius", 12), view, projection);
        } else {
            overlay.clearLanding();
        }
        boolean flying = "flight".equals(data.optString("phase"));
        String guidance = landed ? "Follow the landing beacon"
            : flying ? "Follow the ball" : "Ready for the kick";
        String direction = guideToBall(view, ballTarget(), landed, flying);
        if (direction != null) guidance = direction;
        if (approximateAlignment) guidance += " · Approximate compass. Check the map.";
        setHint(guidance);
        shareFrame();
    }
    private Vector3 ballTarget() {
        JSONArray p = data.optJSONArray("ball");
        double radius = data.optDouble("ball_radius_m", 0.35);
        double east=p.optDouble(0), up=p.optDouble(1), north=p.optDouble(2);
        if (flightPoints != null && flightPoints.length() >= 2) {
            long elapsed = Math.max(0, Math.min(flightDurationMs,
                android.os.SystemClock.elapsedRealtime() - flightStartedMs));
            int index = (int)Math.min(elapsed / flightStepMs, flightPoints.length() - 2);
            JSONArray from = flightPoints.optJSONArray(index);
            JSONArray to = flightPoints.optJSONArray(index + 1);
            long start = index * flightStepMs;
            long endMs = Math.min(start + flightStepMs, flightDurationMs);
            double fraction = (double)(elapsed - start) / Math.max(1, endMs - start);
            east = lerp(from, to, 0, fraction);
            up = lerp(from, to, 1, fraction);
            north = lerp(from, to, 2, fraction);
        }
        return world(east, up + radius, north);
    }
    private static double lerp(JSONArray from, JSONArray to, int axis, double fraction) {
        double origin = from.optDouble(axis);
        return origin + (to.optDouble(axis) - origin) * fraction;
    }
    private String guideToBall(Pose view, Vector3 target, boolean landed, boolean flying) {
        // Use the same display-oriented pose and projection as the AR camera.
        float[] local = view.transformPoint(new float[]{target.x, target.y, target.z});
        boolean ahead = local[2] < -0.05;
        float clipX = projection[0] * local[0] + projection[8] * local[2];
        float clipY = projection[5] * local[1] + projection[9] * local[2];
        float width = getWidth(), height = getHeight();
        if (width < 1 || height < 1) return null;
        float screenX = (1 + clipX / -local[2]) * width / 2;
        float screenY = (1 - clipY / -local[2]) * height / 2;
        float margin = dp(landed ? 24 : 14);
        boolean visible = ahead && screenX >= margin && screenX <= width - margin
            && screenY >= hint.getHeight() + margin && screenY <= height - margin;
        if (visible && !overlay.hasBallInView()) {
            android.util.Log.i("FieldCatchAR", "Ball entered the camera view");
        }
        arrow.setVisibility(visible ? INVISIBLE : VISIBLE);
        if (visible) {
            float pixelsPerMetre = projection[5] * height / (2 * -local[2]);
            float ballRadius = pixelsPerMetre * (float)data.optDouble("ball_radius_m", 0.35);
            float beaconRadius = pixelsPerMetre * (float)data.optDouble("landing_beacon_radius_m", 0);
            overlay.setBall(screenX, screenY, ballRadius, beaconRadius, false);
            return null;
        }
        // A ball behind the camera requires a turn, even when its lateral
        // offset is zero. Never ask the player to tilt to reach it.
        double angle = ahead ? Math.atan2(-clipY, clipX) : (local[0] < 0 ? Math.PI : 0);
        double x = Math.cos(angle), y = Math.sin(angle);
        double horizontal = Math.max(0, width / 2 - arrow.getWidth() / 2f - dp(8));
        double vertical = Math.max(0, height / 2 - hint.getHeight() - arrow.getHeight() / 2f - dp(8));
        double distance = Math.min(horizontal / Math.max(0.001, Math.abs(x)),
            vertical / Math.max(0.001, Math.abs(y)));
        arrow.setX((float)(width / 2 + distance * x - arrow.getWidth() / 2f));
        arrow.setY((float)(height / 2 + distance * y - arrow.getHeight() / 2f));
        arrow.setRotation((float)Math.toDegrees(angle) + 90);
        if (flying) {
            double markerDistance = Math.max(0, distance - dp(30));
            overlay.setBall((float)(width / 2 + markerDistance * x),
                (float)(height / 2 + markerDistance * y), dp(10), 0, true);
        } else {
            overlay.hideBall();
        }
        if (!ahead) return local[0] < 0 ? "Turn left to find the ball" : "Turn right to find the ball";
        if (Math.abs(y) > Math.abs(x)) return y < 0 ? "Ball above · tilt up" : "Ball below · tilt down";
        return x < 0 ? "Ball to the left" : "Ball to the right";
    }
    private void shareFrame() {
        long now = android.os.SystemClock.elapsedRealtime();
        if (!data.optBoolean("share_view") || copyPending || now - lastShared < 160) return;
        ArSceneView surface = ar;
        if (surface == null || !surface.getHolder().getSurface().isValid()) return;
        int width = Math.min(320, surface.getWidth()) & ~1;
        if (width < 2 || surface.getHeight() < 2) return;
        int height = Math.min(640, surface.getHeight() * width / surface.getWidth()) & ~1;
        if (height < 2) return;
        android.graphics.Bitmap frame = android.graphics.Bitmap.createBitmap(width, height,
            android.graphics.Bitmap.Config.ARGB_8888);
        lastShared = now;
        copyPending = true;
        try {
            android.view.PixelCopy.request(surface, frame, result -> {
                copyPending = false;
                try {
                    if (result == android.view.PixelCopy.SUCCESS && ar == surface && data.optBoolean("share_view")) {
                        // PixelCopy returns the camera surface. Add the same overlay
                        // the catcher sees before the encoder downsamples its colors.
                        overlay.drawInto(new android.graphics.Canvas(frame), width, height);
                        org.webrtc.VideoFrame video = new org.webrtc.VideoFrame(
                            asVideoBuffer(frame), 0, System.nanoTime());
                        try { host.sendArFrame(video); } finally { video.release(); }
                    }
                } finally {
                    frame.recycle();
                }
            }, new android.os.Handler(android.os.Looper.getMainLooper()));
        } catch (IllegalArgumentException ignored) {
            copyPending = false;
            frame.recycle();
        }
    }
    private static org.webrtc.NV21Buffer asVideoBuffer(android.graphics.Bitmap frame) {
        int width = frame.getWidth(), height = frame.getHeight(), area = width * height;
        int[] pixels = new int[area];
        frame.getPixels(pixels, 0, width, 0, 0, width, height);
        byte[] yuv = new byte[area * 3 / 2];
        for (int y = 0; y < height; y++) {
            for (int x = 0; x < width; x++) {
                int i = y * width + x, pixel = pixels[i];
                int r = pixel >> 16 & 255, g = pixel >> 8 & 255, b = pixel & 255;
                yuv[i] = (byte)(((66 * r + 129 * g + 25 * b + 128) >> 8) + 16);
                if ((x & 1) == 0 && (y & 1) == 0) {
                    int uv = area + y / 2 * width + x;
                    yuv[uv] = (byte)(((112 * r - 94 * g - 18 * b + 128) >> 8) + 128);
                    yuv[uv + 1] = (byte)(((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128);
                }
            }
        }
        return new org.webrtc.NV21Buffer(yuv, width, height, null);
    }
    private void release(){
        if (data != null && data.optBoolean("share_view")) host.stopArShare();
        sensors.unregisterListener(this);
        if (ar != null) {
            ArSceneView surface = ar;
            ar = null;
            surface.pause();
            CameraStream camera = surface.getCameraStream();
            if (camera != null && camera.cameraStreamRenderable != -1) {
                // Sceneform 1.24's CameraStream cleanup removes the entity from
                // the scene but leaves its renderable referencing the flat camera
                // material. Release it before the material can be reclaimed.
                int entity = camera.cameraStreamRenderable;
                surface.getRenderer().getFilamentScene().remove(entity);
                EngineInstance.getEngine().destroyEntity(entity);
                com.google.android.filament.EntityManager.get().destroy(entity);
                camera.cameraStreamRenderable = -1;
            }
            surface.destroy();
            removeView(surface);
        }
        aligned=false;headingGood=false;originX=originZ=groundY=0;
        trackedCamera = trackedDeviceRotation = deviceRotation = displayRotation = null;
        trackedAt = 0;
        guidanceMode = null;
        allowRoughHeading = false;
        overlay.hideBall();
        overlay.clearLanding();
        headingTime = 0;
        roughHeading.setVisibility(GONE);
    }
    @Override protected void onDetachedFromWindow(){release();super.onDetachedFromWindow();}
}
