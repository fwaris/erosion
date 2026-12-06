package com.erosion.fieldcatch;

import android.app.Activity;
import android.graphics.Bitmap;

/** The activity supplies the camera permission prompt and consumes shared frames synchronously. */
public final class FieldArPlugin implements FieldArPluginBindings.TypedFactory {
    interface Services {
        void requestCamera(CatchArView mount);
        void frame(CatchArView mount, Bitmap bitmap);
        void stopSharing(CatchArView mount);
        void disposed(CatchArView mount);
    }

    private final Services services;
    public FieldArPlugin() { this(null); }
    FieldArPlugin(Services services) { this.services = services; }

    public FieldArPluginBindings.TypedMount makeControl(Activity activity, FieldArPluginBindings.Events events) {
        if (services == null) throw new IllegalStateException("Field Catch AR requires the activity's camera services");
        return new CatchArView(activity, services);
    }
}
