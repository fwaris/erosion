$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
Set-Location (Join-Path $PSScriptRoot '..')
. "$PSScriptRoot/android-env.ps1"
foreach ($sample in 'gallery','falling-blocks','field-catch') {
    & ./scripts/run-android.ps1 -Sample $sample -BuildOnly
}
