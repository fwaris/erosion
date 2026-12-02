package dev.erosion.host;

import android.app.Activity;
import android.os.*;
import android.text.*;
import android.util.Log;
import android.view.View;
import android.widget.*;
import android.window.OnBackInvokedCallback;
import android.window.OnBackInvokedDispatcher;
import java.io.File;
import java.nio.charset.StandardCharsets;
import org.json.*;

public class ErosionActivity extends Activity {
  private final Handler main = new Handler(Looper.getMainLooper());
  private FrameLayout host;
  private int systemTopInset;
  private long route = -1;
  private String app;
  private JSONObject palette;
  private JSONObject strata;
  private int onAccent;
  private int positive;
  private ImageButton strataMark;
  private LinearLayout headerButtons;
  private String appearance;
  private boolean darkAppearance() {
    if ("Basalt".equals(appearance)) return true;
    if ("Chalk".equals(appearance)) return false;
    return (getResources().getConfiguration().uiMode &
        android.content.res.Configuration.UI_MODE_NIGHT_MASK) == android.content.res.Configuration.UI_MODE_NIGHT_YES;
  }
  @Override public void onConfigurationChanged(android.content.res.Configuration config) {
    super.onConfigurationChanged(config);
    if (strata != null && "System".equals(appearance)) render(call(obj("op","sync")));
  }
  private void chooseAppearance(View anchor) {
    int theme = darkAppearance() ? android.R.style.Theme_Material : android.R.style.Theme_Material_Light;
    PopupMenu picker = new PopupMenu(new android.view.ContextThemeWrapper(this,theme),anchor);
    for (String choice : new String[]{"System","Chalk","Basalt"}) {
      picker.getMenu().add(1,picker.getMenu().size()+1,0,choice);
    }
    picker.getMenu().setGroupCheckable(1,true,true);
    for (int i=0;i<picker.getMenu().size();i++) {
      android.view.MenuItem item=picker.getMenu().getItem(i);
      if (item.getTitle().equals(appearance)) {
        item.setChecked(true);
        break;
      }
    }
    picker.setOnMenuItemClickListener(item -> {
      appearance = item.getTitle().toString();
      getSharedPreferences("strata",MODE_PRIVATE).edit().putString("appearance",appearance).apply();
      render(call(obj("op","sync")));
      return true;
    });
    picker.show();
  }
  private boolean started;
  private boolean clock;
  private SpeechInput speech;
  private long pendingSpeech = -1;
  private final java.util.WeakHashMap<View, Float> originalElevation = new java.util.WeakHashMap<>();
  private JSONObject pendingReminder;
  private DeviceFiles deviceFiles;
  private DeviceUtilities utilities;
  private DeviceSessions sessions;
  private final java.util.Set<String> enabled = new java.util.HashSet<>();
  private long reminderRoute;
  private long pendingRoute = -1;
  private android.app.Dialog modal;
  private android.graphics.drawable.GradientDrawable modalSurface;
  private final java.util.HashMap<String, NativeVideo> players = new java.util.HashMap<>();
  private final java.util.HashSet<String> visiblePlayers = new java.util.HashSet<>();
  private final java.util.WeakHashMap<View, String> feedbackIds = new java.util.WeakHashMap<>();
  private final java.util.WeakHashMap<View, String> exitEffects = new java.util.WeakHashMap<>();
  private final java.util.WeakHashMap<android.view.ViewGroup, java.util.Map<Object, View>> exiting = new java.util.WeakHashMap<>();
  private final java.util.WeakHashMap<View, String> motionTargets = new java.util.WeakHashMap<>();
  private long attachment;
  private final java.util.function.LongConsumer wake = id -> main.post(() -> drainMessages(id));

  private void drainMessages(long id) {
    if (attachment != id || isDestroyed()) return;
    for (int count = 0; count < 16; count++) {
      JSONObject reply = call(obj("op", "drain", "attachment", id, "base", revision));
      if (reply.optBoolean("idle")) return;
      render(reply);
      if (!reply.optBoolean("more_messages")) return;
      // render posts effects to main. Run them before another queued navigation.
      if (reply.has("effects")) break;
    }
    main.post(() -> drainMessages(id));
  }

  private long revision;
  private boolean rendering;
  private FrameLayout content;
  private int created;
  private OnBackInvokedCallback backCallback;
  private boolean handlesBack;
  private boolean pollScheduled;
  private final Runnable poll = () -> {
    pollScheduled = false;
    if (clock) send("tick", "", "millis", SystemClock.uptimeMillis());
    else send("poll", "", null, null);
  };

  @Override
  public void onCreate(Bundle state) {
    appearance = getSharedPreferences("strata",MODE_PRIVATE).getString("appearance","System");
    boolean night = darkAppearance();
    if (night) setTheme(android.R.style.Theme_Material);
    super.onCreate(state);
    utilities = new DeviceUtilities(this);
    sessions = new DeviceSessions(this);
    deviceFiles = DeviceFiles.attach(this);
    if (state != null) {
      int coveredBy = state.getInt("devicePicker", -1);
      if (coveredBy >= 0 && coveredBy != deviceFiles.pendingCode()) finishActivity(coveredBy);
    }
    try {
      Bundle metadata = getPackageManager().getApplicationInfo(getPackageName(),
          android.content.pm.PackageManager.GET_META_DATA).metaData;
      app = metadata == null ? null : metadata.getString("rust.app");
      if (app == null || app.trim().isEmpty()) throw new IllegalStateException("Missing rust.app manifest metadata");
      java.util.Collections.addAll(enabled,metadata.getString("rust.capabilities","").split(" "));
    } catch (android.content.pm.PackageManager.NameNotFoundException error) {
      throw new IllegalStateException(error);
    }
    host = new FrameLayout(this);
    setContentView(host);
    host.setOnApplyWindowInsetsListener((view, insets) -> {
      systemTopInset = insets.getSystemWindowInsetTop();
      view.setPadding(insets.getSystemWindowInsetLeft(), view.getPaddingTop(), insets.getSystemWindowInsetRight(),
          insets.getSystemWindowInsetBottom());
      return insets.consumeSystemWindowInsets();
    });
    host.getViewTreeObserver().addOnGlobalLayoutListener(this::updateTopInset);
    host.requestApplyInsets();
    JSONObject open = obj("op", "open", "incremental", true, "app", app, "directory", new File(getFilesDir(), app.equals("study") ? "tasks" : "data").toString());
    try {
      if (state != null && state.containsKey("snapshot"))
        open.put("snapshot", new org.json.JSONTokener(state.getString("snapshot")).nextValue());
    } catch (JSONException e) {
      throw new IllegalStateException(e);
    }
    render(call(open));
    ErosionBridge.wake = wake;
    plugins.attach();
    attachment = ErosionBridge.attach();
    if (state == null) openIntent(getIntent());
    host.addOnLayoutChangeListener((view, l, t, r, b, oldL, oldT, oldR, oldB) -> {
      if (r > l && r - l != oldR - oldL) {
        int width = (int) ((r - l) / getResources().getDisplayMetrics().density);
        host.post(() -> dispatch(route, obj("kind", "window_resized", "width", width)));
      }
    });
  }

  protected static JSONObject obj(Object... pairs) {
    JSONObject o = new JSONObject();
    try {
      for (int i = 0; i < pairs.length; i += 2) o.put((String) pairs[i], pairs[i + 1]);
    } catch (JSONException e) {
      throw new IllegalArgumentException(e);
    }
    return o;
  }

  private void openIntent(android.content.Intent intent) {
    if (android.content.Intent.ACTION_VIEW.equals(intent.getAction()) && intent.getData() != null)
      dispatch(route, obj("kind", "open_url", "url", intent.getDataString()));
  }

  @Override protected void onNewIntent(android.content.Intent intent) {
    super.onNewIntent(intent);
    openIntent(intent);
  }

  private JSONObject call(JSONObject request) {
    byte[] input = request.toString().getBytes(StandardCharsets.UTF_8);
    byte[] output = ErosionBridge.exchange(input);
    Log.d("ErosionBridge", "tx=" + input.length + " rx=" + output.length);
    try {
      JSONObject reply = new JSONObject(new String(output, StandardCharsets.UTF_8));
      if (reply.has("error"))
        throw new IllegalStateException(reply.optString("error"));
      return reply;
    } catch (JSONException e) {
      throw new IllegalStateException(e);
    }
  }

  private void send(String kind, String key, String property, Object value) {
    sendFrom(route, kind, key, property, value);
  }
  private void sendFrom(long source, String kind, String key, String property, Object value) {
    if (rendering || isDestroyed() || source != route)
      return;
    JSONObject event = obj("kind", kind, "key", key);
    try {
      if (property != null)
        event.put(property, value);
    } catch (JSONException e) {
      throw new IllegalStateException(e);
    }
    dispatch(source, event);
  }

  protected void dispatch(long source, JSONObject event) {
    if (rendering || isDestroyed()) return;
    if (source != route && !"capability_result".equals(event.optString("kind"))) return;
    render(call(obj("op", "dispatch", "base", revision, "route", source, "event", event)));
  }

