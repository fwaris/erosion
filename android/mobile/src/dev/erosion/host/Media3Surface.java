package dev.erosion.host;

import android.app.Activity;
import android.app.Dialog;
import android.net.Uri;
import android.view.ViewGroup;
import android.widget.FrameLayout;
import androidx.media3.common.AudioAttributes;
import androidx.media3.common.MediaItem;
import androidx.media3.common.PlaybackException;
import androidx.media3.common.Player;
import androidx.media3.exoplayer.ExoPlayer;
import androidx.media3.ui.PlayerView;

public final class Media3Surface extends FrameLayout implements NativeVideo {
  private final Activity activity;
  private final String key;
  private final NativeEvent events;
  private final ExoPlayer player;
  private final PlayerView inline;
  private Dialog dialog;
  private PlayerView fullView;
  private long generation = -1;

  public Media3Surface(Activity activity, String key, NativeEvent events) {
    super(activity);
    this.activity = activity;
    this.key = key;
    this.events = events;
    player = new ExoPlayer.Builder(activity).build();
    player.setAudioAttributes(AudioAttributes.DEFAULT, true);
    player.setHandleAudioBecomingNoisy(true);
    inline = new PlayerView(activity);
    inline.setPlayer(player);
    inline.setContentDescription("Video player");
    addView(inline, new FrameLayout.LayoutParams(-1, -1));
    player.addListener(new Player.Listener() {
      @Override public void onPlaybackStateChanged(int state) {
        if (state == Player.STATE_READY) emit("ready");
        if (state == Player.STATE_ENDED) emit("ended");
      }
      @Override public void onPlayerError(PlaybackException error) { emit("failed"); }
    });
  }

  private void emit(String state) {
    long source = generation;
    post(() -> events.send(ErosionActivity.obj("kind", "playback", "key", key, "generation", source, "state", state)));
  }

  public void bind(String source, long next) {
    if (next == generation) return;
    generation = next;
    player.setMediaItem(MediaItem.fromUri(Uri.parse("asset:///" + source + ".mp4")));
    player.prepare();
  }

  public void pause() { player.pause(); }

  public void fullscreen() {
    if (dialog != null) return;
    Dialog full = new Dialog(activity, android.R.style.Theme_Material_NoActionBar_Fullscreen);
    dialog = full;
    PlayerView expanded = new PlayerView(activity);
    fullView = expanded;
    expanded.setContentDescription("Full-screen video player");
    full.setContentView(expanded);
    full.setOnDismissListener(d -> {
      PlayerView.switchTargetView(player, expanded, inline);
      dialog = null;
      fullView = null;
    });
    PlayerView.switchTargetView(player, inline, expanded);
    full.show();
  }

  public void release() {
    if (dialog != null) {
      dialog.setOnDismissListener(null);
      fullView.setPlayer(null);
      dialog.dismiss();
      dialog = null;
      fullView = null;
    }
    inline.setPlayer(null);
    player.release();
  }
}
