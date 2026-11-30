param(
    [Parameter(Mandatory, Position=0)]
    [ValidateSet('gallery','falling-blocks','field-catch')] [string]$Sample,
    [string]$Serial
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/android-env.ps1"
$adb = Join-Path $env:ANDROID_HOME 'platform-tools/adb.exe'
$target = @()
if ($Serial) { $target = @('-s', $Serial) }
& $adb @target get-state
$module, $package, $activity = switch ($Sample) {
    gallery { 'gallery','study.samples.gallery','dev.erosion.host.ErosionActivity' }
    falling-blocks { 'fallingBlocks','study.samples.blocks','dev.erosion.host.ErosionActivity' }
    field-catch { 'fieldCatch','com.erosion.fieldcatch','com.erosion.fieldcatch.FieldCatchActivity' }
}
& ./scripts/build-android.ps1 -Sample $Sample
& ./android/mobile/gradlew.bat -p android/mobile "-PerosionModule=$module" (':' + $module + ':assembleDebug')
& $adb @target install -r "android/mobile/$module/build/outputs/apk/debug/$module-debug.apk"
if ($Sample -eq 'field-catch') {
    $config = Get-Content 'android/mobile/fieldCatch/build/generated/fieldCatchBroker/field-catch.json' -Raw | ConvertFrom-Json
    if ($config.localEndpoint) { & $adb @target reverse tcp:8787 tcp:8787 }
}
& $adb @target shell am start -W -n "$package/$activity"
