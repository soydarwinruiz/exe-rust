# SPDX-License-Identifier: AGPL-3.0-or-later
param([switch]$CheckOnly)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { throw 'Instala Rust estable mediante rustup.' }
if (-not (Test-Path 'web/.upstream-revision') -or -not (Test-Path 'web/app/app.bundle.js')) { throw 'Ejecuta prepare.ps1 primero. No se empaquetara la pantalla de desarrollo.' }
if ((Get-Content 'web/.upstream-revision' -Raw).Trim() -ne '037791672013ce73d592351c8ed9197dc4113ec4') { throw 'Revision upstream incorrecta.' }
& python tools/make_icon.py
if ($LASTEXITCODE -ne 0) { throw 'Fallo la generacion de iconos.' }
& cargo test --manifest-path core/Cargo.toml
if ($LASTEXITCODE -ne 0) { throw 'Fallaron las pruebas Rust.' }
if ($CheckOnly) {
    & cargo check --manifest-path src-tauri/Cargo.toml
    if ($LASTEXITCODE -ne 0) { throw 'Fallo la comprobacion Tauri.' }
} else {
    & cargo tauri build --bundles nsis
    if ($LASTEXITCODE -ne 0) { throw 'Fallo la compilacion del instalador.' }
    Write-Host 'Consulta src-tauri/target/release/bundle/nsis/. Instalador experimental.'
}
