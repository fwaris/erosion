param([string]$Serial, [switch]$BuildOnly)
Push-Location $PSScriptRoot
try {
    & "$PSScriptRoot/../../../scripts/run-android.ps1" -Sample 'gallery' @PSBoundParameters
} finally {
    Pop-Location
}