  private void render(JSONObject screen) {
    JSONArray effects = screen.optJSONArray("effects");
    rendering = true;
    try {
      created=0;
      boolean patched=screen.has("changes") && screen.optLong("base")==revision
          && screen.optLong("route")==route && applyChanges(screen.getJSONArray("changes"));
      if(screen.has("changes") && !patched) screen=call(obj("op","sync"));
      if(!patched) mount(screen);
      revision=screen.getLong("revision");
      Log.d("ErosionBridge","route="+route+" created="+created);
      getWindow().getDecorView().setKeepScreenOn(started && screen.optBoolean("keep_screen_awake"));
      clock = screen.optBoolean("clock");
      if (screen.getBoolean("busy") && (!clock || started)) {
        // Continuous input must not postpone the game's next clock event.
        if (!pollScheduled) pollScheduled = main.postDelayed(poll,80);
      } else if (pollScheduled) {
        main.removeCallbacks(poll);
        pollScheduled = false;
      }
      if (effects != null) {
        long source = route;
        main.post(() -> { if (!isDestroyed()) runEffects(effects, source); });
      }
    }catch(JSONException e){throw new IllegalStateException(e);}
    finally{rendering=false;}
  }

  private boolean applyChanges(JSONArray changes) throws JSONException {
    for(int i=0;i<changes.length();i++){
      JSONObject change=changes.getJSONObject(i);
      View v=content.getChildAt(0);
      JSONArray path=change.getJSONArray("path");
      for(int j=0;j<path.length();j++){
        if(!(v instanceof LinearLayout) && !(v instanceof FrameLayout && String.valueOf(v.getTag()).startsWith("overlay/"))) return false;
        v=((android.view.ViewGroup)v).getChildAt(path.getInt(j));
      }
      if(v==null) return false;
      String key=change.getString("key");
      switch(change.getString("set")){
        case "map_overlays":
          if (!("map/" + key).equals(v.getTag())) return false;
          if (v instanceof NativeMap && !((NativeMap)v).patchOverlays(change.getJSONArray("value"))) return false;
          break;
        case "shapes":
          if (!("canvas/" + key).equals(v.getTag())) return false;
          ((InkView) v).replace(change.getJSONArray("value"));
          break;
        case "items":
          if (!("list/" + key).equals(v.getTag())) return false;
          replaceRows((ListView) v, change.getJSONArray("value"));
          break;
        case "label":
          if(!("text/"+key).equals(v.getTag()))return false;
          ((TextView)v).setText(change.getString("value"));break;
        case "field_value":
          if(!("field/"+key).equals(v.getTag()))return false;
          setFieldValue((EditText)v,change.getString("value"));break;
        case "error_style":
          if(!("text/"+key).equals(v.getTag()))return false;
          ((StyledLabel)v).applyError(change.getBoolean("value"));break;
        default:return false;
      }
    }
    return true;
  }

  private static void setFieldValue(EditText field,String value){
    if(!field.getText().toString().equals(value))field.setText(value);
  }

  private void mount(JSONObject screen) throws JSONException {
      long next = screen.getLong("route");
      JSONObject node = screen.getJSONObject("root");
      JSONObject style = node.optJSONObject("style");
      JSONObject theme = style == null ? null : style.optJSONObject("theme");
      boolean dark = darkAppearance();
      palette = theme == null ? null : theme.optJSONObject(dark ? "dark" : "light");
      strata = style == null ? null : style.optJSONObject("strata");
      if (strata != null) {
        onAccent = android.graphics.Color.parseColor(strata.getString(dark ? "dark_on_accent" : "light_on_accent"));
        positive = android.graphics.Color.parseColor(strata.getString(dark ? "dark_positive" : "light_positive"));
        updateStrataHeader(screen.optJSONArray("toolbar"), next);
      }
      JSONObject presentation = screen.optJSONObject("presentation");
      boolean showModal = presentation != null && presentation.optBoolean("modal");
      boolean nextHandlesBack = next != 0 || (presentation != null && presentation.optBoolean("handles_root_back"));
      boolean changedRoute = next != route;
      if (next != route) {
        clearExits();
        releasePlayers();
        if (modal != null) {
          modal.setOnDismissListener(null);
          modal.dismiss();
          modal = null;
          modalSurface = null;
        }
        if (route >= 0 && changedRoute) { closeRtc(); }
        route = next;
        FrameLayout container = host;
        if (showModal) {
          modal = new android.app.Dialog(this, darkAppearance()
              ? android.R.style.Theme_Material_Dialog : android.R.style.Theme_Material_Light_Dialog);
          modalSurface = new android.graphics.drawable.GradientDrawable();
          modalSurface.setColor(color("background", android.graphics.Color.WHITE));
          modalSurface.setCornerRadius(dp(20));
          android.view.Window window = modal.getWindow();
          window.setBackgroundDrawable(new android.graphics.drawable.InsetDrawable(modalSurface, dp(16)));
          window.getDecorView().setClipToOutline(true);
          FrameLayout modalHost = new FrameLayout(this);
          modal.setContentView(modalHost);
          modal.setOnDismissListener(dialog -> dispatch(next, obj("kind", "back")));
          modal.show();
          modal.getWindow().setLayout(-1, -2);
          container = modalHost;
        } else {
          host.removeAllViews();
        }
        content = container;
        if (route != 0 && !hasFlexibleChild(node) && !showModal) {
          content = new ScrollView(this);
          container.addView(content, new FrameLayout.LayoutParams(-1,-1));
        }
      }
      if (changedRoute || handlesBack != nextHandlesBack) {
        handlesBack = nextHandlesBack;
        configureBack();
      }
      if(modal!=null) modal.setTitle(screen.getString("title"));
      setTitle(screen.getString("title"));
      if (strata != null && getActionBar() != null) {
        android.text.SpannableStringBuilder title = new android.text.SpannableStringBuilder(getTitle());
        JSONObject badge = style.optJSONObject("title_badge");
        if (badge != null) {
          int res = getResources().getIdentifier(badge.getString("asset"), "drawable", getPackageName());
          if (res != 0) {
            android.graphics.drawable.Drawable icon = getDrawable(res);
            icon.setBounds(0, 0, dp(24), dp(24));
            String role = badge.getString("label");
            title.insert(0, role + " ");
            title.setSpan(new android.text.style.ImageSpan(icon), 0, role.length(), 0);
          }
        }
        title.setSpan(new android.text.style.ForegroundColorSpan(color("text",0)),0,title.length(),0);
        getActionBar().setTitle(title);
      }
      host.setBackgroundColor(color("background", android.graphics.Color.TRANSPARENT));
      if (modalSurface != null) modalSurface.setColor(color("background", android.graphics.Color.WHITE));
      created = 0;
      visibleControls.clear();
      visiblePlayers.clear();
      View root = update(content.getChildAt(0), node);
      retireControls();
      if (root.getParent() == null) {
        content.removeAllViews();
        content.addView(root, new FrameLayout.LayoutParams(-1, content instanceof ScrollView ? -2 : -1));
      }
      java.util.Iterator<java.util.Map.Entry<String, NativeVideo>> iterator = players.entrySet().iterator();
      while (iterator.hasNext()) {
        java.util.Map.Entry<String, NativeVideo> player = iterator.next();
        if (!visiblePlayers.contains(player.getKey())) { player.getValue().release(); iterator.remove(); }
      }
      if (changedRoute && route != 0 && !showModal && presentation != null && motionEnabled()) {
        String transition = presentation.optString("transition");
        if ("fade".equals(transition)) {
          root.setAlpha(0);
          root.animate().alpha(1).setDuration(230).start();
        } else if ("system".equals(transition)) {
          root.setTranslationX(dp(18));
          root.animate().translationX(0).setDuration(210).start();
        }
      }
  }

  private void updateTopInset() {
    int[] position = new int[2];
    host.getLocationInWindow(position);
    int hostTop = position[1];
    int contentTop = systemTopInset;
    if (headerButtons != null && headerButtons.isShown() && headerButtons.getHeight() > 0) {
      headerButtons.getLocationInWindow(position);
      // The custom toolbar actions are centered vertically in the native action bar.
      contentTop = Math.max(contentTop, position[1] + (headerButtons.getHeight() + getActionBar().getHeight()) / 2);
    }
    int padding = Math.max(0, contentTop - hostTop);
    if (host.getPaddingTop() != padding)
      host.setPadding(host.getPaddingLeft(), padding, host.getPaddingRight(), host.getPaddingBottom());
  }

