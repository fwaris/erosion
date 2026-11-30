# Sourced by macOS Android entry points. Respect the developer's toolchain selection.
export ANDROID_HOME="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-$ANDROID_HOME/ndk/27.3.13750724}"
if [[ -z ${JAVA_HOME:-} ]]; then
  JAVA_HOME=$(/usr/libexec/java_home -v 21 2>/dev/null) || {
    echo 'Set JAVA_HOME to a JDK 21 installation.' >&2; exit 1;
  }
  export JAVA_HOME
fi
adb="$ANDROID_HOME/platform-tools/adb"
