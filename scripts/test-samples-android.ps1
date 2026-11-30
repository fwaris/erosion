param([Parameter(Mandatory)][string]$Serial)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/android-env.ps1"
$adb = Join-Path $env:ANDROID_HOME 'platform-tools/adb.exe'
if (!(Test-Path $adb)) { $adb = 'adb' }
foreach ($sample in 'gallery','falling-blocks','field-catch') {
    & ./scripts/build-android.ps1 -Sample $sample
}
& ./android/mobile/gradlew.bat -p android/mobile assembleDebug assembleDebugAndroidTest
$apps = [ordered]@{gallery='study.samples.gallery';fallingBlocks='study.samples.blocks';fieldCatch='com.erosion.fieldcatch'}
foreach ($entry in $apps.GetEnumerator()) {
    $module = $entry.Key
    $testPackage = "$($entry.Value).test"
    $root = "android/mobile/$module/build/outputs/apk"
    & $adb -s $Serial install -r "$root/debug/$module-debug.apk"
    & $adb -s $Serial install -r "$root/androidTest/debug/$module-debug-androidTest.apk"
    $result = & $adb -s $Serial shell am instrument -w "$testPackage/dev.erosion.host.SampleProbe"
    $result | Write-Output
    if (!($result -match '^PASS ')) { throw "Instrumentation failed for $module" }
}
