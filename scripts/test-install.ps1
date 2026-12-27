# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Exercise both installers against the native package on their respective hosts.
#requires -Version 7.2
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Archive, [string]$PreviousArchive)

$ErrorActionPreference = 'Stop'
$Archive = (Resolve-Path -LiteralPath $Archive).Path
if ($PreviousArchive) { $PreviousArchive = (Resolve-Path -LiteralPath $PreviousArchive).Path }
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
    } elseif ($LASTEXITCODE) { throw "Installation failed. $result" } else {
        # A custom location must work without changing PATH.
        $command = if ($IsWindows) { "& '$exe'" } else { "'$exe'" }
        foreach ($step in 'trial swarm okhema-demo', 'trial swarm okhema-demo --apply',
                          '-C okhema-demo/studio work show lens', 'guide') {
            if ($result -cnotcontains "$command $step") {
                throw "Missing next step for $command $step. Got $result"
            }
        }
    }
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
    & $exe trial swarm okhema-demo | Out-Null
    if ($LASTEXITCODE -or (Test-Path okhema-demo)) { throw 'Demo preview failed or made changes' }
    & $exe trial swarm okhema-demo --apply
    if ($LASTEXITCODE -or !(Get-Item okhema-demo/studio/Projects/orbit/relic.svg).Length) { throw 'Demo failed' }
    & "$PSScriptRoot/test-first-run.ps1" -Executable $exe

    & $exe init MyWorkspace --preview | Out-Null
    if ($LASTEXITCODE -or (Test-Path MyWorkspace)) { throw 'Workspace preview failed or made changes' }
    & $exe init MyWorkspace --apply | Out-Null
    if ($LASTEXITCODE -or !(Test-Path MyWorkspace/START_HERE.md)) { throw 'Workspace setup failed' }
    $health = & $exe -C MyWorkspace doctor | Out-String
    if ($LASTEXITCODE -or $health -notmatch 'Ready') { throw 'New workspace is not ready' }

    $project = 'My Project'
    $source = Join-Path $project 'README.md'
    [void][IO.Directory]::CreateDirectory((Join-Path $trial $project))
    Set-Content -LiteralPath $source -Value '# Project notes'
    $sourceHash = (Get-FileHash -LiteralPath $source).Hash
    & $exe -C MyWorkspace adopt $project me | Out-Null
    if ($LASTEXITCODE -or (Test-Path 'MyWorkspace/Projects/My Project.md')) { throw 'Adoption preview failed' }
    & $exe -C MyWorkspace adopt $project me --apply | Out-Null
    if ($LASTEXITCODE) { throw 'Adoption failed' }
    $brief = & $exe -C MyWorkspace brief | Out-String
    if ($LASTEXITCODE -or $brief -notmatch 'My Project' -or !(Test-Path 'MyWorkspace/Projects/My Project.md')) {
        throw 'Project missing from the new workspace'
    }
    if (@(Get-ChildItem -LiteralPath $project -Force).Count -ne 1 -or
        (Get-FileHash -LiteralPath $source).Hash -ne $sourceHash) { throw 'Source project changed' }

    if ($env:GITHUB_ACTIONS -eq 'true' -and !$PreviousArchive) {
        $previousName = (Split-Path $Archive -Leaf).Replace('okhema-0.5.0-alpha.11-', 'okhema-0.5.0-alpha.10-')
        if ($previousName -notmatch '^okhema-0\.5\.0-alpha\.10-[a-z0-9_.-]+$') { throw 'Unexpected archive name' }
        $PreviousArchive = Join-Path $trial $previousName
        Invoke-WebRequest "https://github.com/skigsy/Okhema/releases/download/v0.5.0-alpha.10/$previousName" -OutFile $PreviousArchive
    }
    if ($PreviousArchive) {
        & "$PSScriptRoot/test-upgrade.ps1" -Candidate $exe -PreviousArchive $PreviousArchive
    }
    Write-Host "Verified checksum refusal, install, repeat, release, demo, workspace, project and collision in $trial"
} finally {
    Pop-Location
    $env:OKHEMA_INSTALL_DIR, $env:OKHEMA_ARCHIVE = $previous
}
