# SPDX-License-Identifier: AGPL-3.0-or-later
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$commit = '037791672013ce73d592351c8ed9197dc4113ec4'
$repo = Join-Path $PSScriptRoot 'upstream'
function Run($program, [string[]]$arguments) {
    & $program @arguments
    if ($LASTEXITCODE -ne 0) { throw "$program failed: $LASTEXITCODE" }
}
foreach ($cmd in @('git','bun','python')) { if (-not (Get-Command $cmd -ErrorAction SilentlyContinue)) { throw "Instala $cmd antes de continuar." } }
if (-not (Test-Path $repo)) {
    Run git @('init', $repo)
    Run git @('-C', $repo, 'remote', 'add', 'origin', 'https://github.com/exelearning/exelearning.git')
    Run git @('-C', $repo, 'fetch', '--depth=1', 'origin', $commit)
    Run git @('-C', $repo, 'checkout', '--detach', $commit)
} else {
    $head = & git -C $repo rev-parse HEAD
    if ($LASTEXITCODE -ne 0 -or $head -ne $commit) { throw 'La carpeta upstream existente no coincide con la revision fijada.' }
    $dirty = & git -C $repo status --porcelain --untracked-files=no
    if ($LASTEXITCODE -ne 0 -or $dirty) { throw 'Hay cambios locales en upstream. No se sobrescribiran.' }
}
Push-Location $repo
try {
    Run bun @('install','--frozen-lockfile')
    Run bun @('run','build:static')
} finally { Pop-Location }
$dist = Join-Path $repo 'dist/static'
if (-not (Test-Path (Join-Path $dist 'index.html'))) { throw 'No se genero dist/static/index.html.' }
$stage = Join-Path $PSScriptRoot ('.web-stage-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory $stage | Out-Null
try {
    Copy-Item (Join-Path $dist '*') $stage -Recurse -Force
    if (-not (Test-Path (Join-Path $stage 'app/app.bundle.js'))) { throw 'Falta el bundle principal del editor.' }
    Copy-Item (Join-Path $repo 'LICENSE') (Join-Path $stage 'LICENSE-upstream.txt')
    Copy-Item (Join-Path $repo 'THIRD-PARTY-NOTICES.md') $stage
    Copy-Item (Join-Path $PSScriptRoot 'LICENSE-NOTICE.md') $stage
    Set-Content -Path (Join-Path $stage '.upstream-revision') -Value $commit -Encoding ascii
    $web = Join-Path $PSScriptRoot 'web'
    $old = Join-Path $PSScriptRoot ('.web-old-' + [guid]::NewGuid().ToString('N'))
    if (Test-Path $web) { Move-Item -LiteralPath $web -Destination $old }
    try { Move-Item -LiteralPath $stage -Destination $web }
    catch { if (Test-Path $old) { Move-Item -LiteralPath $old -Destination $web }; throw }
    if (Test-Path $old) { Remove-Item -LiteralPath $old -Recurse -Force }
} finally { if (Test-Path $stage) { Remove-Item -LiteralPath $stage -Recurse -Force } }
Run python @('tools/make_icon.py')
Write-Host 'Editor estatico preparado. Ejecuta .\build.ps1.'
