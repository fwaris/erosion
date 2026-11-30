package dev.erosion.host;

import static dev.erosion.host.ErosionActivity.obj;

import android.app.Activity;
import android.content.*;
import android.database.Cursor;
import android.graphics.ImageDecoder;
import android.net.Uri;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.provider.MediaStore;
import android.provider.OpenableColumns;
import android.webkit.MimeTypeMap;
import android.widget.ImageView;
import java.io.*;
import java.nio.file.Files;
import java.util.*;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.*;

/** Main-thread ownership, with provider I/O on a worker. Retained across configuration changes. */
final class DeviceFiles {
  // The Rust engine also survives Activity recreation within this process.
  private static DeviceFiles instance;
  static DeviceFiles attach(ErosionActivity activity) {
    if (instance == null)
      instance = new DeviceFiles(activity);
    instance.host = activity;
    if (instance.delivery != null) {
      instance.delivery.run();
      instance.delivery = null;
    }
    return instance;
  }
  void detach(ErosionActivity activity) {
    if (host == activity)
      host = null;
  }
  private Runnable delivery;
  private static final ExecutorService io = Executors.newSingleThreadExecutor();
  private final Handler main = new Handler(Looper.getMainLooper());
  private ErosionActivity host;
  private final Context context;
  private final File assets, stage;
  private int sequence = 1000;
  private Task active;
  private static final class Task {
    long owner, id;
    int code;
    JSONObject request;
    File temporary;
    volatile boolean canceled;
  }

  private DeviceFiles(ErosionActivity activity) {
    host = activity;
    context = activity.getApplicationContext();
    assets = new File(context.getFilesDir(), "attachments");
    stage = new File(context.getCacheDir(), "capture");
    assets.mkdirs();
    stage.mkdirs();
    File[] leftovers = stage.listFiles();
    if (leftovers != null)
      for (File f : leftovers) f.delete();
    File[] partials = assets.listFiles((dir, name) -> name.endsWith(".part"));
    if (partials != null)
      for (File f : partials) f.delete();
  }

  void close() {
    if (active != null)
      cancel(active.id);
  }
  int pendingCode() {
    return active == null ? -1 : active.code;
  }
  void cancel(long id) {
    Task task = active;
    if (task == null || task.id != id)
      return;
    task.canceled = true;
    if (host != null)
      host.finishActivity(task.code);
    finish(task, obj("status", "canceled"));
  }
  private void finish(Task task, JSONObject outcome) {
    if (task.temporary != null)
      task.temporary.delete();
    if (task != active)
      return;
    active = null;
    if (host != null)
      host.capabilityResult(task.owner, task.id, outcome);
    else
      delivery = () -> host.capabilityResult(task.owner, task.id, outcome);
  }
  private Uri grant(File file, String folder) {
    return new Uri.Builder()
        .scheme("content")
        .authority(context.getPackageName() + ".attachments")
        .appendPath(folder)
        .appendPath(file.getName())
        .build();
  }
  private File resolve(String id) throws IOException {
    return resolve(context,id);
  }
  static File resolve(Context context, String id) throws IOException {
    if (!id.matches("[a-f0-9-]{36}(\\.[a-zA-Z0-9]{1,12})?"))
      throw new IOException("Invalid asset");
    File file = new File(new File(context.getFilesDir(), "attachments"), id);
    if (!file.isFile())
      throw new FileNotFoundException();
    return file;
  }
  void start(long owner, long id, JSONObject req) {
    if (active != null) {
      host.capabilityResult(owner, id, obj("status", "busy"));
      return;
    }
    Task task = new Task();
    active = task;
    task.owner = owner;
    task.id = id;
    task.request = req;
    task.code = sequence++;
    if (sequence >= NativePlugins.FIRST_REQUEST_CODE)
      sequence = 1000;
    try {
      Intent intent;
      switch (req.getString("op")) {
        case "capture_photo":
          task.temporary = File.createTempFile("shot-", ".jpg", stage);
          Uri output = grant(task.temporary, "capture");
          intent =
              new Intent(MediaStore.ACTION_IMAGE_CAPTURE).putExtra(MediaStore.EXTRA_OUTPUT, output);
          intent.setClipData(ClipData.newRawUri("Photo", output));
          intent.addFlags(
              Intent.FLAG_GRANT_WRITE_URI_PERMISSION | Intent.FLAG_GRANT_READ_URI_PERMISSION);
          break;
        case "pick_photo":
          if (Build.VERSION.SDK_INT >= 33) {
            intent = new Intent(MediaStore.ACTION_PICK_IMAGES).setType("image/*");
            break;
          }
          intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                       .addCategory(Intent.CATEGORY_OPENABLE)
                       .setType("image/*");
          break;
        case "import_document":
          intent = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                       .addCategory(Intent.CATEGORY_OPENABLE)
                       .setType("*/*");
          break;
        case "export":
          JSONObject item = req.getJSONObject("asset");
          resolve(item.getString("id"));
          intent = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                       .addCategory(Intent.CATEGORY_OPENABLE)
                       .setType(item.getString("mime"))
                       .putExtra(Intent.EXTRA_TITLE, item.getString("name"));
          break;
        case "share":
          JSONArray items = req.getJSONArray("assets");
          ArrayList<Uri> streams = new ArrayList<>();
          for (int i = 0; i < items.length(); i++)
            streams.add(grant(resolve(items.getJSONObject(i).getString("id")), "attachments"));
          intent =
              new Intent(streams.size() > 1 ? Intent.ACTION_SEND_MULTIPLE : Intent.ACTION_SEND);
          intent.setType(streams.isEmpty() ? "text/plain"
                  : streams.size() == 1    ? items.getJSONObject(0).getString("mime")
                                           : "*/*");
          intent.putExtra(Intent.EXTRA_TEXT, req.optString("text"));
          if (!streams.isEmpty()) {
            ClipData clip = ClipData.newRawUri("Attachment", streams.get(0));
            for (int i = 1; i < streams.size(); i++)
              clip.addItem(new ClipData.Item(streams.get(i)));
            intent.setClipData(clip);
            intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (streams.size() == 1)
              intent.putExtra(Intent.EXTRA_STREAM, streams.get(0));
            else
              intent.putParcelableArrayListExtra(Intent.EXTRA_STREAM, streams);
          }
          host.startActivity(Intent.createChooser(intent, null));
          finish(task, obj("status", "presented"));
          return;
        default:
          finish(task, obj("status", "unavailable"));
          return;
      }
      host.startActivityForResult(intent, task.code);
    } catch (ActivityNotFoundException e) {
      finish(task, obj("status", "unavailable"));
    } catch (SecurityException e) {
      finish(task, obj("status", "denied"));
    } catch (Exception e) {
      finish(task, obj("status", "failed"));
    }
  }

