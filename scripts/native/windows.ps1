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
    & $compiler "/DAppVersion=$version" scripts\native\windows.iss
    if ($LASTEXITCODE) { throw 'installer build failed' }
    Get-Item target\native\AnyBot-Setup.exe
} finally { Pop-Location }
