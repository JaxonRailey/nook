# Firma Authenticode di un file (installer ed eseguibile), chiamata da Tauri durante `pnpm tauri build`
# tramite bundle.windows.signCommand. Senza certificato configurato non fa nulla, così la build resta possibile.
#
# Certificato nell'archivio di Windows:  $env:NOOK_SIGN_THUMBPRINT = "<impronta SHA1>"
# Certificato in un file .pfx:           $env:NOOK_SIGN_PFX = "C:\percorso\nook.pfx"; $env:NOOK_SIGN_PFX_PASSWORD = "..."
# Server dei marcatori temporali (facoltativo): $env:NOOK_SIGN_TIMESTAMP (default DigiCert)
param([Parameter(Mandatory = $true)][string]$File)

$ErrorActionPreference = "Stop"
$thumb = $env:NOOK_SIGN_THUMBPRINT
$pfx = $env:NOOK_SIGN_PFX
if (-not $thumb -and -not $pfx) {
    Write-Host "sign.ps1: nessun certificato configurato (NOOK_SIGN_THUMBPRINT / NOOK_SIGN_PFX), $File resta non firmato"
    exit 0
}

$signtool = (Get-Command signtool.exe -ErrorAction SilentlyContinue).Source
if (-not $signtool) {
    $signtool = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin" -Recurse -Filter signtool.exe -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match "\\x64\\" } | Sort-Object FullName -Descending | Select-Object -First 1 -ExpandProperty FullName
}
$timestamp = if ($env:NOOK_SIGN_TIMESTAMP) { $env:NOOK_SIGN_TIMESTAMP } else { "http://timestamp.digicert.com" }

if (-not $signtool) {
    # Senza il Windows SDK (x64) si usa il cmdlet di PowerShell, che fa lo stesso lavoro.
    if ($thumb) {
        $cert = Get-ChildItem Cert:\CurrentUser\My, Cert:\LocalMachine\My | Where-Object Thumbprint -eq $thumb | Select-Object -First 1
    } else {
        $cert = [System.Security.Cryptography.X509Certificates.X509Certificate2]::new($pfx, $env:NOOK_SIGN_PFX_PASSWORD)
    }
    if (-not $cert) { throw "certificato non trovato" }
    $result = Set-AuthenticodeSignature -FilePath $File -Certificate $cert -HashAlgorithm SHA256 -TimestampServer $timestamp
    if (-not $result.SignerCertificate) { throw "firma fallita: $($result.StatusMessage)" }
    Write-Host "sign.ps1: firmato $File"
    exit 0
}
$args = @("sign", "/fd", "SHA256", "/td", "SHA256", "/tr", $timestamp, "/d", "Nook")
if ($thumb) { $args += @("/sha1", $thumb) } else { $args += @("/f", $pfx, "/p", $env:NOOK_SIGN_PFX_PASSWORD) }
& $signtool @args $File
if ($LASTEXITCODE -ne 0) { throw "signtool ha fallito (codice $LASTEXITCODE)" }
