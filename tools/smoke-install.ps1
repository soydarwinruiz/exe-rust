# SPDX-License-Identifier: AGPL-3.0-or-later
param([Parameter(Mandatory=$true)][string]$Installer)
$ErrorActionPreference = 'Stop'
# WebView2 150+ ignores WEBVIEW2_* overrides in elevated processes.
# Use a temporary, per-application machine policy only on a disposable CI runner.
# https://github.com/MicrosoftEdge/WebView2Feedback/issues/5645
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This test is restricted to disposable GitHub-hosted Windows runners.'
}
$installerPath = (Resolve-Path -LiteralPath $Installer).Path
$installDir = Join-Path $env:RUNNER_TEMP 'exe-rust-smoke'
$exe = Join-Path $installDir 'exe-rust-lab.exe'
$policyRoot = 'HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2'
$argsKey = Join-Path $policyRoot 'AdditionalBrowserArguments'
$dataKey = Join-Path $policyRoot 'UserDataFolder'
$profile = Join-Path $env:RUNNER_TEMP ('exe-rust-webview-' + [guid]::NewGuid().ToString('N'))
$names = @('exe-rust-lab.exe','org.exerustlab.desktop')
$created = @()
$proc = $null
try {
    foreach ($key in @($argsKey,$dataKey)) {
        if (-not (Test-Path -LiteralPath $key)) { New-Item -Path $key -Force | Out-Null }
        foreach ($name in $names) {
            if ($null -ne (Get-ItemPropertyValue -LiteralPath $key -Name $name -ErrorAction SilentlyContinue)) {
                throw "Unexpected pre-existing policy: $key / $name"
            }
            $value = if ($key -eq $argsKey) { '--remote-debugging-port=9222 --remote-debugging-address=127.0.0.1' } else { $profile }
            New-ItemProperty -LiteralPath $key -Name $name -Value $value -PropertyType String | Out-Null
            $created += @{ Key = $key; Name = $name }
        }
    }
    $setup = Start-Process -FilePath $installerPath -ArgumentList "/S /D=$installDir" -Wait -PassThru
    if ($setup.ExitCode -ne 0) { throw "NSIS exited with $($setup.ExitCode)" }
    if (-not (Test-Path -LiteralPath $exe)) { throw "Installed binary not found: $exe" }
    # Avoid a reused WebView process in case NSIS already launched the app.
    Get-Process -Name 'exe-rust-lab' -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe } | Stop-Process -Force
    $proc = Start-Process -FilePath $exe -PassThru
    $deadline = (Get-Date).AddSeconds(90)
    $ready = $false
    do {
        Start-Sleep -Seconds 2
        $proc.Refresh()
        if ($proc.HasExited) { throw "Application terminated: $($proc.ExitCode)" }
        if ($proc.MainWindowHandle -ne 0 -and $proc.MainWindowTitle -like '*eXe Rust Lab*') { $ready = $true; break }
    } while ((Get-Date) -lt $deadline)
    if (-not $ready) { throw 'Application window did not appear' }
    Write-Host 'Installed app window appeared; waiting for the editor round trip.'
    $proof = Join-Path $env:RUNNER_TEMP 'roundtrip.elpx'
    & node tools/smoke-editor.cjs $proof
    if ($LASTEXITCODE -ne 0) {
        Get-CimInstance Win32_Process -Filter "Name='msedgewebview2.exe'" | Select-Object ProcessId,ParentProcessId | Format-Table
        throw 'Installed editor round-trip failed'
    }
    & cargo run --release --manifest-path core/Cargo.toml -- verify $proof
    if ($LASTEXITCODE -ne 0) { throw 'Saved ELPX integrity check failed' }
    Write-Host 'Installer, editor round trip and native ZIP integrity check passed.'
} finally {
    if ($null -ne $proc -and -not $proc.HasExited) { Stop-Process -Id $proc.Id -Force }
    foreach ($item in $created) {
        Remove-ItemProperty -LiteralPath $item.Key -Name $item.Name -ErrorAction SilentlyContinue
    }
    if (Test-Path -LiteralPath $profile) { Remove-Item -LiteralPath $profile -Recurse -Force -ErrorAction SilentlyContinue }
}
