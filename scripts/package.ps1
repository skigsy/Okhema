# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Build from a clean, pinned checkout. Keep the candidate outside the source tree.
#requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Output)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$dest = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
Push-Location (Split-Path $PSScriptRoot)
try {
    if (Test-Path -LiteralPath $dest) { throw 'Choose a new output directory.' }
    function Assert-Source {
        if ((git rev-parse HEAD) -ne $revision -or (git status --porcelain --untracked-files=all)) {
            throw 'Build requires the same clean revision throughout.'
        }
    }
    $revision = git rev-parse HEAD
    Assert-Source
    $triple = ((rustc -vV | Where-Object { $_ -like 'host: *' }) -split ' ')[1]
    if (!$triple -or $env:CARGO_BUILD_TARGET) { throw 'Build on the native host without a target override.' }
    $copyright = Join-Path (rustc --print sysroot) 'share/doc/rust/COPYRIGHT-library.html'
    if (!(Test-Path -LiteralPath $copyright)) { throw 'The rust-docs component is required for the standard library notices.' }
    & "$PSScriptRoot/release.ps1"
    if ($LASTEXITCODE -ne 0) { throw "Release validation failed with exit $LASTEXITCODE" }
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $target = $metadata.target_directory
    $name = if ($IsWindows) { 'okhema.exe' } else { 'okhema' }
    $exe = Join-Path $target "release/$name"
    $version = $metadata.packages |
        Where-Object name -eq okhema | Select-Object -ExpandProperty version
    $stem = "okhema-$version-$triple"
    $work = New-Item -ItemType Directory -Path "$dest/stage"
    Copy-Item -LiteralPath $exe,$copyright,'LICENSE','THIRD-PARTY-NOTICES.txt','RELEASES.md','UPDATE.md','docs/packages.md' -Destination $work
    $guides = New-Item -ItemType Directory -Path "$work/docs"
    Copy-Item -LiteralPath 'docs/layout.md','docs/host.md' -Destination $guides
    $signature = if ($IsWindows) { (Get-AuthenticodeSignature $exe).Status.ToString() } else { 'Publisher signature not supplied' }
    [ordered]@{
        version = $version
        commit = $revision
        host = $triple
        compiler = rustc --version
        sha256 = (Get-FileHash $exe).Hash.ToLowerInvariant()
        signing = $signature
    } | ConvertTo-Json | Set-Content "$work/build.json" -Encoding utf8NoBOM
    & $exe release | Set-Content "$work/release.txt" -Encoding utf8NoBOM
    # Keep media and the source tree out of the executable download.
    "https://github.com/skigsy/Okhema/archive/$revision.zip" |
        Set-Content -LiteralPath "$work/SOURCE.txt" -Encoding ascii
    Assert-Source
    if ($IsWindows) {
        $archive = Join-Path $dest "$stem.zip"
        Compress-Archive -Path "$work/*" -DestinationPath $archive
    } else {
        $archive = Join-Path $dest "$stem.tar.gz"
        tar -czf $archive -C $work .
    }
    $hash = (Get-FileHash -LiteralPath $archive).Hash.ToLowerInvariant()
    "$hash  $(Split-Path $archive -Leaf)" | Set-Content "$archive.sha256" -Encoding ascii
    & "$PSScriptRoot/test-package.ps1" -Archive $archive -Sha256 $hash -Commit $revision -CheckClients
    Assert-Source
    if ((Get-FileHash -LiteralPath $archive).Hash -ne $hash) { throw 'Archive changed during package checks.' }
    Write-Host "Verified $archive ($hash)"
} finally { Pop-Location }
