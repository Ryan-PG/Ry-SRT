# Code-signs a Windows file with the certificate of the Release workflow. Does nothing when no certificate is
# configured, so the workflow runs unsigned until the repository secrets are added:
#   WINDOWS_CERTIFICATE           the .pfx or .p12 file, Base64-encoded
#   WINDOWS_CERTIFICATE_PASSWORD  its password
# Usage: .\tools\code_sign.ps1 dist\RySRT.exe
param([Parameter(Mandatory = $true)][string[]]$Path)
$ErrorActionPreference = 'Stop'
if (-not $env:WINDOWS_CERTIFICATE) {
    Write-Host 'No WINDOWS_CERTIFICATE secret: skipping the code signature.'
    return
}
$pfx = Join-Path $env:RUNNER_TEMP 'RySRT-certificate.pfx'
[IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:WINDOWS_CERTIFICATE))
try {
    $signtool = Get-ChildItem 'C:\Program Files (x86)\Windows Kits\10\bin\*\x64\signtool.exe' -ErrorAction SilentlyContinue |
        Sort-Object FullName | Select-Object -Last 1 -ExpandProperty FullName
    if (-not $signtool) { throw 'signtool.exe was not found in the Windows SDK.' }
    foreach ($file in $Path) {
        if (-not (Test-Path $file)) { throw "Nothing to sign at $file." }
        # the timestamp keeps the signature valid after the certificate itself expires
        & $signtool sign /fd SHA256 /td SHA256 /tr http://timestamp.digicert.com /f $pfx /p $env:WINDOWS_CERTIFICATE_PASSWORD $file
        if ($LASTEXITCODE) { throw "signtool failed with exit code $LASTEXITCODE on $file." }
        & $signtool verify /pa $file
        if ($LASTEXITCODE) { throw "The signature on $file could not be verified." }
    }
} finally {
    if (Test-Path $pfx) { Remove-Item $pfx -Force }
}
