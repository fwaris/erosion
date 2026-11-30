package dev.erosion.host;

import android.app.Activity;
import java.util.ArrayDeque;
import java.util.function.Consumer;
import org.json.JSONObject;

/** One subscription. Producers may call the sink on any thread. Cleanup and delivery run on main. */
public final class NativeStreams {
    public interface Sink {
        void emit(Object value);
        void finish();
        void fail(Object error);
    }
    public interface Provider extends NativePlugins.Handler {
        Runnable subscribe(Activity activity, String method, Object payload, Sink sink);
        default void start(Activity activity, String method, Object payload, NativePlugins.Call call) {
            call.end("unavailable");
        }
    }

    /** One main-queue wake per attachment. A ready handle yields to its peers after each batch. */
    static final class Scheduler {
        private final ArrayDeque<Runnable> ready = new ArrayDeque<>();
        private final Consumer<Runnable> post;
        private boolean scheduled;
        Scheduler(Consumer<Runnable> post) { this.post = post; }
        synchronized void enqueue(Runnable task) {
            ready.addLast(task);
            if (!scheduled) { scheduled = true; post.accept(this::turn); }
        }
        private void turn() {
            Runnable task;
            synchronized (this) { task = ready.removeFirst(); }
            try { task.run(); }
            finally {
                synchronized (this) {
                    if (ready.isEmpty()) scheduled = false;
                    else post.accept(this::turn);
                }
            }
        }
    }

    static final class Channel implements Sink {
        private final ArrayDeque<JSONObject> items = new ArrayDeque<>();
        private final Consumer<Runnable> post;
        private final Consumer<JSONObject> send;
        private final boolean latest;
        private JSONObject terminal;
        private boolean scheduled, closed;
        private Runnable cleanup;

        Channel(boolean latest, Consumer<Runnable> post, Consumer<JSONObject> send) {
            this.latest = latest;
            this.post = post;
            this.send = send;
        }
        public synchronized void emit(Object value) {
            if (closed || terminal != null) return;
            if (latest) items.clear();
            if (items.size() == 128) end("overflow", null);
            else {
                try { items.add(frame("next", value)); }
                catch (IllegalArgumentException invalid) { end("invalid_payload", null); return; }
                wake();
            }
        }
        private JSONObject frame(String kind, Object value) {
            return ErosionActivity.obj("kind", kind, "value", value == null ? JSONObject.NULL : value);
        }
        public void finish() { end("finished", null); }
        public void fail(Object error) { end("failed", error); }
        synchronized void end(String kind, Object value) {
            if (closed || terminal != null) return;
            try {
                terminal = value == null && !kind.equals("failed") ? ErosionActivity.obj("kind",kind) : frame(kind,value);
            } catch (IllegalArgumentException invalid) { terminal = ErosionActivity.obj("kind","invalid_payload"); }
            wake();
        }
        private void wake() {
            if (!scheduled) { scheduled = true; post.accept(this::drain); }
        }
        private void drain() {
            for (int i = 0; i < 8; ++i) {
                JSONObject frame;
                Runnable stop = null;
                synchronized (this) {
                    if (closed) return;
                    if (terminal != null) { stop = cleanup; cleanup = null; }
                    frame = items.pollFirst();
                    if (frame == null) {
                        frame = terminal;
                        if (frame == null) { scheduled = false; return; }
                        closed = true;
                    }
                }
                if (stop != null) stop.run();
                send.accept(frame);
            }
            synchronized (this) {
                if (!closed) post.accept(this::drain);
            }
        }
        synchronized void install(Runnable action) {
            if (closed) { if (action != null) action.run(); }
            else cleanup = action;
        }
        void cancel() {
            Runnable stop;
            synchronized (this) {
                closed = true;
                items.clear();
                stop = cleanup;
                cleanup = null;
            }
            if (stop != null) stop.run();
        }
    }
}
