param([string]$Serial, [switch]$BuildOnly)
Push-Location $PSScriptRoot
try {
    & "$PSScriptRoot/../../../scripts/run-android.ps1" -Sample 'field-catch' @PSBoundParameters
} finally {
    Pop-Location
}
