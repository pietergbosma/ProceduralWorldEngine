$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    foreach ($arguments in @(
        'fmt --all -- --check',
        'test --workspace --locked',
        'build -p browser-bridge --target wasm32-unknown-unknown --locked'
    )) {
        Write-Host "cargo $arguments"
        & cargo @($arguments.Split(' '))
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
} finally {
    Pop-Location
}