  private void configureBack() {
    if (Build.VERSION.SDK_INT >= 33) {
      if (backCallback != null)
        getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(backCallback);
      backCallback = null;
      if (handlesBack) {
        long source = route;
        backCallback = () -> sendFrom(source, "back", "", null, null);
        getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
            OnBackInvokedDispatcher.PRIORITY_DEFAULT, backCallback);
      }
    }
  }

  @Override
  public void onBackPressed() {
    if (handlesBack)
      send("back", "", null, null);
    else
      super.onBackPressed();
  }
  @Override
  protected void onSaveInstanceState(Bundle state) {
    super.onSaveInstanceState(state);
    Object snapshot = call(obj("op", "snapshot_envelope")).opt("snapshot");
    if (snapshot != JSONObject.NULL) state.putString("snapshot", snapshot instanceof String
        ? JSONObject.quote((String)snapshot) : String.valueOf(snapshot));
    state.putInt("devicePicker",deviceFiles.pendingCode());
  }
  @Override
  protected void onDestroy() {
    visibleControls.clear(); retireControls();
    plugins.close();
    ErosionBridge.detach(attachment);
    attachment = 0;
    if (ErosionBridge.wake == wake) ErosionBridge.wake = null;
    clearExits();
    utilities.close();
    sessions.close();
    if (isFinishing()) deviceFiles.close();
    deviceFiles.detach(this);
    main.removeCallbacks(poll);
    if (Build.VERSION.SDK_INT >= 33 && backCallback != null)
      getOnBackInvokedDispatcher().unregisterOnBackInvokedCallback(backCallback);
    releasePlayers();
    if (speech != null) speech.cancel();
    if (modal != null) { modal.setOnDismissListener(null); modal.dismiss(); }
    super.onDestroy();
  }

  private static final int ACCESSIBILITY_TAG = 0x7f100001;
  private static final int FIRST_CUSTOM_ACTION = 0x7f100000;
  private void bindAccessibility(View view, JSONObject node, long source) {
    JSONArray actions = node.optJSONArray("accessibility_actions");
    String hint = node.optString("accessibility_hint", null);
    if (actions == null && hint == null) {
      if (view.getTag(ACCESSIBILITY_TAG) != null) {
        view.setAccessibilityDelegate(null);
        view.setTag(ACCESSIBILITY_TAG, null);
      }
      return;
    }
    view.setTag(ACCESSIBILITY_TAG, true);
    view.setAccessibilityDelegate(new View.AccessibilityDelegate() {
      @Override public void onInitializeAccessibilityNodeInfo(View host, android.view.accessibility.AccessibilityNodeInfo info) {
        super.onInitializeAccessibilityNodeInfo(host, info);
        if (hint != null) info.setHintText(hint);
        for (int i = 0; actions != null && i < actions.length(); i++) {
          info.addAction(new android.view.accessibility.AccessibilityNodeInfo.AccessibilityAction(
              FIRST_CUSTOM_ACTION + i, actions.optJSONArray(i).optString(1)));
        }
      }
      @Override public boolean performAccessibilityAction(View host, int action, Bundle args) {
        int index = action - FIRST_CUSTOM_ACTION;
        if (actions != null && index >= 0 && index < actions.length()) {
          sendFrom(source, "press", actions.optJSONArray(index).optString(0), null, null);
          return true;
        }
        return super.performAccessibilityAction(host, action, args);
      }
    });
  }

  private static String controlType(JSONObject n) throws JSONException {
    return n.getString("library")+"/"+n.getString("control")+"@"+n.getInt("version");
  }

  private final java.util.Map<View, ControlMount> controlMounts = new java.util.IdentityHashMap<>();
  private final java.util.Set<View> visibleControls = new java.util.HashSet<>();
  private final class ControlMount {
    boolean live = true;
    PluginControls.Mount mount;
    java.util.Map<String, View> slots = new java.util.LinkedHashMap<>();
    String lastProps;
    Boolean lastDark;
    View create(JSONObject n) throws JSONException {
      String type = controlType(n);
      PluginControls.Factory factory = plugins.controls.get(type);
      if (factory == null) {
        TextView message = new TextView(ErosionActivity.this);
        message.setText("Missing native control " + type);
        return message;
      }
      long visit = route;
      String key=n.getString("key"), library=n.getString("library"), control=n.getString("control");
      int version=n.getInt("version");
      mount = factory.create(ErosionActivity.this, (event,payload) -> host.post(() -> {
        if (live && visit == route && !isDestroyed())
          dispatch(visit,obj("kind","control_event","key",key,"library",library,"control",control,
            "version",version,"event",event,"payload",payload));
      }));
      View view = mount.view();
      controlMounts.put(view,this);
      return view;
    }
    void bind(JSONObject n) throws JSONException {
      boolean dark = darkAppearance();
      if (lastDark == null || lastDark != dark) {
        mount.appearanceChanged(dark);
        lastDark = dark;
      }
      java.util.Map<String, View> next = new java.util.LinkedHashMap<>();
      java.util.List<PluginControls.Slot> ordered = new java.util.ArrayList<>();
      JSONArray children = n.getJSONArray("children");
      for (int i=0;i<children.length();i++) {
        JSONObject child = children.getJSONObject(i);
        String key=child.getString("key");
        LinearLayout view = (LinearLayout) slots.get(key);
        if (view == null) {
          view = new LinearLayout(ErosionActivity.this);
          view.setOrientation(LinearLayout.VERTICAL);
        }
        reconcile(view, obj("children", new JSONArray().put(child)), "column");
        if(next.put(key,view)!=null) throw new IllegalArgumentException("Duplicate plugin child "+key);
        ordered.add(new PluginControls.Slot(key,view));
      }
      String props=n.getJSONObject("props").toString();
      if (!props.equals(lastProps) || !new java.util.ArrayList<>(slots.values()).equals(new java.util.ArrayList<>(next.values()))) {
        try {
          mount.update(n.get("props"),ordered);
        } catch (JSONException invalid) {
          throw new IllegalArgumentException("Invalid properties for " + controlType(n), invalid);
        }
        lastProps=props;
      }
      slots=next;
    }
  }
  private void retireControls() {
    controlMounts.entrySet().removeIf(entry -> {
      if(visibleControls.contains(entry.getKey())) return false;
      ControlMount old=entry.getValue(); old.live=false; old.mount.dispose(); return true;
    });
  }
  private static String identity(JSONObject node) throws JSONException {
    String kind = node.getString("kind");
    String type = kind.equals("plugin_control") ? kind + "/" + controlType(node) : kind.equals("native_surface") ? kind + "/" + node.getString("renderer") : kind;
    return type + "/" + node.getString("key");
  }

  private View update(View old, JSONObject n) throws JSONException {
    String key = n.getString("key"), kind = n.getString("kind"), label = n.optString("label");
    final long source = route;
    String identity = identity(n);
    boolean fresh = old == null || !identity.equals(old.getTag());
    View v = old;
    if (fresh) {
      created++;
      switch (kind) {
        case "plugin_control": v = new ControlMount().create(n); break;
        case "native_surface": v = createSurface(n.getString("renderer")); break;
        case "rtc_video": v = inlineRtcView(n.optBoolean("local")); break;
        case "map":
          try {
            v=(View)Class.forName("dev.erosion.host.NativeMapSurface").getConstructor(Activity.class,String.class,NativeEvent.class)
                .newInstance(this,key,(NativeEvent) event -> dispatch(source,event));
          } catch(ReflectiveOperationException e) {
            TextView missing=new TextView(this);missing.setText("Maps unavailable");v=missing;
          }
          break;
        case "flow":
          v = new FlowLayout(this);
          break;
        case "row":
        case "column":
          LinearLayout layout = new LinearLayout(this);
          layout.setOrientation(
              kind.equals("row") ? LinearLayout.HORIZONTAL : LinearLayout.VERTICAL);
          v = layout;
          break;
        case "overlay":
          v = new FrameLayout(this);
          break;
        case "scroll":
          ScrollView scroll = new ScrollView(this);
          scroll.setFillViewport(true);
          LinearLayout body = new LinearLayout(this);
          body.setOrientation(LinearLayout.VERTICAL);
          scroll.addView(body, new ScrollView.LayoutParams(-1, -2));
          v = scroll;
          break;
        case "slider":
          SeekBar slider = new SeekBar(this);
          slider.setOnSeekBarChangeListener(new SeekBar.OnSeekBarChangeListener() {
            public void onStartTrackingTouch(SeekBar bar) {}
            public void onStopTrackingTouch(SeekBar bar) {}
            public void onProgressChanged(SeekBar bar, int progress, boolean fromUser) {
              if (fromUser) sendFrom(source, "slide", key, "value", progress);
            }
          });
          v = slider;
          break;
        case "progress":
          v = new ProgressBar(this, null, android.R.attr.progressBarStyleHorizontal);
          break;
        case "image":
          ImageView image = new ImageView(this);
          image.setScaleType(ImageView.ScaleType.CENTER_CROP);
          v = image;
          break;
        case "canvas":
          v = new InkView(this, key, event -> dispatch(source, event));
          break;
        case "video":
          try {
            v = (View) Class.forName("dev.erosion.host.Media3Surface").getConstructor(
                Activity.class, String.class, NativeEvent.class).newInstance(this, key,
                (NativeEvent) event -> dispatch(source, event));
          } catch (ReflectiveOperationException error) {
            throw new IllegalStateException("Build the player with the Android sample build", error);
          }
          break;
        case "action_card": {
          LinearLayout card = new LinearLayout(this) {
            @Override public CharSequence getAccessibilityClassName(){return Button.class.getName();}
          };
          card.setGravity(android.view.Gravity.CENTER_VERTICAL);
          TextView symbol = new TextView(this), arrow = new TextView(this);
          symbol.setTextSize(24); arrow.setTextSize(24); arrow.setText("›");
          LinearLayout labels = new LinearLayout(this);labels.setOrientation(LinearLayout.VERTICAL);
          labels.setPadding(dp(12), 0, dp(8), 0);
          TextView heading = new TextView(this), detail = new TextView(this);
          heading.setTextSize(18);heading.setTypeface(null,android.graphics.Typeface.BOLD);detail.setTextSize(15);
          labels.addView(heading);labels.addView(detail);
          card.addView(symbol);card.addView(labels,new LinearLayout.LayoutParams(0,-2,1));card.addView(arrow);
          for (int j=0;j<card.getChildCount();j++) card.getChildAt(j).setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS);
          card.setFocusable(true);card.setOnClickListener(view->sendFrom(source,"press",key,null,null));
          v=card;break;
        }
        case "submit_field":
        case "field":
          EditText edit = new EditText(this);
          edit.setSingleLine(true);
          if(kind.equals("submit_field")){
            edit.setImeOptions(android.view.inputmethod.EditorInfo.IME_ACTION_GO);
            edit.setOnEditorActionListener((view,id,event)->{
              if(id!=android.view.inputmethod.EditorInfo.IME_ACTION_GO && (event==null || event.getKeyCode()!=android.view.KeyEvent.KEYCODE_ENTER || event.getAction()!=android.view.KeyEvent.ACTION_DOWN)) return false;
              sendFrom(source,"press",key,null,null);return true;
            });
            if(modal!=null){
              // The modal title comes from the screen declaration.
              modal.getWindow().setGravity(android.view.Gravity.BOTTOM);
              modal.getWindow().setSoftInputMode(android.view.WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE);
            }
            edit.post(()->{if(edit.isAttachedToWindow()&&edit.requestFocus()) ((android.view.inputmethod.InputMethodManager)getSystemService(INPUT_METHOD_SERVICE)).showSoftInput(edit,android.view.inputmethod.InputMethodManager.SHOW_IMPLICIT);});
          }
          edit.addTextChangedListener(new TextWatcher() {
            public void beforeTextChanged(CharSequence s, int a, int c, int after) {}
            public void afterTextChanged(Editable e) {}
            public void onTextChanged(CharSequence s, int a, int before, int count) {
              sendFrom(source, "input", key, "value", s.toString());
            }
          });
          v = edit;
          break;
        case "copy_field": {
          LinearLayout box = new LinearLayout(this);
          box.setGravity(android.view.Gravity.CENTER_VERTICAL);
          box.setPadding(dp(10), 0, dp(10), 0);
          TextView value = new TextView(this);
          value.setSingleLine(true);
          value.setHorizontallyScrolling(false); // Measure against the space left by Copy and Leave.
          value.setAutoSizeTextTypeUniformWithConfiguration(12,18,1,android.util.TypedValue.COMPLEX_UNIT_SP);
          value.setEllipsize(android.text.TextUtils.TruncateAt.END);
          value.setTypeface(android.graphics.Typeface.create("sans-serif-medium", 0));
          box.addView(value,new LinearLayout.LayoutParams(0,-2,1));
          TextView icon = new TextView(this);
          icon.setTextSize(19);
          icon.setPadding(dp(5),0,0,0);
          box.addView(icon);
          for (int i=0;i<2;i++) box.getChildAt(i).setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
          box.setFocusable(true);
          box.setOnClickListener(view -> sendFrom(source, "press", key, null, null));
          v=box;
          break;
        }
        case "icon_button":
          android.widget.ImageButton iconButton = new android.widget.ImageButton(this);
          iconButton.setScaleType(android.widget.ImageView.ScaleType.CENTER);
          iconButton.setOnClickListener(view -> sendFrom(source, "press", key, null, null));
          v = iconButton;
          break;
        case "button":
          v = new Button(this);
          v.setOnClickListener(view -> sendFrom(source, "press", key, null, null));
          break;
        case "switch":
          Switch toggle = new Switch(this);
          toggle.setOnCheckedChangeListener(
              (button, checked) -> sendFrom(source, "toggle", key, "checked", checked));
          v = toggle;
          break;
        case "dropdown":
        case "date":
          v = new Button(this);
          break;
        case "text":
          v = new StyledLabel(this);
          break;
        case "list":
          ListView list = new ListView(this);
          list.setAdapter(new Items(this));
          list.setOnItemClickListener(
              (parent, view, position, id) -> sendFrom(source, "pick", key, "id", id));
          v = list;
          break;
        default:
          throw new IllegalArgumentException(kind);
      }
      v.setTag(identity);
    }
    bindAccessibility(v,n,source);
    switch (kind) {
      case "flow":
        FlowLayout flow = (FlowLayout) v;
        flow.gap = dp(n.getInt("gap"));
        JSONObject flowStyle = n.optJSONObject("style");
        flow.itemWidth = flowStyle == null ? 0 : dp(flowStyle.optInt("flow_item_width"));
        reconcile(flow, n, kind);
        flow.requestLayout();
        break;
      case "column":
      case "row":
      case "scroll":
      case "overlay":
        reconcile(kind.equals("scroll") ? (android.view.ViewGroup) ((ScrollView) v).getChildAt(0)
            : (android.view.ViewGroup) v, n, kind);
        break;
      case "slider":
        ((SeekBar) v).setProgress(n.optInt("value"));
        v.setContentDescription(label);
        break;
      case "progress":
        ((ProgressBar) v).setProgress(n.optInt("value"));
        v.setContentDescription(label);
        break;
      case "image":
        String asset = n.optString("asset");
        ImageView image = (ImageView)v;
        if (!asset.equals(DeviceFiles.thumbnails.put(image,asset))) {
          if (asset.startsWith("private:")) DeviceFiles.thumbnail(this,image,asset.substring(8));
          else image.setImageResource(getResources().getIdentifier(asset,"drawable",getPackageName()));
        }
        v.setContentDescription(label);
        break;
      case "plugin_control":
        visibleControls.add(v);
        if(controlMounts.containsKey(v)) controlMounts.get(v).bind(n);
        break;
      case "native_surface": bindSurface(v, n.get("properties")); break;
      case "map": if(v instanceof NativeMap)((NativeMap)v).bind(n, darkAppearance()); break;
      case "canvas":
        ((InkView) v).bind(n);
        break;
      case "video":
        NativeVideo player = (NativeVideo) v;
        visiblePlayers.add(key);
        players.put(key, player);
        player.bind(n.getString("source"), n.getLong("generation"));
        break;
      case "action_card": {
        LinearLayout card=(LinearLayout)v, labels=(LinearLayout)card.getChildAt(1);
        TextView heading=(TextView)labels.getChildAt(0), detail=(TextView)labels.getChildAt(1);
        TextView symbol=(TextView)card.getChildAt(0), arrow=(TextView)card.getChildAt(2);
        heading.setText(label);detail.setText(n.optString("subtitle"));
        String icon = n.optString("icon");
        if (!icon.equals(symbol.getTag())) {
          int drawable = "↪".equals(icon) ? getResources().getIdentifier("card_chain_link", "drawable", getPackageName()) : 0;
          symbol.setText(drawable == 0 ? icon : "");
          symbol.setCompoundDrawablesRelativeWithIntrinsicBounds(drawable, 0, 0, 0);
          symbol.setTag(icon);
        }
        symbol.setCompoundDrawableTintList(android.content.res.ColorStateList.valueOf(color("accent",symbol.getCurrentTextColor())));
        heading.setTextColor(color("text",heading.getCurrentTextColor()));
        detail.setTextColor(color("secondary",detail.getCurrentTextColor()));
        symbol.setTextColor(color("accent",symbol.getCurrentTextColor()));arrow.setTextColor(symbol.getCurrentTextColor());
        card.setContentDescription(label+". "+detail.getText());break;
      }
      case "submit_field":
      case "field":
        EditText field = (EditText) v;
        field.setHint(label);
        setFieldValue(field,n.getString("value"));
        break;
      case "copy_field": {
        LinearLayout box=(LinearLayout)v;
        TextView value=(TextView)box.getChildAt(0), mark=(TextView)box.getChildAt(1);
        String prefix = label + ": ";
        android.text.SpannableString display = new android.text.SpannableString(prefix + n.getString("value"));
        int flags = android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE;
        display.setSpan(new android.text.style.TypefaceSpan("sans-serif"), 0, prefix.length(), flags);
        display.setSpan(new android.text.style.ForegroundColorSpan(color("accent",value.getCurrentTextColor())), 0, prefix.length(), flags);
        value.setText(display);
        value.setTextColor(color("text",value.getCurrentTextColor()));
        mark.setText(n.optBoolean("copied") ? "✓" : "⧉");
        mark.setTextColor(color("accent",mark.getCurrentTextColor()));
        box.setContentDescription(value.getText());
        break;
      }
      case "icon_button": {
        android.widget.ImageButton button = (android.widget.ImageButton)v;
        boolean selected = n.optBoolean("selected");
        boolean filled = selected || n.optBoolean("filled");
        int accent = color("accent", android.graphics.Color.BLUE);
        int symbol = getResources().getIdentifier("action_"+n.getString("icon"), "drawable", getPackageName());
        button.setImageResource(symbol);
        button.setColorFilter(filled ? onAccent : accent);
        android.graphics.drawable.GradientDrawable face = new android.graphics.drawable.GradientDrawable();
        face.setShape(android.graphics.drawable.GradientDrawable.OVAL);
        face.setColor(filled ? accent : color("surface", android.graphics.Color.WHITE));
        face.setStroke(dp(2), accent);
        button.setBackground(new android.graphics.drawable.RippleDrawable(
            android.content.res.ColorStateList.valueOf(0x33888888), face, null));
        button.setPadding(0,0,0,0);
        button.setSelected(selected);
        button.setContentDescription(label);
        break;
      }
      case "button":
        String icon = n.optString("button_icon");
        ((Button) v).setText(icon.isEmpty() ? label : icon + "  " + label);
        v.setContentDescription(icon.isEmpty() ? null : label);
        v.setEnabled(n.getBoolean("enabled"));
        break;
      case "text":
        ((StyledLabel) v).setText(label);
        ((StyledLabel) v).applyError(n.optBoolean("error_style"));
        break;
      case "switch":
        Switch toggle = (Switch) v;
        toggle.setText(label);
        toggle.setChecked(n.getBoolean("checked"));
        break;
      case "dropdown": {
        Button button = (Button)v;
        PopupMenu menu = new PopupMenu(this, button);
        JSONArray items = n.getJSONArray("items");
        int selected = n.getInt("selected");
        String selectedLabel = "";
        for (int i = 0; i < items.length(); i++) {
          JSONObject option = items.getJSONObject(i);
          int id = option.getInt("id");
          String title = option.getString("label");
          menu.getMenu().add(1, id, i, title);
          if (id == selected) selectedLabel = title;
        }
        menu.getMenu().setGroupCheckable(1, true, true);
        android.view.MenuItem current = menu.getMenu().findItem(selected);
        if (current != null) current.setChecked(true);
        menu.setOnMenuItemClickListener(item -> {
          sendFrom(source, "pick", key, "id", item.getItemId());
          return true;
        });
        button.setText(label + "  " + selectedLabel + "  \u25be");
        button.setContentDescription(label + ", " + selectedLabel);
        button.setOnClickListener(view -> menu.show());
        break;
      }
      case "date":
        Button picker = (Button) v;
        String value = n.getString("value");
        picker.setText(label + "   " + value);
        picker.setOnClickListener(view -> {
          String[] date = value.split("-");
          new android.app
              .DatePickerDialog(this,
                  (p, year, month, day)
                      -> sendFrom(source, "input", key, "value",
                          String.format(
                              java.util.Locale.ROOT, "%04d-%02d-%02d", year, month + 1, day)),
                  Integer.parseInt(date[0]), Integer.parseInt(date[1]) - 1,
                  Integer.parseInt(date[2]))
              .show();
        });
        break;
      case "list":
        if (strata != null) ((Items)((ListView)v).getAdapter()).setInk(color("text",0));
        replaceRows((ListView) v, n.getJSONArray("items"));
        break;
    }
    JSONObject nodeStyle = n.optJSONObject("style");
    if (nodeStyle != null && nodeStyle.has("padding_edges") && !priorPadding.containsKey(v)) {
      priorPadding.put(v, new int[]{v.getPaddingStart(), v.getPaddingTop(), v.getPaddingEnd(), v.getPaddingBottom()});
    } else if (nodeStyle == null || !nodeStyle.has("padding_edges")) {
      int[] previous = priorPadding.remove(v);
      if (previous != null) v.setPaddingRelative(previous[0], previous[1], previous[2], previous[3]);
    }
    applyStyle(v, nodeStyle, fresh);
    applyBox(v, nodeStyle);
    if(kind.equals("action_card") && v.getBackground() instanceof android.graphics.drawable.GradientDrawable){
      ((android.graphics.drawable.GradientDrawable)v.getBackground()).setStroke(dp(1),color("accent",0));
    }
    return v;
  }

  private void reconcile(android.view.ViewGroup group, JSONObject node, String kind) throws JSONException {
    JSONArray children = node.getJSONArray("children");
    boolean mounted = group.isLaidOut() && group.isAttachedToWindow() && motionEnabled();
    JSONObject groupStyle = node.optJSONObject("style");
    JSONObject layout = groupStyle == null ? null : groupStyle.optJSONObject("layout_motion");
    if (mounted && layout != null && group.getChildCount() > 0) {
      android.transition.ChangeBounds bounds = new android.transition.ChangeBounds();
      bounds.setDuration(layout.optInt("duration_ms", 180));
      bounds.setInterpolator(motionCurve(layout));
      for (int i = 0; i < group.getChildCount(); i++) bounds.addTarget(group.getChildAt(i));
      android.transition.TransitionManager.beginDelayedTransition(group, bounds);
    }
    boolean structureChanged = group.getChildCount() != children.length();
    java.util.Set<String> desired = new java.util.HashSet<>();
    for (int i = 0; i < children.length(); i++) {
      JSONObject child = children.getJSONObject(i);
      String identity = identity(child);
      desired.add(identity);
      if (!structureChanged && !identity.equals(group.getChildAt(i).getTag())) structureChanged = true;
    }
    java.util.Map<Object, View> existing = new java.util.HashMap<>();
    for (int i = group.getChildCount() - 1; i >= 0; i--) {
      View child = group.getChildAt(i);
      if (!desired.contains(child.getTag())) {
        String effect = exitEffects.remove(child);
        if (mounted && effect != null && snapshotAllowed(child)) animateExit(group, child, effect);
        group.removeViewAt(i);
      } else existing.put(child.getTag(), child);
    }
    boolean sizedRow = kind.equals("row") && hasFlexibleChild(node);
    java.util.ArrayList<View> ordered = new java.util.ArrayList<>(children.length());
    java.util.HashSet<String> keys = new java.util.HashSet<>();
    for (int i = 0; i < children.length(); i++) {
      JSONObject description = children.getJSONObject(i);
      String key = description.getString("key");
      if (!keys.add(key)) throw new IllegalArgumentException("Duplicate sibling key " + key);
      String identity = identity(description);
      View match = existing.get(identity);
      java.util.Map<Object, View> ghosts = exiting.get(group);
      if (ghosts != null && ghosts.containsKey(identity)) {
        View ghost = ghosts.remove(identity);
        ghost.animate().cancel();
        group.getOverlay().remove(ghost);
      }
      View child = update(match, description);
      JSONObject style = description.optJSONObject("style");
      boolean flex = style != null && style.optBoolean("flex");
      int height = style != null && style.has("height") ? dp(style.optInt("height")) : -2;
      int defaultGap = strata != null && !kind.equals("flow") ? 8 : 0;
      int gap = dp(node.optJSONObject("style") == null ? defaultGap : node.optJSONObject("style").optInt("spacing",defaultGap));
      android.view.ViewGroup.LayoutParams params;
      if (kind.equals("flow")) {
        params = new android.view.ViewGroup.MarginLayoutParams(-2, height);
      } else if (kind.equals("overlay")) {
        JSONObject placement = style == null ? null : style.optJSONObject("placement");
        FrameLayout.LayoutParams frame = new FrameLayout.LayoutParams(-1, height == -2 ? -1 : height);
        if (placement != null) {
          String corner = placement.getString("corner");
          frame.width = dp(placement.getInt("width"));
          frame.height = dp(placement.getInt("height"));
          frame.gravity = "center".equals(corner) ? android.view.Gravity.CENTER : (corner.startsWith("top") ? android.view.Gravity.TOP : android.view.Gravity.BOTTOM)
              | (corner.endsWith("center") ? android.view.Gravity.CENTER_HORIZONTAL : corner.endsWith("left") ? android.view.Gravity.LEFT : android.view.Gravity.RIGHT);
          int vertical = placement.getInt("inset");
          int horizontal = dp(placement.optInt("horizontal_inset", vertical));
          frame.setMargins(horizontal, dp(vertical), horizontal, dp(vertical));
        }
        params = frame;
      } else {
        boolean horizontal = kind.equals("row");
        LinearLayout.LayoutParams linear = new LinearLayout.LayoutParams(horizontal ? (sizedRow && !flex ? -2 : 0) : -1,
            !horizontal && flex ? 0 : height, flex || (horizontal && !sizedRow) ? 1f : 0f);
        if (description.optString("kind").equals("icon_button")) {
          linear.width = linear.height = dp(56);
          linear.weight = 0;
          linear.gravity = android.view.Gravity.CENTER_VERTICAL;
        }
        if (!horizontal && i > 0) linear.topMargin = gap;
        if (horizontal && i > 0) linear.setMarginStart(gap);
        params = linear;
      }
      JSONObject margin = style == null ? null : style.optJSONObject("margin");
      if (margin != null) {
        android.view.ViewGroup.MarginLayoutParams box = (android.view.ViewGroup.MarginLayoutParams) params;
        box.setMarginStart(box.getMarginStart() + dp(margin.optInt("start")));
        box.setMarginEnd(box.getMarginEnd() + dp(margin.optInt("end")));
        box.topMargin += dp(margin.optInt("top"));
        box.bottomMargin += dp(margin.optInt("bottom"));
      }
      ordered.add(child);
      if (child.getParent() == null) group.addView(child, Math.min(i, group.getChildCount()), params);
      else child.setLayoutParams(params);
      JSONObject presence = style == null ? null : style.optJSONObject("presence");
      if (mounted && match == null && presence != null && !presence.isNull("enter")) {
        android.view.animation.AnimationSet entry = new android.view.animation.AnimationSet(true);
        entry.addAnimation(new android.view.animation.AlphaAnimation(0f, 1f));
        if ("fade_slide".equals(presence.optString("enter")))
          entry.addAnimation(new android.view.animation.TranslateAnimation(0, 0, dp(12), 0));
        entry.setInterpolator(new android.view.animation.DecelerateInterpolator());
        entry.setDuration("slow_fade".equals(presence.optString("enter")) ? 650 : 180);
        child.startAnimation(entry);
      }
    }
    for (int i = 0; i < ordered.size(); i++) {
      if (ordered.get(i) != group.getChildAt(i)) {
        // Moving attached children in place preserves IME focus and camera ownership.
        for (View child : ordered) group.bringChildToFront(child);
        break;
      }
    }
  }

  private void clearExits() {
    for (java.util.Map.Entry<android.view.ViewGroup, java.util.Map<Object,View>> entry : exiting.entrySet()) {
      for (View ghost : new java.util.ArrayList<>(entry.getValue().values())) {
        ghost.animate().cancel();
        entry.getKey().getOverlay().remove(ghost);
      }
    }
    exiting.clear();
  }

  private boolean snapshotAllowed(View view) {
    String kind = String.valueOf(view.getTag()).split("/", 2)[0];
    if (kind.equals("map") || kind.equals("video") || kind.equals("rtc_video") || kind.equals("native_surface")
        || view instanceof android.view.SurfaceView || view instanceof android.view.TextureView) return false;
    if (view instanceof android.view.ViewGroup) {
      android.view.ViewGroup container = (android.view.ViewGroup)view;
      for (int i = 0; i < container.getChildCount(); i++)
        if (!snapshotAllowed(container.getChildAt(i))) return false;
    }
    return true;
  }

  private void animateExit(android.view.ViewGroup group, View child, String effect) {
    if (child.getWidth() < 1 || child.getHeight() < 1) return;
    // Record a drawable snapshot. The live control and its listeners leave immediately.
    android.graphics.Picture picture = new android.graphics.Picture();
    child.draw(picture.beginRecording(child.getWidth(), child.getHeight()));
    picture.endRecording();
    android.widget.ImageView ghost = new android.widget.ImageView(this);
    ghost.setLayerType(View.LAYER_TYPE_SOFTWARE, null);
    ghost.setImportantForAccessibility(View.IMPORTANT_FOR_ACCESSIBILITY_NO);
    ghost.setImageDrawable(new android.graphics.drawable.PictureDrawable(picture));
    ghost.layout(child.getLeft(), child.getTop(), child.getRight(), child.getBottom());
    ghost.setTranslationX(child.getTranslationX());
    ghost.setTranslationY(child.getTranslationY());
    ghost.setRotation(child.getRotation());
    ghost.setScaleX(child.getScaleX());
    ghost.setScaleY(child.getScaleY());
    ghost.setAlpha(child.getAlpha());
    group.getOverlay().add(ghost);
    Object key = child.getTag();
    java.util.Map<Object,View> ghosts = exiting.computeIfAbsent(group, unused -> new java.util.HashMap<>());
    ghosts.put(key, ghost);
    ghost.animate().alpha(0).translationYBy(effect.equals("fade_slide") ? dp(12) : 0)
        .setDuration("slow_fade".equals(effect) ? 650 : 180).setInterpolator(new android.view.animation.DecelerateInterpolator())
        .withEndAction(() -> { ghosts.remove(key, ghost); group.getOverlay().remove(ghost); }).start();
  }

  private android.animation.TimeInterpolator motionCurve(JSONObject motion) {
    switch (motion.optString("easing")) {
      case "linear": return new android.view.animation.LinearInterpolator();
      case "ease_out": return new android.view.animation.DecelerateInterpolator();
      default: return new android.view.animation.AccelerateDecelerateInterpolator();
    }
  }

  private void feedback(View view, JSONObject style, boolean fresh) {
    JSONObject spec = style == null ? null : style.optJSONObject("feedback");
    String id = spec == null ? null : spec.optString("event_id");
    String previous = id == null ? feedbackIds.remove(view) : feedbackIds.put(view, id);
    if (fresh || previous == null || id == null || id.equals(previous) || !motionEnabled()) return;
    boolean pulse = "pulse".equals(spec.optString("effect"));
    android.view.animation.Animation animation = new android.view.animation.Animation() {
      @Override protected void applyTransformation(float t, android.view.animation.Transformation transform) {
        if (pulse) {
          float scale = 1 + 0.12f * (float)Math.sin(Math.PI * t);
          transform.getMatrix().setScale(scale, scale, view.getWidth()/2f, view.getHeight()/2f);
        } else {
          transform.getMatrix().setTranslate(dp(7) * (1-t) * (float)Math.sin(t*4*Math.PI), 0);
        }
      }
    };
    animation.setDuration(240);
    view.startAnimation(animation);
  }

  private boolean hasFlexibleChild(JSONObject node) {
    JSONArray children = node.optJSONArray("children");
    for (int i = 0; children != null && i < children.length(); i++) {
      JSONObject style = children.optJSONObject(i).optJSONObject("style");
      if (style != null && style.optBoolean("flex")) return true;
    }
    return false;
  }

  private int dp(int value) { return Math.round(value * getResources().getDisplayMetrics().density); }
  private int color(String role, int fallback) {
    return palette == null || !palette.has(role) ? fallback
        : android.graphics.Color.parseColor(palette.optString(role));
  }
  private void updateStrataHeader(JSONArray actions, long source) {
    android.app.ActionBar bar = getActionBar();
    if (bar == null) return;
    int fill = color("background", 0);
    if (strataMark == null) {
      strataMark = new ImageButton(this) {
        final android.graphics.Paint paint = new android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG);
        @Override protected void onDraw(android.graphics.Canvas canvas) {
          super.onDraw(canvas);
          float cx=getWidth()/2f, cy=getHeight()/2f, r=dp(10);
          paint.setColor(color("accent",0));
          paint.setStyle(android.graphics.Paint.Style.STROKE);
          paint.setStrokeWidth(dp(2));
          canvas.drawCircle(cx,cy,r,paint);
          paint.setStyle(android.graphics.Paint.Style.FILL);
          canvas.drawArc(cx-r,cy-r,cx+r,cy+r,90,180,true,paint);
        }
      };
      android.util.TypedValue ripple = new android.util.TypedValue();
      if (getTheme().resolveAttribute(android.R.attr.selectableItemBackgroundBorderless,ripple,true))
        strataMark.setBackgroundResource(ripple.resourceId);
      strataMark.setTooltipText("Theme");
      strataMark.setOnClickListener(this::chooseAppearance);
      android.app.ActionBar.LayoutParams params = new android.app.ActionBar.LayoutParams(-2,dp(48),android.view.Gravity.END | android.view.Gravity.CENTER_VERTICAL);
      params.setMarginEnd(dp(16));
      headerButtons = new LinearLayout(this);
      headerButtons.addView(strataMark, dp(48), dp(48));
      bar.setCustomView(headerButtons,params);
      bar.setDisplayShowCustomEnabled(true);
    }
    getWindow().setStatusBarColor(fill);
    getWindow().setNavigationBarColor(fill);
    View decor = getWindow().getDecorView();
    int lightBars = View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR;
    int flags = decor.getSystemUiVisibility();
    decor.setSystemUiVisibility(darkAppearance() ? flags & ~lightBars : flags | lightBars);
    int count = actions == null ? 0 : actions.length();
    while (headerButtons.getChildCount() > count + 1) headerButtons.removeViewAt(0);
    for (int index = 0; index < count; index++) {
      JSONObject action = actions.optJSONObject(index);
      View existing = headerButtons.getChildAt(index);
      ToolbarHintButton button;
      if (existing == strataMark) {
        button = new ToolbarHintButton(this);
        android.util.TypedValue ripple = new android.util.TypedValue();
        if (getTheme().resolveAttribute(android.R.attr.selectableItemBackgroundBorderless,ripple,true))
          button.setBackgroundResource(ripple.resourceId);
        headerButtons.addView(button,index,new LinearLayout.LayoutParams(dp(48),dp(48)));
      } else { button = (ToolbarHintButton)existing; }
      String icon = action.optString("icon");
      int resource = getResources().getIdentifier("toolbar_"+icon,"drawable",getPackageName());
      if (resource != 0) button.setImageResource(resource);
      String key = action.optString("key");
      button.setTag(key);
      button.setOnClickListener(v -> sendFrom(source,"press",key,null,null));
      button.setHintBubble(action.optJSONObject("hint"), action.optString("label"));
      button.setTooltipText(action.optString("label"));
      button.setEnabled(action.optBoolean("enabled"));
      button.setAlpha(button.isEnabled() ? 1f : .45f);
      button.setColorFilter(color("accent",0));
    }
    strataMark.setContentDescription("Theme, " + appearance);
    strataMark.invalidate();
    bar.setBackgroundDrawable(new android.graphics.drawable.ColorDrawable(fill));
    bar.setElevation(0);
  }

  private void styleStrataButton(Button button, JSONObject style) {
    int radius = style != null && style.optInt("radius") > 0 ? style.optInt("radius") : strata.optInt("button_radius");
    android.graphics.drawable.GradientDrawable fill = new android.graphics.drawable.GradientDrawable();
    fill.setCornerRadius(dp(radius));
    JSONObject custom = style == null ? null : style.optJSONObject("surface_color");
    fill.setColor(custom != null && button.isEnabled() ? appearanceColor(custom)
        : button.isEnabled() ? color("accent",0) : color("surface",0));
    button.setBackgroundTintList(null);
    button.setBackground(new android.graphics.drawable.RippleDrawable(
        android.content.res.ColorStateList.valueOf((onAccent & 0x00ffffff) | 0x33000000), fill, null));
    button.setTextColor(button.isEnabled() ? onAccent : color("secondary",onAccent));
    boolean title=style!=null && "title".equals(style.optString("role"));
    button.setTextSize(title?18:16);
    if(title)button.setTypeface(android.graphics.Typeface.create("sans-serif-medium",0));
    button.setGravity(android.view.Gravity.CENTER);
    button.setMinHeight(dp(strata.optInt("button_height")));
    button.setMinimumHeight(dp(strata.optInt("button_height")));
    int padding = style == null ? 0 : style.optInt("padding");
    int horizontal = dp(padding > 0 ? padding : strata.optInt("button_padding_horizontal", 8));
    int vertical = dp(padding > 0 ? padding : strata.optInt("button_padding_vertical", 4));
    button.setPadding(horizontal, vertical, horizontal, vertical);
    button.setOutlineProvider(android.view.ViewOutlineProvider.BACKGROUND);
  }
  private boolean motionEnabled() {
    return android.animation.ValueAnimator.areAnimatorsEnabled();
  }
  private final android.view.ViewOutlineProvider roundedButton = new android.view.ViewOutlineProvider() {
    @Override public void getOutline(View button, android.graphics.Outline outline) {
      android.graphics.Rect bounds = new android.graphics.Rect();
      android.view.ViewOutlineProvider.BACKGROUND.getOutline(button, outline);
      if (!outline.getRect(bounds) || bounds.isEmpty())
        bounds.set(0, 0, button.getWidth(), button.getHeight());
      outline.setRoundRect(bounds, dp(20));
    }
  };

  private int appearanceColor(JSONObject colors) {
    return android.graphics.Color.parseColor(colors.optString(darkAppearance() ? "dark" : "light"));
  }

  private final java.util.WeakHashMap<View, int[]> priorPadding = new java.util.WeakHashMap<>();
  private final java.util.WeakHashMap<View, android.graphics.drawable.Drawable> originalForeground =
      new java.util.WeakHashMap<>();
  private void applyBox(View view, JSONObject style) {
    JSONObject edges = style == null ? null : style.optJSONObject("padding_edges");
    if (edges != null) view.setPaddingRelative(dp(edges.optInt("start")), dp(edges.optInt("top")),
        dp(edges.optInt("end")), dp(edges.optInt("bottom")));
    JSONObject border = style == null ? null : style.optJSONObject("border");
    if (border == null || border.optInt("width") == 0) {
      if (originalForeground.containsKey(view)) view.setForeground(originalForeground.remove(view));
      return;
    }
    if (!originalForeground.containsKey(view)) originalForeground.put(view, view.getForeground());
    android.graphics.drawable.GradientDrawable outline = new android.graphics.drawable.GradientDrawable();
    int radius = style.optInt("radius");
    if (radius == 0 && strata != null) {
      if (style.optBoolean("surface")) radius = strata.optInt("card_radius");
      else if (String.valueOf(view.getTag()).startsWith("button/")) radius = strata.optInt("button_radius");
    }
    outline.setColor(android.graphics.Color.TRANSPARENT);
    outline.setCornerRadius(dp(radius));
    outline.setStroke(dp(border.optInt("width")), appearanceColor(border.optJSONObject("color")));
    view.setForeground(outline);
  }

  private void applyStyle(View view, JSONObject style, boolean fresh) {
    if (style != null && style.has("elevation")) {
      if (!originalElevation.containsKey(view))
        originalElevation.put(view, view.getElevation());
      String level = style.optString("elevation");
      view.setElevation(dp(level.equals("high") ? 10 : level.equals("medium") ? 5 : 2));
    } else if (originalElevation.containsKey(view)) {
      view.setElevation(originalElevation.remove(view));
    }
    if (view instanceof Button && String.valueOf(view.getTag()).startsWith("button/")) {
      view.setOutlineProvider(style == null ? roundedButton : android.view.ViewOutlineProvider.BACKGROUND);
      view.setClipToOutline(true);
    }
    if (palette != null && view instanceof Button) {
      Button button = (Button) view;
      button.setAllCaps(false);
      button.setTextColor(color("accent", button.getCurrentTextColor()));
      if (!(button instanceof Switch)) {
        button.setBackgroundTintList(android.content.res.ColorStateList.valueOf(
            color("surface", android.graphics.Color.WHITE)));
      }
    }
    if (strata != null && view instanceof Switch) {
      Switch toggle = (Switch)view;
      toggle.setTextColor(color("text", toggle.getCurrentTextColor()));
      int[][] states = {{android.R.attr.state_checked},{}};
      toggle.setThumbTintList(new android.content.res.ColorStateList(states,new int[]{positive,color("secondary",positive)}));
      toggle.setTrackTintList(new android.content.res.ColorStateList(states,new int[]{(positive & 0xffffff) | 0x66000000,0x66888888}));
    }
    if (strata != null && view instanceof EditText) {
      EditText field = (EditText)view;
      field.setTextColor(color("text",field.getCurrentTextColor()));
      field.setHintTextColor(color("secondary",field.getCurrentHintTextColor()));
    }
    if (palette != null && view instanceof ProgressBar) {
      android.content.res.ColorStateList accent = android.content.res.ColorStateList.valueOf(
          color("accent", android.graphics.Color.BLUE));
      ((ProgressBar) view).setProgressTintList(accent);
      if (view instanceof SeekBar) ((SeekBar) view).setThumbTintList(accent);
    }
    boolean action = strata != null && view instanceof Button && String.valueOf(view.getTag()).startsWith("button/");
    feedback(view, style, fresh);
    JSONObject presence = style == null ? null : style.optJSONObject("presence");
    if (presence != null && !presence.isNull("exit")) exitEffects.put(view, presence.optString("exit"));
    else exitEffects.remove(view);
    if (style == null) {
      if (motionTargets.remove(view) != null) {
        view.animate().cancel();
        view.setAlpha(1); view.setTranslationX(0); view.setTranslationY(0);
        view.setScaleX(1); view.setScaleY(1); view.setRotation(0);
      }
      if (action) styleStrataButton((Button)view,null);
      return;
    }
    if (view instanceof TextView && palette != null) {
      TextView label = (TextView) view;
      String role = style.optString("role");
      String ink = role.equals("title") || role.equals("body") ? "text" : role;
      JSONObject textColor = style.optJSONObject("text_color");
      label.setTextColor(textColor == null ? color(ink, label.getCurrentTextColor()) :
          android.graphics.Color.parseColor(textColor.optString(darkAppearance() ? "dark" : "light")));
      label.setTextSize(role.equals("title") ? 29 : role.equals("secondary") ? 14 : 16);
      label.setTypeface(null, role.equals("title") ? android.graphics.Typeface.BOLD : android.graphics.Typeface.NORMAL);
      int gravity = android.view.Gravity.START;
      switch (style.optString("alignment")) {
        case "center": gravity = android.view.Gravity.CENTER; break;
        case "end": gravity = android.view.Gravity.END; break;
      }
      label.setGravity(gravity | android.view.Gravity.CENTER_VERTICAL);
    }
    int padding = dp(style.optInt("padding"));
    view.setPadding(padding, padding, padding, padding);
    JSONObject surfaceColor = style.optJSONObject("surface_color");
    if (surfaceColor != null || style.optBoolean("surface") || style.optInt("radius") > 0) {
      android.graphics.drawable.GradientDrawable background = new android.graphics.drawable.GradientDrawable();
      background.setColor(surfaceColor != null
          ? android.graphics.Color.parseColor(surfaceColor.optString(darkAppearance() ? "dark" : "light"))
          : style.optBoolean("surface") ? color("surface", 0) : 0);
      int radius = style.optInt("radius");
      if (radius == 0 && strata != null && style.optBoolean("surface")) radius = strata.optInt("card_radius");
      background.setCornerRadius(dp(radius));
      view.setBackground(background);
      view.setClipToOutline(true);
    } else if (!String.valueOf(view.getTag()).startsWith("icon_button/")) view.setBackground(null);
    if (action) styleStrataButton((Button)view,style);
    float opacity = (float) style.optDouble("opacity", 1);
    float y = dp(style.optInt("translation_y"));
    float x = dp(style.optInt("translation_x"));
    float scale = (float)style.optDouble("scale", 1);
    float rotation = (float)style.optDouble("rotation", 0);
    String target = opacity + ":" + x + ":" + y + ":" + scale + ":" + rotation;
    String previous = motionTargets.get(view);
    if (!target.equals(previous)) {
      motionTargets.put(view, target);
      view.animate().cancel();
      JSONObject motion = style.optJSONObject("motion");
      if (!fresh && motion != null && motionEnabled()) {
        view.animate().alpha(opacity).translationX(x).translationY(y).scaleX(scale).scaleY(scale)
            .rotation(rotation).setInterpolator(motionCurve(motion))
            .setDuration(motion.optInt("duration_ms")).start();
      } else {
        view.setAlpha(opacity); view.setTranslationX(x); view.setTranslationY(y);
        view.setScaleX(scale); view.setScaleY(scale); view.setRotation(rotation);
      }
    }
  }

  private void replaceRows(ListView list, JSONArray rows) {
    Items adapter = (Items) list.getAdapter();
    int first = list.getFirstVisiblePosition();
    long anchor = list.getChildCount() == 0 || first >= adapter.getCount() ? -1 : adapter.getItemId(first);
    int offset = list.getChildCount() == 0 ? 0 : list.getChildAt(0).getTop();
    boolean animate = anchor >= 0 && motionEnabled();
    java.util.Map<Long, Integer> oldPositions = new java.util.HashMap<>();
    if (animate) {
      for (int i = 0; i < list.getChildCount() && first + i < adapter.getCount(); i++) {
        oldPositions.put(adapter.getItemId(first + i), list.getChildAt(i).getTop());
      }
    }
    if (!adapter.replace(rows) || anchor < 0) return;
    for (int i = 0; i < adapter.getCount(); i++) {
      if (adapter.getItemId(i) == anchor) { list.setSelectionFromTop(i, offset); break; }
    }
    if (animate) {
      list.getViewTreeObserver().addOnPreDrawListener(new android.view.ViewTreeObserver.OnPreDrawListener() {
        @Override public boolean onPreDraw() {
          list.getViewTreeObserver().removeOnPreDrawListener(this);
          if (adapter.rows != rows) return true;
          int first = list.getFirstVisiblePosition();
          for (int i = 0; i < list.getChildCount() && first + i < adapter.getCount(); i++) {
            View row = list.getChildAt(i);
            Integer from = oldPositions.get(adapter.getItemId(first + i));
            row.animate().cancel();
            row.setAlpha(from == null ? 0 : 1);
            row.setTranslationY(from == null ? 0 : from - row.getTop());
            row.animate().alpha(1).translationY(0).setDuration(170).start();
          }
          return true;
        }
      });
    }
  }

  @Override protected void onStart() {
    super.onStart();
    started = true;
    if (route >= 0) dispatch(route, obj("kind", "lifecycle", "foreground", true));
  }

  @Override protected void onStop() {
    started = false;
    sessions.background();
    for (NativeVideo video : players.values()) video.pause();
    if (route >= 0) dispatch(route, obj("kind", "lifecycle", "foreground", false));
    if (speech != null) speech.cancel();
    pendingSpeech = -1;
    super.onStop();
  }

  private void releasePlayers() {
    for (NativeVideo player : players.values()) player.release();
    players.clear();
  }

  protected View createSurface(String renderer) { throw new IllegalArgumentException("Unknown native surface: " + renderer); }
  protected void bindSurface(View view, Object properties) {}
  protected View inlineRtcView(boolean local) { return rtcView(local); }
  protected View rtcView(boolean local) { return new View(this); }
  protected void rtcEffect(long source, JSONObject effect) {}
  protected void closeRtc() {}

  private final NativePlugins plugins = new NativePlugins(this);

  private void runEffects(JSONArray effects, long source) {
    for (int i = 0; i < effects.length(); i++) {
      JSONObject effect = effects.optJSONObject(i);
      String kind = effect.optString("kind");
      if (source != route && !kind.equals("capability") && !kind.equals("subscribe") && !kind.equals("cancel_capability")) continue;
      switch (kind) {
        case "rtc": case "tilt": rtcEffect(source,effect); break;
        case "capability":
          JSONObject req = effect.optJSONObject("request");
          if ("plugin".equals(req.optString("op"))) {
            plugins.start(source, effect.optLong("id"), req);
            break;
          }
          String feature = DeviceSessions.feature(DeviceUtilities.feature(req.optString("op")));
          switch (feature) {
            case "capture_photo": feature = "camera"; break;
            case "pick_photo": feature = "photos"; break;
            case "export": case "import_document": feature = "files"; break;
          }
          if (feature.equals("permission") || feature.equals("open_settings"))
            sessions.start(source,effect.optLong("id"),req,false);
          else if (!enabled.contains(feature)) capabilityResult(source,effect.optLong("id"),obj("status","unavailable"));
          else if(feature.equals("location") || feature.equals("audio"))
            sessions.start(source,effect.optLong("id"),req,pendingSpeech>=0 || speech!=null && speech.isActive());
          else if (java.util.Arrays.asList("clipboard","haptic","secure","biometrics").contains(feature))
            utilities.start(source,effect.optLong("id"),req);
          else deviceFiles.start(source,effect.optLong("id"),req);
          break;
        case "subscribe": {
          JSONObject spec = effect.optJSONObject("source");
          long id = effect.optLong("id");
          NativeStreams.Provider builtin = !spec.optString("library").equals("erosion.location") ? null :
            (activity, method, payload, sink) -> watchLocation(source,id,method,sink);
          plugins.subscribe(source,id,spec,effect.optString("policy"),builtin);
          break;
        }
        case "cancel_capability": plugins.cancel(effect.optLong("id")); deviceFiles.cancel(effect.optLong("id")); utilities.cancel(effect.optLong("id")); if (effect.optLong("id") != locationWatch) sessions.cancel(effect.optLong("id")); break;
        case "schedule_reminder":
          if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(android.Manifest.permission.POST_NOTIFICATIONS)
              != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            pendingReminder = effect;
            reminderRoute = source;
            requestPermissions(new String[]{android.Manifest.permission.POST_NOTIFICATIONS}, 202);
          } else reminderResult(source, effect, Reminders.schedule(this, effect));
          break;
        case "cancel_reminder":
          Reminders.cancel(this, effect.optInt("id"));
          reminderResult(source, effect, "Reminder canceled");
          break;
        case "fullscreen":
          NativeVideo player = players.get(effect.optString("key"));
          if (player != null) player.fullscreen();
          break;
        case "start_speech":
          long generation = effect.optLong("generation");
          if (sessions.hasMic()) { SpeechInput.emit(e -> dispatch(source,e),generation,"unavailable",""); break; }
          if (checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) !=
              android.content.pm.PackageManager.PERMISSION_GRANTED) {
            pendingSpeech = generation;
            pendingRoute = source;
            requestPermissions(new String[]{android.Manifest.permission.RECORD_AUDIO}, 201);
          } else startSpeech(source, generation);
          break;
        case "finish_speech": if (speech != null) speech.finish(); break;
        case "cancel_speech":
          pendingSpeech = -1;
          if (speech != null) speech.cancel();
          break;
      }
    }
  }

  private void startSpeech(long source, long generation) {
    if (speech == null) speech = new SpeechInput(this);
    speech.start(generation, event -> main.post(() -> dispatch(source, event)));
  }


  @Override protected void onActivityResult(int code, int result, android.content.Intent data) {
    super.onActivityResult(code,result,data);
    if (plugins.result(code, result, data)) return;
    if (!utilities.activityResult(code,result)) deviceFiles.result(code,result,data);
  }

  private final java.util.Map<Long,NativeStreams.Sink> locationListeners = new java.util.HashMap<>();
  private long locationWatch = -1;
  private Runnable watchLocation(long source,long id,String method,NativeStreams.Sink sink) {
    if (!enabled.contains("location") || !method.equals("watch")) {
      ((NativeStreams.Channel)sink).end("unavailable",null);
      return () -> {};
    }
    locationListeners.put(id,sink);
    if (locationWatch < 0) {
      locationWatch = id;
      sessions.start(source,id,obj("op","locate","watch",true),false);
    }
    return () -> {
      locationListeners.remove(id);
      if (locationListeners.isEmpty() && locationWatch >= 0) {
        long old = locationWatch; locationWatch = -1; sessions.cancel(old);
      }
    };
  }
  void capabilityResult(long source, long id, JSONObject outcome) {
    if (id == locationWatch) {
      String status = outcome.optString("status");
      java.util.List<NativeStreams.Sink> sinks = new java.util.ArrayList<>(locationListeners.values());
      if (!status.equals("location")) { locationWatch = -1; locationListeners.clear(); }
      for (NativeStreams.Sink sink : sinks) {
        if (status.equals("location")) sink.emit(outcome.opt("fix"));
        else if (status.equals("unavailable")) ((NativeStreams.Channel)sink).end("unavailable", null);
        else sink.fail(status);
      }
      return;
    }
    JSONObject event = obj("kind","capability_result","id",id,"outcome",outcome);
    if (!started && !rendering && route == source && Looper.myLooper() == Looper.getMainLooper())
      dispatch(source,event);
    else main.post(() -> dispatch(source,event));
  }

  private void reminderResult(long source, JSONObject effect, String status) {
    dispatch(source, obj("kind", "reminder_result", "id", effect.optInt("id"), "status", status));
  }

  @Override public void onRequestPermissionsResult(int request, String[] permissions, int[] grants) {
    super.onRequestPermissionsResult(request, permissions, grants);
    if (plugins.permissionResult(request, permissions, grants)) return;
    if(request>=300 && request<=899){sessions.permission(request,speech!=null && speech.isActive());return;}
    if (request == 202 && pendingReminder != null) {
      JSONObject effect = pendingReminder;
      pendingReminder = null;
      reminderResult(reminderRoute, effect, grants.length > 0 && grants[0] == android.content.pm.PackageManager.PERMISSION_GRANTED
          ? Reminders.schedule(this, effect) : "Notifications are disabled");
      return;
    }
    if (request != 201 || pendingSpeech < 0) return;
    long generation = pendingSpeech, source = pendingRoute;
    pendingSpeech = -1;
    if (source != route || !started) return;
    if (grants.length > 0 && grants[0] == android.content.pm.PackageManager.PERMISSION_GRANTED) {
      startSpeech(source, generation);
    } else SpeechInput.emit(event -> dispatch(source, event), generation, "denied", "");
  }
}

