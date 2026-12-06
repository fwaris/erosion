package dev.erosion.host;

final class ErosionBridge {
  static {
    System.loadLibrary("erosion");
  }
  static volatile java.util.function.LongConsumer wake;
  static native long attach();
  static native void detach(long attachment);
  private static void postWake(long attachment) {
    java.util.function.LongConsumer target = wake;
    if (target != null) target.accept(attachment);
  }
  static native byte[] exchange(byte[] json);
}
