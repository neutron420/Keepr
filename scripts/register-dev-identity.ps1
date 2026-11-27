<#
.SYNOPSIS
    Registers an MSIX Sparse Package identity (Package with External Location) for Keepr on Windows.
.DESCRIPTION
    Grants the unpackaged Keepr desktop binary a Package Family Name (PFN) so that
    Windows.Security.Credentials.KeyCredentialManager keys are strictly isolated to Keepr
    rather than falling back to user-account-wide scope or failing with ERROR_NO_PACKAGE_IDENTITY (0x80073D54).
#>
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