final class StyledLabel extends TextView {
  private final android.content.res.ColorStateList normal;
  StyledLabel(Activity activity){super(activity);normal=getTextColors();}
  void applyError(boolean error){
    if(!error){setTextColor(normal);return;}
    android.content.res.TypedArray colors=getContext().obtainStyledAttributes(new int[]{android.R.attr.colorError});
    try{setTextColor(colors.getColor(0,normal.getDefaultColor()));}finally{colors.recycle();}
  }
}

final class Items extends BaseAdapter {
  private final Activity activity;
  JSONArray rows = new JSONArray();
  private Integer ink;
  void setInk(int next) {
    if (ink == null || ink != next) { ink=next; notifyDataSetChanged(); }
  }
  Items(Activity activity) {
    this.activity = activity;
  }
  boolean replace(JSONArray next) {
    if (rows.toString().equals(next.toString())) return false;
    rows = next;
    notifyDataSetChanged();
    return true;
  }
  public boolean hasStableIds() {
    return true;
  }
  public int getCount() {
    return rows.length();
  }
  public JSONObject getItem(int p) {
    return rows.optJSONObject(p);
  }
  public long getItemId(int p) {
    return getItem(p).optLong("id");
  }
  public View getView(int p, View recycled, android.view.ViewGroup parent) {
    TextView row = recycled == null ? (TextView) activity.getLayoutInflater().inflate(
                                          android.R.layout.simple_list_item_1, parent, false)
                                    : (TextView) recycled;
    if (ink != null) row.setTextColor(ink);
    row.setText(getItem(p).optString("label"));
    row.animate().cancel();
    row.setAlpha(1);
    row.setTranslationY(0);
    return row;
  }
}


