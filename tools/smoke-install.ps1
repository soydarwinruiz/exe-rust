# SPDX-License-Identifier: AGPL-3.0-or-later
param([Parameter(Mandatory=$true)][string]$Installer)
$ErrorActionPreference = 'Stop'
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$installDir = Join-Path $env:RUNNER_TEMP 'exe-rust-smoke'
$setup = Start-Process -FilePath $installerPath -ArgumentList "/S /D=$installDir" -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "NSIS exited with $($setup.ExitCode)" }
$exe = Join-Path $installDir 'exe-rust-lab.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw "Installed binary not found: $exe" }
# Remote debugging is confined to the disposable CI process, not the release configuration.
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9222 --remote-debugging-address=127.0.0.1'
$proc = Start-Process -FilePath $exe -PassThru
Remove-Item Env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
try {
    $deadline = (Get-Date).AddSeconds(90)
    $ready = $false
    do {
        Start-Sleep -Seconds 2
        $proc.Refresh()
        if ($proc.HasExited) { throw "Application terminated: $($proc.ExitCode)" }
        if ($proc.MainWindowHandle -ne 0 -and $proc.MainWindowTitle -like '*eXe Rust Lab*') { $ready = $true; break }
    } while ((Get-Date) -lt $deadline)
    if (-not $ready) { throw 'Application window did not appear' }
    Start-Sleep -Seconds 5
    $proc.Refresh()
    if ($proc.HasExited) { throw 'Application exited after window appeared' }
    $proof = Join-Path $env:RUNNER_TEMP 'roundtrip.elpx'
    & node tools/smoke-editor.cjs $proof
    if ($LASTEXITCODE -ne 0) { throw 'Installed editor round-trip failed' }
    & cargo run --release --manifest-path core/Cargo.toml -- verify $proof
    if ($LASTEXITCODE -ne 0) { throw 'Saved ELPX integrity check failed' }
    Write-Host 'Installer, editor round trip and native ZIP integrity check passed.'
} finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
}
