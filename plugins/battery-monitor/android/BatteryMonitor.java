package dev.erosion.battery;

import android.app.Activity;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.os.BatteryManager;
import dev.erosion.host.NativeStreams;
import org.json.JSONException;
import org.json.JSONObject;

public final class BatteryMonitor implements NativeStreams.Provider {
    public Runnable subscribe(Activity activity, String method, Object payload, NativeStreams.Sink sink) {
        if (!"watch".equals(method)) { sink.fail("unknown_method"); return () -> {}; }
        BroadcastReceiver receiver = new BroadcastReceiver() {
            public void onReceive(Context context, Intent intent) {
                int level = intent.getIntExtra(BatteryManager.EXTRA_LEVEL, -1);
                int scale = intent.getIntExtra(BatteryManager.EXTRA_SCALE, -1);
                int status = intent.getIntExtra(BatteryManager.EXTRA_STATUS, BatteryManager.BATTERY_STATUS_UNKNOWN);
                try {
                    JSONObject reading = new JSONObject();
                    reading.put("percent", level < 0 || scale <= 0 || level > scale ? JSONObject.NULL : Math.round(100f * level / scale));
                    reading.put("charging", status == BatteryManager.BATTERY_STATUS_UNKNOWN ? JSONObject.NULL :
                        status == BatteryManager.BATTERY_STATUS_CHARGING || status == BatteryManager.BATTERY_STATUS_FULL);
                    sink.emit(reading);
                } catch (JSONException error) { sink.fail("invalid_reading"); }
            }
        };
        activity.registerReceiver(receiver, new IntentFilter(Intent.ACTION_BATTERY_CHANGED));
        return () -> activity.unregisterReceiver(receiver);
    }
}
