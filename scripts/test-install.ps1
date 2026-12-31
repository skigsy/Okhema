# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Exercise both installers against the native package on their respective hosts.
#requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Archive,
    [string]$PreviousArchive,
    [ValidatePattern('^[0-9a-fA-F]{40}$')][string]$StageCommit,
    [ValidatePattern('^[0-9a-fA-F]{64}$')][string]$StageSha256
)
if ([bool]$StageCommit -ne [bool]$StageSha256) { throw 'Supply both the staged commit and trusted archive hash' }

$ErrorActionPreference = 'Stop'
$Archive = (Resolve-Path -LiteralPath $Archive).Path
if ($PreviousArchive) { $PreviousArchive = (Resolve-Path -LiteralPath $PreviousArchive).Path }
$repo = Split-Path $PSScriptRoot
$trial = Join-Path ([IO.Path]::GetTempPath()) "okhema install $([guid]::NewGuid())"
$bin = Join-Path $trial 'bin with spaces'
$exe = Join-Path $bin $(if ($IsWindows) { 'okhema.exe' } else { 'okhema' })
$previous = $env:OKHEMA_INSTALL_DIR, $env:OKHEMA_ARCHIVE

# Rehearse an unpublished package without changing the public installer pins.
# Both inputs must come from a trusted build of this exact revision.
function New-StagedInstaller([string]$Template) {
    if ((Get-FileHash -LiteralPath $Archive).Hash -ne $StageSha256) { throw 'Staged archive mismatch' }
    if ($IsWindows) {
        $zip = [IO.Compression.ZipFile]::OpenRead($Archive)
        try {
            $reader = [IO.StreamReader]::new($zip.GetEntry('build.json').Open())
            try { $build = $reader.ReadToEnd() | ConvertFrom-Json } finally { $reader.Dispose() }
        } finally { $zip.Dispose() }
    } else {
        $build = tar -xOzf $Archive ./build.json | ConvertFrom-Json
        if ($LASTEXITCODE) { throw 'Cannot read package identity' }
    }
    $manifest = Join-Path $repo 'Cargo.toml'
    $version = (Select-String -LiteralPath $manifest -Pattern '^version = "([^"]+)"$').Matches.Groups[1].Value
    if ($build.commit -ne $StageCommit -or $build.version -cne $version -or
        $build.sha256 -cnotmatch '^[0-9a-f]{64}$' -or $build.host -cnotmatch '^[a-z0-9_-]+$') {
        throw 'Staged package does not match the reviewed build'
    }
    $text = Get-Content -LiteralPath $Template -Raw
    $text = $text -creplace "(?m)(version\s*=\s*)'[^']+'", ('$1' + "'$version'")
    if ($IsWindows) {
        if ($build.host -cne 'x86_64-pc-windows-msvc') { throw 'Expected a Windows package' }
        $text = $text -creplace '(\$archiveSha = '')[a-f0-9]{64}', ('${1}' + $StageSha256.ToLowerInvariant())
        $text = $text -creplace '(\$exeSha = '')[a-f0-9]{64}', ('${1}' + $build.sha256)
    } else {
        $hostPattern = '(?m)^(\s*' + $build.host + '\)\s+archive_sha=)[a-f0-9]{64}(\s+exe_sha=)[a-f0-9]{64}'
        $text = $text -creplace $hostPattern, ('${1}' + $StageSha256.ToLowerInvariant() + '${2}' + $build.sha256)
    }
    if (!$text.Contains($StageSha256.ToLowerInvariant()) -or !$text.Contains($build.sha256)) {
        throw 'Installer has no matching host pins'
    }
    $file = Join-Path $trial (Split-Path $Template -Leaf)
    [IO.File]::WriteAllText($file, $text)
    $file
}

function Test-InstallerResult([string]$ExpectedError) {
    $PSNativeCommandUseErrorActionPreference = $false
    $result = if ($IsWindows) { pwsh -NoProfile -File $installer 2>&1 }
              else { sh $installer 2>&1 }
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
$installer = if ($IsWindows) { "$repo/install.ps1" } else { "$repo/install.sh" }
if ($StageCommit) { $installer = New-StagedInstaller $installer }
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
    $isCandidate = (& $exe --help | Out-String) -cmatch '(?m)^\s*recall\s+Pick up verified work'
    if ($LASTEXITCODE -or ($StageCommit -and !$isCandidate)) { throw 'Expected the Memory candidate' }
    & "$PSScriptRoot/test-first-run.ps1" -Executable $exe -RequireRecall:$isCandidate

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

    if ($isCandidate -and $env:GITHUB_ACTIONS -eq 'true' -and !$PreviousArchive) {
        $version = (& $exe --version) -creplace '^okhema ', ''
        $name = Split-Path $Archive -Leaf
        if (!$name.StartsWith("okhema-$version-")) { throw 'Unexpected candidate archive name' }
        $previousName = $name.Replace("okhema-$version-", 'okhema-1.0.0-')
        if ($previousName -cnotmatch '^okhema-1\.0\.0-[a-z0-9_.-]+$') { throw 'Unexpected archive name' }
        $PreviousArchive = Join-Path $trial $previousName
        Invoke-WebRequest "https://github.com/skigsy/Okhema/releases/download/v1.0.0/$previousName" -OutFile $PreviousArchive
    }
    if ($PreviousArchive) {
        & "$PSScriptRoot/test-upgrade.ps1" -Candidate $exe -PreviousArchive $PreviousArchive
    }
    $python = if ($IsWindows) { 'python' } else { 'python3' }
    & $python "$PSScriptRoot/test-clients.py" $exe
    if ($LASTEXITCODE) { throw 'Installed connector rehearsal failed' }
    Write-Host "Verified checksum refusal, install, repeat, release, connectors, demo, workspace, project and collision in $trial"
} finally {
    Pop-Location
    $env:OKHEMA_INSTALL_DIR, $env:OKHEMA_ARCHIVE = $previous
}