  private String displayName(Uri source) {
    try (Cursor c = context.getContentResolver().query(
             source, new String[] {OpenableColumns.DISPLAY_NAME}, null, null, null)) {
      if (c != null && c.moveToFirst() && !c.isNull(0))
        return new File(c.getString(0)).getName();
    }
    return "Document";
  }
  private void copy(Task task, InputStream in, OutputStream out) throws IOException {
    try (InputStream input = in; OutputStream output = out) {
      if (input == null || output == null)
        throw new IOException("Missing stream");
      byte[] buffer = new byte[32768];
      int n;
      while ((n = input.read(buffer)) != -1) {
        if (task.canceled)
          throw new InterruptedIOException();
        output.write(buffer, 0, n);
      }
    }
  }
  void result(int code, int status, Intent data) {
    Task task = active;
    if (task == null || code != task.code)
      return;
    if (status != Activity.RESULT_OK) {
      finish(task, obj("status", "canceled"));
      return;
    }
    Uri uri = data == null ? null : data.getData();
    io.execute(() -> {
      File partial = null;
      try {
        ContentResolver provider = context.getContentResolver();
        if ("export".equals(task.request.optString("op"))) {
          copy(task,
              new FileInputStream(resolve(task.request.getJSONObject("asset").getString("id"))),
              provider.openOutputStream(uri, "wt"));
          main.post(() -> finish(task, obj("status", "completed")));
          return;
        }
        boolean camera = task.temporary != null;
        String mime = camera ? "image/jpeg" : provider.getType(uri);
        if (mime == null)
          mime = "application/octet-stream";
        String name = camera ? "Photo.jpg" : displayName(uri);
        String ext = MimeTypeMap.getSingleton().getExtensionFromMimeType(mime);
        String id = UUID.randomUUID().toString() + (ext == null ? "" : "." + ext);
        File dest = new File(assets, id);
        partial = new File(assets, id + ".part");
        copy(task, camera ? new FileInputStream(task.temporary) : provider.openInputStream(uri),
            new FileOutputStream(partial));
        if (camera && partial.length() == 0)
          throw new IOException("Empty photo");
        Files.move(partial.toPath(), dest.toPath());
        JSONObject item = obj("id", id, "mime", mime, "name", name);
        main.post(() -> {
          if (task != active)
            dest.delete();
          else
            finish(task, obj("status", "asset", "asset", item));
        });
      } catch (Exception e) {
        main.post(() -> finish(task, obj("status", "failed")));
      } finally {
        if (partial != null)
          partial.delete();
      }
    });
  }

  static void thumbnail(Context context, ImageView view, String id) {
    String tag = "private:" + id;
    view.setImageDrawable(null);
    io.execute(() -> {
      try {
        android.graphics.Bitmap image = ImageDecoder.decodeBitmap(
            ImageDecoder.createSource(resolve(context,id)),
            (decoder, info, src)
                -> decoder.setTargetSampleSize(Math.max(
                    1, Math.max(info.getSize().getWidth(), info.getSize().getHeight()) / 512)));
        view.post(() -> {
          if (tag.equals(thumbnails.get(view)))
            view.setImageBitmap(image);
        });
      } catch (IOException ignored) {
      }
    });
  }
  static final WeakHashMap<ImageView, String> thumbnails = new WeakHashMap<>();
}
