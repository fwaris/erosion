$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/android-env.ps1"
foreach ($sample in 'gallery','falling-blocks','field-catch') {
    & ./scripts/build-android.ps1 -Sample $sample
}
& ./android/mobile/gradlew.bat -p android/mobile assembleRelease
