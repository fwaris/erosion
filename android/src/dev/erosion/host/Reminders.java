package dev.erosion.host;

import android.app.*;
import android.content.*;
import android.net.Uri;
import android.os.SystemClock;
import org.json.JSONObject;

public final class Reminders extends BroadcastReceiver {
  private static final String CHANNEL = "local-reminders";
  private static final int FLAGS = PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT;

  private static PendingIntent alarm(Context context, int id, String title, String url) {
    Intent intent = new Intent(context, Reminders.class)
        .putExtra("id", id).putExtra("title", title).putExtra("url", url);
    return PendingIntent.getBroadcast(context, id, intent, FLAGS);
  }

  static String schedule(Context context, JSONObject effect) {
    NotificationManager manager = context.getSystemService(NotificationManager.class);
    manager.createNotificationChannel(new NotificationChannel(CHANNEL, "Reminders", NotificationManager.IMPORTANCE_DEFAULT));
    if (!manager.areNotificationsEnabled() || manager.getNotificationChannel(CHANNEL).getImportance() == 0)
      return "Notifications are disabled";
    int id = effect.optInt("id");
    PendingIntent pending = alarm(context, id, effect.optString("title"), effect.optString("url"));
    AlarmManager alarms = context.getSystemService(AlarmManager.class);
    long trigger = SystemClock.elapsedRealtime() + 1000L * effect.optLong("delay_seconds");
    if (android.os.Build.VERSION.SDK_INT < 31 || alarms.canScheduleExactAlarms())
      alarms.setExactAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, trigger, pending);
    else alarms.setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, trigger, pending);
    return "Reminder scheduled";
  }

  static void cancel(Context context, int id) {
    context.getSystemService(AlarmManager.class).cancel(alarm(context, id, "", ""));
    context.getSystemService(NotificationManager.class).cancel(id);
  }

  @Override public void onReceive(Context context, Intent intent) {
    int id = intent.getIntExtra("id", 0);
    Intent open = new Intent(context, ErosionActivity.class).setAction(Intent.ACTION_VIEW)
        .setData(Uri.parse(intent.getStringExtra("url")))
        .addFlags(Intent.FLAG_ACTIVITY_CLEAR_TOP | Intent.FLAG_ACTIVITY_SINGLE_TOP);
    Notification notification = new Notification.Builder(context, CHANNEL)
        .setSmallIcon(android.R.drawable.ic_popup_reminder).setContentTitle(intent.getStringExtra("title"))
        .setContentText("Tap to open").setAutoCancel(true)
        .setContentIntent(PendingIntent.getActivity(context, id, open, FLAGS)).build();
    context.getSystemService(NotificationManager.class).notify(id, notification);
  }
}
