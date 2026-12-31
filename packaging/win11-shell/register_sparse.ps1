# Windows 11 Modern Context Menu (Sparse Package) Registration
# Requires a trusted code-signing certificate (or local self-signed cert in Trusted Root for dev testing).
param(
    [Parameter(Mandatory=$true)]
    [string]$ExternalLocation,
    [string]$ManifestPath = "$PSScriptRoot\AppxManifest.xml"
)

$ErrorActionPreference = 'Stop'
Write-Host "Registering RySRT sparse package identity for $ExternalLocation ..."
Add-AppxPackage -Path $ManifestPath -ExternalLocation $ExternalLocation -Register
Write-Host "Done. Verify in Windows 11 Explorer right-click menu."
