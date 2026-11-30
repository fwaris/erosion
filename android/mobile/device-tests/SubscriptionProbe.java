package dev.erosion.host;

import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.List;
import java.util.concurrent.atomic.AtomicInteger;
import org.json.JSONObject;

/** Synthetic producers use the same sink as SDK callbacks, with a deterministic UI scheduler. */
final class SubscriptionProbe {
    static void run() throws Exception {
        ArrayDeque<Runnable> ui = new ArrayDeque<>();
        NativeStreams.Scheduler scheduler = new NativeStreams.Scheduler(ui::add);
        List<JSONObject> noisy = new ArrayList<>(), quiet = new ArrayList<>();
        NativeStreams.Channel ordered = new NativeStreams.Channel(false, scheduler::enqueue, noisy::add);
        NativeStreams.Channel latest = new NativeStreams.Channel(true, scheduler::enqueue, quiet::add);
        AtomicInteger cleanups = new AtomicInteger();
        Thread sdk = new Thread(() -> {
            for (int i = 0; i < 1000; i++) ordered.emit(i);
            for (int i = 0; i < 1000; i++) latest.emit(i);
            latest.finish();
            latest.fail("duplicate");
        });
        sdk.start();
        sdk.join();
        ordered.install(cleanups::incrementAndGet);
        latest.install(cleanups::incrementAndGet);
        check(ui.size() == 1 && noisy.isEmpty() && quiet.isEmpty());
        ui.remove().run();
        check(noisy.size() == 8);
        ui.remove().run();
        check(quiet.size() == 2 && quiet.get(0).getInt("value") == 999 &&
              quiet.get(1).getString("kind").equals("finished"));
        while (!ui.isEmpty()) ui.remove().run();
        check(noisy.size() == 129 && noisy.get(128).getString("kind").equals("overflow"));
        for (int i = 0; i < 128; i++) check(noisy.get(i).getInt("value") == i);
        ordered.cancel();
        latest.cancel();
        check(cleanups.get() == 2);
        NativeStreams.Channel canceled = new NativeStreams.Channel(false, scheduler::enqueue, noisy::add);
        for (int i = 0; i < 24; i++) canceled.emit(i);
        canceled.cancel();
        canceled.install(cleanups::incrementAndGet);
        canceled.emit(100);
        canceled.finish();
        while (!ui.isEmpty()) ui.remove().run();
        check(noisy.size() == 129 && cleanups.get() == 3);
    }
    private static void check(boolean passed) {
        if (!passed) throw new AssertionError("Subscription delivery contract");
    }
}
