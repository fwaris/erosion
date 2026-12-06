param([string]$Serial)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
$framework = cargo run --quiet --locked --example erosion-root
. "$framework/scripts/android-env.ps1"
$adb = Join-Path $env:ANDROID_HOME 'platform-tools/adb.exe'
$device = @()
if ($Serial) { $device = @('-s', $Serial) }
& $adb @device get-state
& "$framework/scripts/build-native-android.ps1" -Package '@PACKAGE@' -OutputDirectory "$PWD/build/android/jni"
& "$framework/framework/android/gradlew.bat" -p "$PWD/android" "-PerosionRoot=$framework" :app:assembleDebug
& $adb @device install -r android/app/build/outputs/apk/debug/app-debug.apk
& $adb @device shell am start -W -n '@ID@/dev.erosion.host.ErosionActivity'
