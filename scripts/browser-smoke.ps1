param(
    [string]$WasmBindgen = 'wasm-bindgen'
)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $lock = Get-Content Cargo.lock -Raw
    $match = [regex]::Match($lock, 'name = "wasm-bindgen"\s+version = "([^"]+)"')
    if (!$match.Success) { throw 'wasm-bindgen version not found in Cargo.lock' }
    $version = $match.Groups[1].Value
    $cliVersion = & $WasmBindgen --version
    if ($LASTEXITCODE -ne 0 -or $cliVersion -ne "wasm-bindgen $version") {
        throw "Expected wasm-bindgen $version, got $cliVersion"
    }
    & cargo build -p browser-bridge --target wasm32-unknown-unknown --locked
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & $WasmBindgen target/wasm32-unknown-unknown/debug/browser_bridge.wasm --target web --out-dir target/browser-smoke/pkg
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    & node tests/browser-smoke/run.mjs
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}
