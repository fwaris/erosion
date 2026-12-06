package com.erosion.fieldcatch;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.view.View;
import com.google.ar.core.Pose;
import com.google.ar.sceneform.math.Vector3;

/** Draws the same high-contrast game graphics over the camera locally and on the stream. */
final class CatchArOverlay extends View {
    private static final int SEGMENTS = 48;
    private static final float NEAR_METRES = 0.25f;
    private final float[] ringPoints = new float[SEGMENTS * 3];
    private final Path fill = new Path(), edge = new Path();
    private final Path pole = new Path(), pennant = new Path();
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private float ballX, ballY, ballRadius, beaconRadius;
    private boolean ballOffScreen;
    private final float density;

    CatchArOverlay(Context context) {
        super(context);
        density = getResources().getDisplayMetrics().density;
    }

    boolean hasBallInView() { return ballRadius > 0 && !ballOffScreen; }

    void setBall(float x, float y, float radius, float landingRadius, boolean offScreen) {
        if (ballRadius == 0 || ballOffScreen != offScreen) {
            setContentDescription(offScreen ? "Ball outside the camera view" : "Ball in view");
        }
        ballOffScreen = offScreen;
        ballX = x;
        ballY = y;
        ballRadius = radius;
        beaconRadius = landingRadius;
        invalidate();
    }

    void hideBall() {
        if (ballRadius == 0) return;
        ballRadius = 0;
        beaconRadius = 0;
        setContentDescription(null);
        invalidate();
    }

    void clearLanding() {
        if (fill.isEmpty() && edge.isEmpty() && pole.isEmpty()) return;
        fill.rewind();
        edge.rewind();
        pole.rewind();
        pennant.rewind();
        invalidate();
    }

    void setLanding(Vector3 center, float radius, Pose view, float[] projection) {
        fill.rewind();
        edge.rewind();
        float[] local = view.transformPoint(new float[]{center.x, center.y, center.z});
        float[] top = view.transformPoint(new float[]{center.x, center.y + 2, center.z});
        pole.rewind();
        pennant.rewind();
        if (local[2] < -NEAR_METRES && top[2] < -NEAR_METRES) {
            float x = screenX(top[0], top[2], projection), y = screenY(top[1], top[2], projection);
            float dx = screenX(local[0], local[2], projection) - x;
            float dy = screenY(local[1], local[2], projection) - y;
            pole.moveTo(x, y);
            pole.lineTo(x + dx, y + dy);
            pennant.moveTo(x, y);
            pennant.lineTo(x + .4f * dy + .12f * dx, y - .4f * dx + .12f * dy);
            pennant.lineTo(x + .24f * dx, y + .24f * dy);
            pennant.close();
        }
        float[] east = view.rotateVector(new float[]{1, 0, 0});
        float[] south = view.rotateVector(new float[]{0, 0, 1});
        for (int i = 0; i < SEGMENTS; i++) {
            double angle = i * 2 * Math.PI / SEGMENTS;
            float x = (float)Math.cos(angle) * radius, z = (float)Math.sin(angle) * radius;
            for (int axis = 0; axis < 3; axis++) {
                ringPoints[3 * i + axis] = local[axis] + x * east[axis] + z * south[axis];
            }
        }

        boolean started = false;
        for (int i = 0; i < SEGMENTS; i++) {
            int a = i * 3, b = ((i + 1) % SEGMENTS) * 3;
            float ax = ringPoints[a], ay = ringPoints[a + 1], az = ringPoints[a + 2];
            float bx = ringPoints[b], by = ringPoints[b + 1], bz = ringPoints[b + 2];
            if (az > -NEAR_METRES && bz > -NEAR_METRES) continue;
            if (az > -NEAR_METRES || bz > -NEAR_METRES) {
                float t = (-NEAR_METRES - az) / (bz - az);
                float x = ax + (bx - ax) * t, y = ay + (by - ay) * t;
                if (az > -NEAR_METRES) { ax = x; ay = y; az = -NEAR_METRES; }
                else { bx = x; by = y; bz = -NEAR_METRES; }
            }
            float x0 = screenX(ax, az, projection), y0 = screenY(ay, az, projection);
            float x1 = screenX(bx, bz, projection), y1 = screenY(by, bz, projection);
            if (started) fill.lineTo(x0, y0);
            else { fill.moveTo(x0, y0); started = true; }
            fill.lineTo(x1, y1);
            // Only the actual circumference gets an outline. The edge where
            // the ground polygon is clipped by the camera stays invisible.
            edge.moveTo(x0, y0);
            edge.lineTo(x1, y1);
        }
        if (started) fill.close();
        invalidate();
    }

    private float screenX(float x, float z, float[] p) {
        return (1 + (p[0] * x + p[8] * z) / -z) * getWidth() / 2f;
    }

    private float screenY(float y, float z, float[] p) {
        return (1 - (p[5] * y + p[9] * z) / -z) * getHeight() / 2f;
    }

    @Override protected void onDraw(Canvas canvas) {
        drawGraphics(canvas, fill, edge, ballX, ballY, ballRadius);
    }

    void drawInto(Canvas canvas, int width, int height) {
        if (getWidth() == 0 || getHeight() == 0) return;
        canvas.save();
        canvas.scale((float)width / getWidth(), (float)height / getHeight());
        drawGraphics(canvas, fill, edge, ballX, ballY, ballRadius);
        canvas.restore();
    }

    private void drawGraphics(Canvas canvas, Path fill, Path edge, float x, float y, float radius) {
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0x3548e6ac);
        canvas.drawPath(fill, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(3 * density);
        paint.setStrokeCap(Paint.Cap.ROUND);
        paint.setColor(0xd650f1b2);
        canvas.drawPath(edge, paint);
        if (beaconRadius > 0) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(0x582c85ff);
            canvas.drawCircle(x, y, beaconRadius, paint);
            paint.setColor(0x5089c9ff);
            canvas.drawCircle(x - beaconRadius * 0.28f, y - beaconRadius * 0.32f, beaconRadius * 0.26f, paint);
        }
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(2 * density);
        paint.setColor(0xfffaf4e7);
        canvas.drawPath(pole, paint);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xffef4538);
        canvas.drawPath(pennant, paint);
        if (radius == 0) return;
        if (ballOffScreen) {
            paint.setStyle(Paint.Style.FILL);
            paint.setColor(0xb0221c19);
            canvas.drawCircle(x, y, radius, paint);
            paint.setStyle(Paint.Style.STROKE);
            paint.setStrokeWidth(2 * density);
            paint.setColor(0xffffa452);
            canvas.drawCircle(x, y, radius, paint);
            return;
        }

        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xffff781f);
        canvas.drawCircle(x, y, radius, paint);
        paint.setColor(0xffffc77d);
        canvas.drawCircle(x - radius * 0.28f, y - radius * 0.32f, radius * 0.28f, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth(Math.min(density * 1.5f, radius * 0.12f));
        paint.setColor(0xfffff1db);
        canvas.drawCircle(x, y, radius, paint);
    }
}
