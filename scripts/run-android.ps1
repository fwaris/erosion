param(
    [Parameter(Mandatory, Position=0)]
    [ValidateSet('gallery','falling-blocks','field-catch')] [string]$Sample,
    [string]$Serial,
    [switch]$BuildOnly
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/android-env.ps1"
$adb = Join-Path $env:ANDROID_HOME 'platform-tools/adb.exe'
$target = @()
if ($Serial) { $target = @('-s', $Serial) }
if (!$BuildOnly) { & $adb @target get-state }
$package, $activity = switch ($Sample) {
    gallery { 'study.samples.gallery','dev.erosion.host.ErosionActivity' }
    falling-blocks { 'study.samples.blocks','dev.erosion.host.ErosionActivity' }
    field-catch { 'com.erosion.fieldcatch','com.erosion.fieldcatch.FieldCatchActivity' }
}
& ./scripts/build-android.ps1 -Sample $Sample
$variant = if ($BuildOnly) { 'release' } else { 'debug' }
$task = if ($BuildOnly) { ':app:assembleRelease' } else { ':app:assembleDebug' }
& ./framework/android/gradlew.bat -p "samples/$Sample/android" $task
$apk = "samples/$Sample/android/app/build/outputs/apk/$variant/app-$variant.apk"
if ($BuildOnly) { Write-Output (Get-Item -LiteralPath $apk).FullName; return }
& $adb @target install -r $apk
if ($Sample -eq 'field-catch') {
    $config = Get-Content 'samples/field-catch/android/app/build/generated/fieldCatchBroker/field-catch.json' -Raw | ConvertFrom-Json
    if ($config.localEndpoint) { & $adb @target reverse tcp:8787 tcp:8787 }
}
& $adb @target shell am start -W -n "$package/$activity"
