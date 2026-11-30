package com.erosion.fieldcatch;

import android.app.Activity;
import android.app.Instrumentation;
import android.content.Intent;
import android.graphics.Bitmap;
import android.graphics.Canvas;
import android.os.Bundle;
import android.os.SystemClock;
import android.view.ViewGroup;
import com.google.ar.core.Pose;
import com.google.ar.sceneform.math.Vector3;
import com.google.ar.sceneform.ArSceneView;
import com.google.ar.sceneform.rendering.EngineInstance;

/** Device-only check. Requires ARCore and camera permission. */
public final class ArCameraProbe extends Instrumentation {
    private CatchArView view;
    private int cameraEntity;
    private boolean landingVisible(boolean show) {
        for (int i = 0; i < view.getChildCount(); i++) {
            if (!(view.getChildAt(i) instanceof CatchArOverlay)) continue;
            CatchArOverlay overlay = (CatchArOverlay)view.getChildAt(i);
            if (show) {
                float[] projection = new float[16];
                projection[0] = projection[5] = 1;
                overlay.setLanding(new Vector3(0, -1, -3), 1, Pose.IDENTITY, projection);
            } else {
                overlay.clearLanding();
            }
            Bitmap frame = Bitmap.createBitmap(240, 240, Bitmap.Config.ARGB_8888);
            try {
                overlay.drawInto(new Canvas(frame), 240, 240);
                int[] pixels = new int[240 * 240];
                frame.getPixels(pixels, 0, 240, 0, 0, 240, 240);
                for (int color : pixels) if (color == 0xffef4538) return true;
                return false;
            } finally {
                frame.recycle();
            }
        }
        return false;
    }

    @Override public void onCreate(Bundle args) { super.onCreate(args); start(); }

    @Override public void onStart() {
        Bundle result = new Bundle();
        try {
            Intent intent = getTargetContext().getPackageManager()
                .getLaunchIntentForPackage(getTargetContext().getPackageName());
            intent.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
            FieldCatchActivity activity = (FieldCatchActivity) startActivitySync(intent);
            for (int visit = 0; visit < 3; visit++) {
                cameraEntity = -1;
                runOnMainSync(() -> {
                    view = new CatchArView(activity);
                    activity.addContentView(view, new ViewGroup.LayoutParams(-1, -1));
                });
                long deadline = SystemClock.elapsedRealtime() + 15000;
                while (cameraEntity == -1 && SystemClock.elapsedRealtime() < deadline) {
                    SystemClock.sleep(100);
                    runOnMainSync(() -> {
                        if (view.getWidth() > 0 && view.getHeight() > 0 && view.getChildAt(0) instanceof ArSceneView) {
                            ArSceneView surface = (ArSceneView)view.getChildAt(0);
                            cameraEntity = surface.getCameraStream().cameraStreamRenderable;
                        }
                    });
                }
                if (cameraEntity == -1) throw new AssertionError("No live AR camera on visit " + visit);
                boolean[] planesConfigured = {false};
                runOnMainSync(() -> {
                    ArSceneView surface = (ArSceneView)view.getChildAt(0);
                    planesConfigured[0] = !surface.getPlaneRenderer().isEnabled()
                        && surface.getSession().getConfig().getPlaneFindingMode()
                            == com.google.ar.core.Config.PlaneFindingMode.HORIZONTAL;
                });
                if (!planesConfigured[0]) throw new AssertionError("Expected ground detection without Sceneform plane meshes");
                boolean[] shown = {false}, cleared = {false};
                runOnMainSync(() -> shown[0] = landingVisible(true));
                Runtime.getRuntime().gc();
                SystemClock.sleep(1500);
                runOnMainSync(() -> cleared[0] = !landingVisible(false));
                if (!shown[0] || !cleared[0]) throw new AssertionError("Landing flag on visit " + visit + ": shown=" + shown[0] + ", cleared=" + cleared[0] + ", viewport=" + view.getWidth() + "x" + view.getHeight());
                runOnMainSync(() -> ((ViewGroup)view.getParent()).removeView(view));
                boolean[] retained = {false};
                runOnMainSync(() -> retained[0] = EngineInstance.getEngine().getRenderableManager().hasComponent(cameraEntity));
                if (retained[0]) throw new AssertionError("Camera renderable survived AR exit");
                view = null;
                Runtime.getRuntime().gc();
            }
            result.putString("stream", "PASS three AR camera visits, landing flag draws and releases");
            finish(Activity.RESULT_OK, result);
        } catch (Throwable error) {
            result.putString("stream", "FAIL " + android.util.Log.getStackTraceString(error));
            finish(Activity.RESULT_CANCELED, result);
        }
    }
}
