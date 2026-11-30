package dev.erosion.fixture;

import android.app.Activity;
import android.view.View;
import android.widget.TextView;
import dev.erosion.host.NativePlugins;
import dev.erosion.host.PluginControls.*;
import java.util.List;

public final class Fixture implements FixtureBindings.TypedFactory, NativePlugins.Handler {
  public void start(Activity activity, String method, Object payload, NativePlugins.Call call) {
    call.succeed("fixture");
  }
  public FixtureBindings.TypedMount makeControl(Activity activity, FixtureBindings.Events events) {
    return new FixtureBindings.TypedMount() {
      final TextView label = new TextView(activity);
      public View view() {
        return label;
      }
      public void apply(FixtureBindings.Props props, List<Slot> children) {
        label.setText(Integer.toString(props.count));
      }
      public void dispose() {}
    };
  }
}
