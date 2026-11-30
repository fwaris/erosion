# Shared by the Windows build and test entry points. Explicit shell settings win.
foreach ($name in 'ANDROID_HOME', 'ANDROID_NDK_HOME', 'JAVA_HOME') {
    if (![Environment]::GetEnvironmentVariable($name)) {
        [Environment]::SetEnvironmentVariable($name, [Environment]::GetEnvironmentVariable($name, 'User'))
    }
}
if (!$env:ANDROID_HOME) { $env:ANDROID_HOME = Join-Path $env:LOCALAPPDATA 'Android/Sdk' }
if (!(Test-Path -LiteralPath "$env:ANDROID_HOME/platforms/android-35/android.jar")) {
    throw 'Set ANDROID_HOME to the Android SDK containing platforms;android-35. See README.md.'
}
if (!$env:JAVA_HOME -or !(Test-Path -LiteralPath "$env:JAVA_HOME/bin/javac.exe")) {
    throw 'Set JAVA_HOME to a JDK 21 installation. See README.md.'
}
