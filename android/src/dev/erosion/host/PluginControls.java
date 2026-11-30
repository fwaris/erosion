package dev.erosion.host;

import android.app.Activity;
import android.view.View;
import java.util.*;
import org.json.*;

/** Public native side of a control mount. A slot's view belongs to the Erosion renderer. */
public final class PluginControls {
  private PluginControls() {}
  public interface Factory {
    Mount create(Activity activity, Sink sink);
  }
  public interface Mount {
    View view();
    /** Effective app appearance, including an in-app override of system dark mode. */
    default void appearanceChanged(boolean dark) {}
    void update(Object props, List<Slot> slots) throws JSONException;
    void dispose();
  }
  public static final class Slot {
    public final String key;
    public final View view;
    Slot(String key, View view) {
      this.key = key;
      this.view = view;
    }
  }
  public interface Sink {
    void send(String event, Object payload);
    default<T> void emit(String event, Codec<T> codec, T value) {
      try {
        send(event, codec.write(value));
      } catch (JSONException error) {
        throw new IllegalArgumentException("Invalid " + event, error);
      }
    }
  }
  public interface Codec<T> {
    T read(Object value) throws JSONException;
    Object write(T value) throws JSONException;
  }
  public static final class Wire {
    private interface Reader<T> {
      T read(Object value) throws JSONException;
    }
    private static <T> Codec<T> scalar(Reader<T> reader) {
      return new Codec<T>() {
        public T read(Object value) throws JSONException {
          return reader.read(value);
        }
        public Object write(T value) throws JSONException {
          return reader.read(value);
        }
      };
    }
    static <T> T require(Object value, Class<T> type) throws JSONException {
      if (!type.isInstance(value))
        throw new JSONException("Expected " + type.getSimpleName());
      return type.cast(value);
    }
    public static JSONObject object(Object value) throws JSONException {
      return require(value, JSONObject.class);
    }
    public static final Codec<String> STRING = scalar(v -> require(v, String.class));
    public static final Codec<Boolean> BOOL = scalar(v -> require(v, Boolean.class));
    public static final Codec<Long> I64 = scalar(v -> {
      if (v instanceof Integer || v instanceof Long)
        return ((Number) v).longValue();
      throw new JSONException("Expected integer");
    });
    public static final Codec<Integer> I32 = scalar(v -> {
      long n = I64.read(v);
      if (n != (int) n)
        throw new JSONException("Out of range");
      return (int) n;
    });
    public static final Codec<Double> F64 = scalar(v -> {
      double d = require(v, Number.class).doubleValue();
      if (!Double.isFinite(d))
        throw new JSONException("Nonfinite number");
      return d;
    });
    public static final Codec<Float> F32 = scalar(v -> {
      float f = F64.read(v).floatValue();
      if (!Float.isFinite(f))
        throw new JSONException("Out of range");
      return f;
    });
    public static <T> Codec<T> optional(Codec<T> inner) {
      return new Codec<T>() {
        public T read(Object v) throws JSONException {
          return v == null || v == JSONObject.NULL ? null : inner.read(v);
        }
        public Object write(T v) throws JSONException {
          return v == null ? JSONObject.NULL : inner.write(v);
        }
      };
    }
    public static <T> Codec<List<T>> list(Codec<T> inner) {
      return new Codec<List<T>>() {
        public List<T> read(Object v) throws JSONException {
          JSONArray a = require(v, JSONArray.class);
          List<T> result = new ArrayList<>();
          for (int i = 0; i < a.length(); i++) result.add(inner.read(a.get(i)));
          return result;
        }
        public Object write(List<T> v) throws JSONException {
          JSONArray a = new JSONArray();
          for (T item : v) a.put(inner.write(item));
          return a;
        }
      };
    }
    public static <T extends Enum<T>> Codec<T> enumeration(Class<T> type) {
      return new Codec<T>() {
        public T read(Object v) throws JSONException {
          try {
            return Enum.valueOf(type, STRING.read(v));
          } catch (IllegalArgumentException e) {
            throw new JSONException("Invalid " + type.getSimpleName());
          }
        }
        public Object write(T v) {
          return v.name();
        }
      };
    }
  }
}
