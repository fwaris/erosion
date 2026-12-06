param([Parameter(Mandatory)][ValidateSet('gallery','falling-blocks','field-catch')][string]$Sample)
$Sample = $Sample.ToLowerInvariant()
$ErrorActionPreference='Stop'
Set-Location (Join-Path $PSScriptRoot '..')
& "$PSScriptRoot/build-native-android.ps1" -Package "sample-$Sample" -OutputDirectory "$PWD/samples/$Sample/build/android/jni"
