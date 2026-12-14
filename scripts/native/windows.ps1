param([string]$CertificateThumbprint, [string]$TimestampUrl)
function Sign-Artifact([string]$File) {
    if (!$CertificateThumbprint) { return }
    if (!$TimestampUrl) { throw 'TimestampUrl is required when signing' }
    & signtool.exe sign /sha1 $CertificateThumbprint /fd SHA256 /tr $TimestampUrl /td SHA256 $File
    if ($LASTEXITCODE) { throw "Signing failed for $File" }
    & signtool.exe verify /pa $File
    if ($LASTEXITCODE) { throw "Signature validation failed for $File" }
}
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..\..')
try {
    $compiler = (Get-Command ISCC.exe).Source
    $version = (Get-Content desktop/tauri.conf.json -Raw | ConvertFrom-Json).version
    Push-Location web
    try {
        npm ci
        if ($LASTEXITCODE) { throw 'npm ci failed' }
        npm run build
        if ($LASTEXITCODE) { throw 'web build failed' }
    } finally { Pop-Location }
    cargo build --locked --release -p anybot-app
    if ($LASTEXITCODE) { throw 'host build failed' }
    Push-Location desktop
    try {
        $tauri = '..\web\node_modules\.bin\tauri.cmd'
        & $tauri icon icons/icon.png -o ../target/native/icons
        if ($LASTEXITCODE) { throw 'icon generation failed' }
        '{"bundle":{"icon":["../target/native/icons/icon.ico"]}}' | Set-Content ../target/native/windows.json -Encoding ASCII
        & $tauri build --no-bundle --config ../target/native/windows.json
        if ($LASTEXITCODE) { throw 'desktop build failed' }
    } finally { Pop-Location }
    $bootstrap = 'target\native\MicrosoftEdgeWebview2Setup.exe'
    if (!(Test-Path $bootstrap)) {
        Invoke-WebRequest -UseBasicParsing -Uri 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $bootstrap
    }
    $signature = Get-AuthenticodeSignature $bootstrap
    if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch '(^|, )O=Microsoft Corporation(,|$)') {
        throw 'WebView2 bootstrapper needs a valid Microsoft signature'
    }
    Sign-Artifact 'target\release\anybot.exe'
    Sign-Artifact 'target\desktop\release\anybot-desktop.exe'
    & $compiler "/DAppVersion=$version" scripts\native\windows.iss
    if ($LASTEXITCODE) { throw 'installer build failed' }
    Sign-Artifact 'target\native\AnyBot-Setup.exe'
    Get-Item target\native\AnyBot-Setup.exe
} finally { Pop-Location }
