package dev.erosion.host;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import org.json.JSONObject;
import java.util.HashMap;
import java.util.Map;

/** One instance per host attachment. All methods and completions run on the UI thread. */
public final class NativePlugins {
    public interface Handler {
        void start(Activity activity, String method, Object payload, Call call);
    }
    public interface Registry {
        void register(Map<String, Handler> handlers);
        default void controls(Map<String, PluginControls.Factory> controls) {}
    }
    public interface ActivityResult {
        void complete(int result, Intent data);
    }
    public interface PermissionResult {
        void complete(String[] permissions, int[] grants);
    }
    public interface Call {
        void succeed(Object payload);
        void end(String status);
        void launch(Intent intent, ActivityResult result);
        void requestPermissions(String[] permissions, PermissionResult result);
        void onCancel(Runnable cleanup);
    }
    private final android.os.Handler main = new android.os.Handler(android.os.Looper.getMainLooper());
    private final NativeStreams.Scheduler scheduler = new NativeStreams.Scheduler(main::post);
    private final ErosionActivity host;
    final Map<String, PluginControls.Factory> controls = new HashMap<>();
    private final Map<String, Handler> handlers = new HashMap<>();
    private final Map<Long, Pending> active = new HashMap<>();
    private final Map<Integer, Pending> launches = new HashMap<>();
    // Activity results can outlive an Activity instance. Never reuse a live process's codes.
    static final int FIRST_REQUEST_CODE = 0x4000;
    private static int nextCode = FIRST_REQUEST_CODE;

    NativePlugins(ErosionActivity host) {
        this.host = host;
        try {
            Registry registry = (Registry)Class.forName("dev.erosion.generated.PluginRegistry")
                .getDeclaredConstructor().newInstance();
            registry.register(handlers);
            registry.controls(controls);
        } catch (ClassNotFoundException unused) {
            // Applications without generated plugin sources have no registrations.
        } catch (ReflectiveOperationException error) {
            throw new IllegalStateException("Invalid Erosion plugin registry", error);
        }
    }

    private final class Pending implements Call {
        final long source, id;
        int code;
        ActivityResult receive;
        PermissionResult permission;
        Runnable cleanup;

        Pending(long source, long id) { this.source = source; this.id = id; }
        void finish(JSONObject outcome) {
            if (active.remove(id) != this) return;
            launches.remove(code);
            host.capabilityResult(source, id, outcome);
        }
        public void succeed(Object value) {
            finish(ErosionActivity.obj("status", "plugin", "payload", value == null ? JSONObject.NULL : value));
        }
        public void end(String status) {
            if (!java.util.Arrays.asList("canceled", "failed", "busy", "denied", "unavailable").contains(status))
                status = "failed";
            finish(ErosionActivity.obj("status", status));
        }
        public void onCancel(Runnable action) { cleanup = action; }
        private boolean reserve() {
            if (active.get(id) != this) return false;
            if (nextCode > 0xffff || code != 0) { end("busy"); return false; }
            code = nextCode++;
            launches.put(code, this);
            return true;
        }
        public void launch(Intent intent, ActivityResult callback) {
            if (!reserve()) return;
            receive = callback;
            host.startActivityForResult(intent, code);
        }
        public void requestPermissions(String[] permissions, PermissionResult callback) {
            if (!reserve()) return;
            permission = callback;
            host.requestPermissions(permissions, code);
        }
    }

    private static java.lang.ref.WeakReference<NativePlugins> attachment = new java.lang.ref.WeakReference<>(null);
    private boolean closed;
    void attach() {
        NativePlugins previous = attachment.get();
        if (previous != null && previous != this) previous.close();
        attachment = new java.lang.ref.WeakReference<>(this);
    }

    private final Map<Long, NativeStreams.Channel> streams = new HashMap<>();

    void subscribe(long owner, long id, JSONObject source, String policy, NativeStreams.Provider builtin) {
        if (closed) return;
        Handler handler = builtin != null ? builtin : handlers.get(source.optString("library"));
        NativeStreams.Channel channel = new NativeStreams.Channel(policy.equals("latest"),
            scheduler::enqueue,
            frame -> {
                if (!frame.optString("kind").equals("next")) streams.remove(id);
                host.dispatch(owner, ErosionActivity.obj("kind","capability_result","id",id,
                    "outcome",ErosionActivity.obj("status","stream","event",frame)));
            });
        streams.put(id, channel);
        if (!(handler instanceof NativeStreams.Provider)) { channel.end("unavailable",null); return; }
        try {
            channel.install(((NativeStreams.Provider)handler).subscribe(host, source.optString("method"), source.opt("payload"), channel));
        } catch (RuntimeException error) { channel.end("unavailable",null); }
    }

    void start(long source, long id, JSONObject request) {
        if (closed) return;
        Pending call = new Pending(source, id);
        active.put(id, call);
        Handler handler = handlers.get(request.optString("library"));
        if (handler == null) { call.end("unavailable"); return; }
        try {
            handler.start(host, request.optString("method"), request.opt("payload"), call);
        } catch (ActivityNotFoundException missing) { call.end("unavailable"); }
        catch (RuntimeException failure) { call.end("failed"); }
    }

    boolean result(int code, int status, Intent data) {
        Pending call = launches.remove(code);
        if (call == null) return false;
        call.code = 0;
        try { call.receive.complete(status, data); }
        catch (RuntimeException failure) { call.end("failed"); }
        return true;
    }

    boolean permissionResult(int code, String[] permissions, int[] grants) {
        Pending call = launches.remove(code);
        if (call == null) return false;
        call.code = 0;
        PermissionResult callback = call.permission;
        call.permission = null;
        try { callback.complete(permissions, grants); }
        catch (RuntimeException failure) { call.end("failed"); }
        return true;
    }

    void cancel(long id) {
        NativeStreams.Channel stream = streams.remove(id);
        if (stream != null) stream.cancel();
        Pending call = active.remove(id);
        if (call == null) return;
        if (launches.remove(call.code) != null && call.permission == null) host.finishActivity(call.code);
        if (call.cleanup != null) call.cleanup.run();
    }

    void close() {
        closed = true;
        for (long id : new java.util.ArrayList<>(streams.keySet())) cancel(id);
        for (long id : new java.util.ArrayList<>(active.keySet())) cancel(id);
    }
}
