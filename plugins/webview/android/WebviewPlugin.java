package dev.erosion.webview;

import android.app.Activity;
import android.view.View;
import android.webkit.*;
import dev.erosion.host.PluginControls.*;
import dev.erosion.webview.WebviewPluginBindings.*;
import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.util.*;
import java.util.concurrent.*;
import org.json.JSONException;

/** Read-only HTML documents. Fetch each top-level redirect after checking its origin. */
public final class WebviewPlugin implements WebviewPluginBindings.TypedFactory {
  public WebviewPluginBindings.TypedMount makeControl(Activity activity, WebviewPluginBindings.Events events) {
    return new Browser(activity, events);
  }
  static String origin(URI uri) {
    if (!"https".equalsIgnoreCase(uri.getScheme()) || uri.getHost() == null
        || uri.getRawUserInfo() != null)
      return "";
    return "https://" + uri.getHost().toLowerCase(Locale.ROOT)
        + (uri.getPort() < 0 || uri.getPort() == 443 ? "" : ":" + uri.getPort());
  }
  private static final class Browser extends WebView implements TypedMount {
    final Events events;
    final ExecutorService worker = Executors.newSingleThreadExecutor();
    Set<String> origins = Collections.emptySet();
    int generation;
    Future<?> pending;
    String current;
    Page requested;
    Browser(Activity a, Events e) {
      super(a);
      events = e;
      getSettings().setJavaScriptEnabled(false);
      getSettings().setAllowFileAccess(false);
      getSettings().setAllowContentAccess(false);
      getSettings().setBlockNetworkLoads(true);
      setMinimumHeight((int) (220 * a.getResources().getDisplayMetrics().density));
      setWebViewClient(new WebViewClient() {
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest r) {
          if (r.isForMainFrame())
            open(r.getUrl().toString());
          return true;
        }
        @Override
        public void onPageFinished(WebView view, String url) {
          if (current != null
              && (url.equals(current)
                  || (current.equals("about:blank") && url.startsWith("data:"))))
            events.emitLoaded(new LoadedPage(current));
        }
      });
    }
    @Override
    protected void onMeasure(int widthSpec, int heightSpec) {
      int height = MeasureSpec.getMode(heightSpec) == MeasureSpec.EXACTLY
          ? heightSpec
          : MeasureSpec.makeMeasureSpec(
                resolveSize(getMinimumHeight(), heightSpec), MeasureSpec.EXACTLY);
      super.onMeasure(widthSpec, height);
    }
    public View view() {
      return this;
    }
    public void apply(Props props, List<Slot> slots) {
      Set<String> allowed = new HashSet<>();
      for (String raw : props.origins) {
        try {
          URI u = URI.create(raw);
          String o = origin(u);
          if (!o.isEmpty() && (u.getPath().isEmpty() || u.getPath().equals("/"))
              && u.getQuery() == null && u.getFragment() == null)
            allowed.add(o);
        } catch (IllegalArgumentException ignored) {
        }
      }
      boolean same = requested != null && props.page.kind == requested.kind
          && props.page.value.equals(requested.value);
      boolean policyChanged = !allowed.equals(origins);
      origins = allowed;
      if (same
          && (!policyChanged
              || ("about:blank".equals(current) && requested.kind == ContentKind.Html)))
        return;
      requested = props.page;
      if (props.page.kind == ContentKind.Html) {
        cancel();
        show("about:blank", props.page.value);
      } else
        open(props.page.value);
    }
    void cancel() {
      generation++;
      if (pending != null)
        pending.cancel(true);
      stopLoading();
      current = null;
    }
    void show(String url, String html) {
      current = url;
      loadDataWithBaseURL(url, html, "text/html", "UTF-8", url);
    }
    void open(String raw) {
      cancel();
      int request = generation;
      Set<String> allowed = origins;
      pending = worker.submit(() -> {
        try {
          URI url = new URI(raw);
          if (!url.isAbsolute()
              || ("https".equalsIgnoreCase(url.getScheme()) && url.getHost() == null))
            throw new IOException("Invalid page address");
          for (int i = 0; i <= 10; i++) {
            if (!allowed.contains(origin(url))) {
              String blocked = url.toString();
              post(() -> {
                if (request == generation)
                  events.emitBlocked(new BlockedPage(blocked));
              });
              return;
            }
            HttpURLConnection c = (HttpURLConnection) url.toURL().openConnection();
            try {
              c.setInstanceFollowRedirects(false);
              c.setConnectTimeout(10000);
              c.setReadTimeout(10000);
              int code = c.getResponseCode();
              if (code >= 300 && code < 400 && c.getHeaderField("Location") != null) {
                url = url.resolve(c.getHeaderField("Location"));
                continue;
              }
              if (code < 200 || code >= 300)
                throw new IOException("HTTP " + code);
              try (InputStream in = c.getInputStream();
                  ByteArrayOutputStream out = new ByteArrayOutputStream()) {
                byte[] buf = new byte[8192];
                int n;
                while ((n = in.read(buf)) != -1) {
                  if (out.size() + n > 2097152)
                    throw new IOException("Page exceeds 2 MiB");
                  out.write(buf, 0, n);
                }
                String page = out.toString("UTF-8"), finalUrl = url.toString();
                post(() -> {
                  if (request == generation)
                    show(finalUrl, page);
                });
                return;
              }
            } finally {
              c.disconnect();
            }
          }
          throw new IOException("Too many redirects");
        } catch (Exception ex) {
          post(() -> {
            if (request == generation)
              events.emitLoadFailed(new LoadFailure(ex.toString()));
          });
        }
      });
    }
    public void dispose() {
      cancel();
      worker.shutdownNow();
      setWebViewClient(new WebViewClient());
      destroy();
    }
  }
}
