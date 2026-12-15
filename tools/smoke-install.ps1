# SPDX-License-Identifier: AGPL-3.0-or-later
param([Parameter(Mandatory=$true)][string]$Installer)
$ErrorActionPreference = 'Stop'
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$installDir = Join-Path $env:RUNNER_TEMP 'exe-rust-smoke'
$setup = Start-Process -FilePath $installerPath -ArgumentList "/S /D=$installDir" -Wait -PassThru
if ($setup.ExitCode -ne 0) { throw "NSIS exited with $($setup.ExitCode)" }
$exe = Join-Path $installDir 'exe-rust-lab.exe'
if (-not (Test-Path -LiteralPath $exe)) { throw "Installed binary not found: $exe" }
$proc = Start-Process -FilePath $exe -PassThru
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
    Write-Host 'Installer and window launch passed. Editor functionality is NOT validated by this smoke test.'
} finally {
    if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
}
