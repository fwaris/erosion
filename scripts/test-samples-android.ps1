param([Parameter(Mandatory)][string]$Serial)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/android-env.ps1"
$adb = Join-Path $env:ANDROID_HOME 'platform-tools/adb.exe'
if (!(Test-Path $adb)) { $adb = 'adb' }
$apps = [ordered]@{gallery='study.samples.gallery';'falling-blocks'='study.samples.blocks';'field-catch'='com.erosion.fieldcatch'}
foreach ($entry in $apps.GetEnumerator()) {
    $sample = $entry.Key
    & ./scripts/build-android.ps1 -Sample $sample
    & ./framework/android/gradlew.bat -p "samples/$sample/android" :app:assembleDebug :app:assembleDebugAndroidTest
    $testPackage = "$($entry.Value).test"
    $root = "samples/$sample/android/app/build/outputs/apk"
    & $adb -s $Serial install -r "$root/debug/app-debug.apk"
    & $adb -s $Serial install -r "$root/androidTest/debug/app-debug-androidTest.apk"
    $result = & $adb -s $Serial shell am instrument -w "$testPackage/dev.erosion.host.SampleProbe"
    $result | Write-Output
    if (!($result -match '^PASS ')) { throw "Instrumentation failed for $sample" }
}
