# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Exercise both installers against the native package on their respective hosts.
#requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Archive)

$ErrorActionPreference = 'Stop'
$Archive = (Resolve-Path -LiteralPath $Archive).Path
$repo = Split-Path $PSScriptRoot
$trial = Join-Path ([IO.Path]::GetTempPath()) "okhema install $([guid]::NewGuid())"
$bin = Join-Path $trial 'bin with spaces'
$exe = Join-Path $bin $(if ($IsWindows) { 'okhema.exe' } else { 'okhema' })
$previous = $env:OKHEMA_INSTALL_DIR, $env:OKHEMA_ARCHIVE

function Test-InstallerResult([string]$ExpectedError) {
    $PSNativeCommandUseErrorActionPreference = $false
    $result = if ($IsWindows) { pwsh -NoProfile -File "$repo/install.ps1" 2>&1 }
              else { sh "$repo/install.sh" 2>&1 }
    if ($ExpectedError) {
        if (!$LASTEXITCODE -or ($result | Out-String) -notmatch $ExpectedError) {
            throw "Expected '$ExpectedError'. Got $result"
        }
    } elseif ($LASTEXITCODE) { throw "Installation failed. $result" }
}

[void][IO.Directory]::CreateDirectory($trial)
Push-Location $trial
try {
    $env:OKHEMA_INSTALL_DIR = $bin
    $env:OKHEMA_ARCHIVE = Join-Path $trial 'bad archive'
    Set-Content -LiteralPath $env:OKHEMA_ARCHIVE -Value 'partial download'
    Test-InstallerResult 'Archive checksum mismatch'
    if (Test-Path -LiteralPath $exe) { throw 'Bad archive installed' }

    $env:OKHEMA_INSTALL_DIR = Join-Path $trial 'occupied'
    [void][IO.Directory]::CreateDirectory($env:OKHEMA_INSTALL_DIR)
    $old = Join-Path $env:OKHEMA_INSTALL_DIR (Split-Path $exe -Leaf)
    [IO.File]::WriteAllText($old, 'keep')
    Test-InstallerResult 'Keeping the existing'
    if ([IO.File]::ReadAllText($old) -ne 'keep') { throw 'Existing file changed' }

    $env:OKHEMA_INSTALL_DIR = $bin
    $env:OKHEMA_ARCHIVE = $Archive
    Test-InstallerResult
    $hash = (Get-FileHash -LiteralPath $exe).Hash
    $timestamp = (Get-Item -LiteralPath $exe).LastWriteTimeUtc
    $env:OKHEMA_ARCHIVE = Join-Path $trial 'missing'
    Test-InstallerResult
    if ((Get-FileHash -LiteralPath $exe).Hash -ne $hash -or
        (Get-Item -LiteralPath $exe).LastWriteTimeUtc -ne $timestamp) { throw 'Repeat install replaced the binary' }

    $release = & $exe release | Out-String
    if ($LASTEXITCODE -or $release -notmatch $hash) { throw 'Installed build identity mismatch' }
    & $exe trial swarm art | Out-Null
    if ($LASTEXITCODE -or (Test-Path art)) { throw 'Demo preview failed or made changes' }
    & $exe trial swarm art --apply
    if ($LASTEXITCODE -or !(Get-Item art/studio/Projects/orbit/relic.svg).Length) { throw 'Demo failed' }

    Write-Host "Verified checksum refusal, install, repeat, release, demo and collision in $trial"
} finally {
    Pop-Location
    $env:OKHEMA_INSTALL_DIR, $env:OKHEMA_ARCHIVE = $previous
}
