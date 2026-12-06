param(
    [string]$ExternalLocation = (Resolve-Path (Join-Path $PSScriptRoot "..\target\debug")).Path
)

$ErrorActionPreference = "Stop"
$ManifestPath = (Resolve-Path (Join-Path $PSScriptRoot "..\apps\desktop\src-tauri\windows\AppxManifest.xml")).Path

Write-Host "Registering Sparse Package identity for Keepr..."
Write-Host "  Manifest:          $ManifestPath"
Write-Host "  ExternalLocation:  $ExternalLocation"

Add-AppxPackage -Register $ManifestPath -ExternalLocation $ExternalLocation

Write-Host "Registered successfully. Keepr now has Package Family Name isolation."
