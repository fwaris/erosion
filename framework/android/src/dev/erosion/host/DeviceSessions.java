package dev.erosion.host;

import static dev.erosion.host.ErosionActivity.obj;

import android.Manifest;
import android.content.*;
import android.content.pm.PackageManager;
import android.location.*;
import android.media.*;
import android.net.Uri;
import android.os.*;
import android.provider.Settings;
import java.io.File;
import java.nio.file.Files;
import java.util.UUID;
import org.json.*;

final class DeviceSessions implements LocationListener {
  private final ErosionActivity host;
  private final Handler main = new Handler(Looper.getMainLooper());
  private final LocationManager locations;
  private final AudioManager audio;
  private MediaRecorder recorder;
  private MediaPlayer player;
  private File partial;
  private long audioId = -1, audioOwner, locationId = -1, locationOwner;
  private JSONObject waiting;
  private long waitingId, waitingOwner;
  private int permissionCode = 300;
  private boolean watching;
  private AudioFocusRequest focus;
  private final Runnable timeout = () -> stopLocation("unavailable");
  private final Runnable progress = new Runnable() {
    public void run() {
      if (player == null)
        return;
      emit(audioOwner, audioId,
          obj("status", "playback", "playing", player.isPlaying(), "duration_ms",
              player.getDuration(), "position_ms", player.getCurrentPosition()));
      if (player.isPlaying())
        main.postDelayed(this, 500);
    }
  };
  DeviceSessions(ErosionActivity host) {
    this.host = host;
    locations = host.getSystemService(LocationManager.class);
    audio = host.getSystemService(AudioManager.class);
  }
  static String feature(String op) {
    switch (op) {
      case "record":
      case "stop_recording":
      case "discard_recording":
      case "play_audio":
      case "resume_audio":
      case "pause_audio":
      case "seek_audio":
        return "audio";
      case "locate":
      case "directions":
        return "location";
      default:
        return op;
    }
  }
  private void emit(long owner, long id, JSONObject outcome) {
    host.capabilityResult(owner, id, outcome);
  }
  private void status(long owner, long id, String status) {
    emit(owner, id, obj("status", status));
  }
  private boolean granted(String p) {
    return host.checkSelfPermission(p) == PackageManager.PERMISSION_GRANTED;
  }
  boolean hasMic() {
    return recorder != null || waiting != null && waiting.optString("op").equals("record");
  }
  void start(long owner, long id, JSONObject req, boolean speech) {
    String op = req.optString("op");
    try {
      boolean location = op.equals("locate"), record = op.equals("record");
      if ((record && (speech || recorder != null || player != null))
          || (location && locationId >= 0)) {
        status(owner, id, "busy");
        return;
      }
      if ((record && !granted(Manifest.permission.RECORD_AUDIO))
          || (location && !granted(Manifest.permission.ACCESS_COARSE_LOCATION))) {
        if (waiting != null) {
          status(owner, id, "busy");
          return;
        }
        waiting = req;
        waitingId = id;
        waitingOwner = owner;
        permissionCode = permissionCode == 899 ? 300 : permissionCode + 1;
        host.requestPermissions(location ? new String[] {Manifest.permission.ACCESS_COARSE_LOCATION,
                                               Manifest.permission.ACCESS_FINE_LOCATION}
                                         : new String[] {Manifest.permission.RECORD_AUDIO},
            permissionCode);
        return;
      }
      switch (op) {
        case "permission":
          String feature = req.optString("feature");
          emit(owner, id,
              obj("status", "permission", "granted",
                  feature.equals("camera")
                      ? host.getPackageManager().hasSystemFeature(PackageManager.FEATURE_CAMERA_ANY)
                      : granted(feature.equals("location")
                                ? Manifest.permission.ACCESS_COARSE_LOCATION
                                : Manifest.permission.RECORD_AUDIO)));
          return;
        case "open_settings":
          host.startActivity(new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS,
              Uri.parse("package:" + host.getPackageName())));
          break;
        case "directions":
          JSONObject point = req.getJSONObject("point");
          String coords = point.getDouble("latitude") + "," + point.getDouble("longitude");
          try {
            host.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("google.navigation:q=" + coords)));
          } catch (ActivityNotFoundException unavailable) {
            host.startActivity(new Intent(Intent.ACTION_VIEW, Uri.parse("https://www.google.com/maps/dir/")
                .buildUpon().appendQueryParameter("api","1").appendQueryParameter("destination",coords).build()));
          }
          break;
        case "locate":
          locationId = id;
          locationOwner = owner;
          watching = req.optBoolean("watch");
          boolean enabled = false;
          for (String provider :
              new String[] {LocationManager.GPS_PROVIDER, LocationManager.NETWORK_PROVIDER}) {
            if (provider.equals(LocationManager.GPS_PROVIDER)
                && !granted(Manifest.permission.ACCESS_FINE_LOCATION))
              continue;
            if (locations.isProviderEnabled(provider)) {
              // A stationary watcher still needs fresh fixes for AR alignment and catch evidence.
              locations.requestLocationUpdates(provider, 1000, watching ? 0f : 2f, this, Looper.getMainLooper());
              enabled = true;
            }
          }
          if (!enabled)
            stopLocation("unavailable");
          else
            main.postDelayed(timeout, 20000);
          return;
        case "record":
          if (!claimAudio()) {
            status(owner, id, "busy");
            return;
          }
          audioOwner = owner;
          audioId = id;
          partial =
              File.createTempFile("memo-", ".part", new File(host.getFilesDir(), "attachments"));
          recorder = new MediaRecorder();
          recorder.setAudioSource(MediaRecorder.AudioSource.MIC);
          recorder.setOutputFormat(MediaRecorder.OutputFormat.MPEG_4);
          recorder.setAudioEncoder(MediaRecorder.AudioEncoder.AAC);
          recorder.setOutputFile(partial.getPath());
          recorder.setOnErrorListener((r, what, extra) -> {
            if (recorder == r)
              endAudio(false, "failed");
          });
          recorder.prepare();
          recorder.start();
          status(owner, id, "recording");
          return;
        case "stop_recording":
        case "discard_recording":
          if (recorder == null) {
            status(owner, id, "unavailable");
            return;
          }
          endAudio(op.equals("stop_recording"), "canceled");
          break;
        case "play_audio":
          if (recorder != null || player != null || speech || !claimAudio()) {
            status(owner, id, "busy");
            return;
          }
          audioId = id;
          audioOwner = owner;
          String asset = req.getJSONObject("asset").getString("id");
          player = new MediaPlayer();
          player.setDataSource(DeviceFiles.resolve(host, asset).getPath());
          player.setOnCompletionListener(p -> {
            if (player == p)
              endAudio(false, "completed");
          });
          player.setOnErrorListener((p, w, e) -> {
            if (player == p)
              endAudio(false, "failed");
            return true;
          });
          player.setOnPreparedListener(p -> {
            if (player == p) {
              p.start();
              progress.run();
            }
          });
          player.prepareAsync();
          return;
        case "pause_audio":
        case "resume_audio":
        case "seek_audio":
          if (player == null) {
            status(owner, id, "unavailable");
            return;
          }
          if (op.equals("pause_audio"))
            player.pause();
          else if (op.equals("resume_audio"))
            player.start();
          else
            player.seekTo(req.optLong("millis"), MediaPlayer.SEEK_CLOSEST);
          main.removeCallbacks(progress);
          progress.run();
          break;
        default:
          status(owner, id, "unavailable");
          return;
      }
      status(owner, id, "completed");
    } catch (Exception e) {
      if (audioId == id) {
        endAudio(false, "failed");
      } else if (locationId == id)
        stopLocation("failed");
      else
        status(owner, id, e instanceof ActivityNotFoundException ? "unavailable" : "failed");
    }
  }
  private boolean claimAudio() {
    focus = new AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN_TRANSIENT)
                .setAudioAttributes(
                    new AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_MEDIA).build())
                .setOnAudioFocusChangeListener(
                    change
                    -> {
                      if (change < 0)
                        endAudio(true, "canceled");
                    },
                    main)
                .build();
    return audio.requestAudioFocus(focus) == AudioManager.AUDIOFOCUS_REQUEST_GRANTED;
  }
  private void endAudio(boolean save, String reason) {
    long id = audioId, owner = audioOwner;
    if (id < 0)
      return;
    audioId = -1;
    main.removeCallbacks(progress);
    JSONObject result = obj("status", reason);
    if (recorder != null) {
      try {
        recorder.stop();
        if (save && partial.length() > 0) {
          String file = UUID.randomUUID() + ".m4a";
          Files.move(partial.toPath(), new File(partial.getParentFile(), file).toPath());
          result = obj(
              "status", "asset", "asset", obj("id", file, "name", "Memo.m4a", "mime", "audio/mp4"));
        }
      } catch (Exception e) {
        result = obj("status", "failed");
      } finally {
        recorder.release();
        recorder = null;
      }
    }
    if (partial != null) {
      partial.delete();
      partial = null;
    }
    if (player != null) {
      player.release();
      player = null;
    }
    if (focus != null) {
      audio.abandonAudioFocusRequest(focus);
      focus = null;
    }
    emit(owner, id, result);
  }
  public void onLocationChanged(Location location) {
    if (locationId < 0)
      return;
    long id = locationId, owner = locationOwner;
    main.removeCallbacks(timeout);
    if (!watching) {
      locations.removeUpdates(this);
      locationId = -1;
    }
    emit(owner, id,
        obj("status", "location", "fix",
            obj("point",
                obj("latitude", location.getLatitude(), "longitude", location.getLongitude()),
                "timestamp_ms", location.getTime(), "accuracy_m", location.getAccuracy(), "reduced",
                !granted(Manifest.permission.ACCESS_FINE_LOCATION))));
  }
  public void onProviderEnabled(String p) {}
  public void onProviderDisabled(String p) {}
  public void onStatusChanged(String p, int status, Bundle extras) {}
  private void stopLocation(String reason) {
    if (locationId < 0)
      return;
    long id = locationId;
    locationId = -1;
    main.removeCallbacks(timeout);
    locations.removeUpdates(this);
    status(locationOwner, id, reason);
  }
  void permission(int code, boolean speech) {
    JSONObject req = waiting;
    if (req == null || code != permissionCode)
      return;
    waiting = null;
    if (granted(req.optString("op").equals("record") ? Manifest.permission.RECORD_AUDIO
                                                     : Manifest.permission.ACCESS_COARSE_LOCATION))
      start(waitingOwner, waitingId, req, speech);
    else
      status(waitingOwner, waitingId, "denied");
  }
  void cancel(long id) {
    if (waiting != null && waitingId == id) {
      waiting = null;
      status(waitingOwner, id, "canceled");
    }
    if (audioId == id)
      endAudio(false, "canceled");
    if (locationId == id)
      stopLocation("canceled");
  }
  void close() {
    if (waiting != null)
      cancel(waitingId);
    if (audioId >= 0)
      endAudio(false, "canceled");
    if (locationId >= 0)
      stopLocation("canceled");
  }
  void background() {
    endAudio(true, "canceled");
    stopLocation("canceled");
  }
}
