# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run only against a trusted candidate. Build hosts add -CheckClients for the
# Rust and Python suites. The standalone recovery check needs no build tools.
#requires -Version 7.2
[CmdletBinding()]
param(
    [Parameter(Mandatory)][string]$Archive,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{64}$')][string]$Sha256,
    [Parameter(Mandatory)][ValidatePattern('^[a-fA-F0-9]{40}$')][string]$Commit,
    [switch]$CheckClients
)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if ((Get-FileHash -LiteralPath $Archive).Hash -ne $Sha256) { throw 'Archive digest mismatch' }
$Archive = (Resolve-Path -LiteralPath $Archive).Path
$trial = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "okhema-$([guid]::NewGuid())")
Write-Host "Disposable test retained in $trial"
Push-Location $trial
try {
    if ($IsWindows) { Expand-Archive -LiteralPath $Archive -DestinationPath package }
    else {
        New-Item -ItemType Directory package | Out-Null
        tar -xzf $Archive -C package
    }
    $name = if ($IsWindows) { 'okhema.exe' } else { 'okhema' }
    $exe = Join-Path $trial "package/$name"
    $build = Get-Content package/build.json -Raw | ConvertFrom-Json
    foreach ($f in 'SOURCE.txt','release.txt','LICENSE','THIRD-PARTY-NOTICES.txt','COPYRIGHT-library.html','UPDATE.md','RELEASES.md','packages.md','docs/layout.md','docs/host.md') {
        if (!(Get-Item -LiteralPath "package/$f").Length) { throw "Missing $f" }
    }
    if ((Get-Content package/SOURCE.txt -Raw).Trim() -cne "https://github.com/skigsy/Okhema/archive/$Commit.zip") {
        throw 'Unexpected source revision'
    }
    if ($build.commit -ne $Commit -or (Get-FileHash $exe).Hash -ne $build.sha256) { throw 'Candidate identity mismatch' }
    if ((& $exe release | Out-String) -notmatch $build.sha256) { throw 'Runtime digest mismatch' }
    if ($CheckClients) {
        # Both independent clients must use this archive, including on a host
        # with a different copy of okhema already installed.
        $previous = $env:OKHEMA_TEST_BINARY
        Push-Location (Split-Path $PSScriptRoot)
        try {
            $env:OKHEMA_TEST_BINARY = $exe
            cargo test --locked --release --test selected_context
            if ($LASTEXITCODE) { throw 'Packaged context checks failed.' }
            $python = if ($IsWindows) { 'python' } else { 'python3' }
            & $python -X utf8 "$PSScriptRoot/test-clients.py" $exe
            if ($LASTEXITCODE) { throw 'Packaged client checks failed.' }
        } finally {
            $env:OKHEMA_TEST_BINARY = $previous
            Pop-Location
        }
        if ((Get-FileHash -LiteralPath $exe).Hash -ne $build.sha256) { throw 'Client checks changed the executable.' }
    }
    # Exercise the extracted binary on every native package host before upload.
    & $exe trial swarm okhema-demo --apply > demo.txt
    & "$PSScriptRoot/test-first-run.ps1" -Executable $exe -RequireRecall

    & $exe init Studio --preview > preview.txt
    if (Test-Path Studio) { throw 'Preview wrote the workspace' }
    & $exe init Studio --apply > apply.txt
    Set-Location Studio
    $local = Join-Path $PWD ".okhema/bin/$name"
    if ((Get-FileHash $local).Hash -ne $build.sha256) { throw 'Workspace binary mismatch' }
    & $local brief > ../brief.txt
    $path = 'Projects/checkout/total.ps1'
    $note = 'Memory/Handoffs/checkout.md'
    & $local work claim checkout first Projects/checkout --brief 'Round a cash payment' | Out-Null
    & $local work check checkout first $path | Out-Null
    New-Item -ItemType Directory Projects/checkout | Out-Null
    function Test-Totals {
        $cash = & "./$path" 1003 cash
        $card = & "./$path" 1003 card
        "cash=$cash card=$card"
    }
    $params = 'param([int]$cents, [string]$method)'
    $round = '[int]([Math]::Round($cents / 5) * 5)'
    $params,'$cents' | Set-Content $path
    $start = (Get-FileHash $path).Hash
    if ((Test-Totals) -ne 'cash=1003 card=1003') { throw 'Invalid baseline' }
    $params,$round | Set-Content $path
    $failed = Test-Totals
    if ($failed -ne 'cash=1005 card=1005') { throw 'Expected the shared fix to break card totals' }
    $params,'$cents' | Set-Content $path
    if ((Get-FileHash $path).Hash -ne $start) { throw 'Revert failed' }
    @"
# Checkout

Reverted shared rounding because it changed card payments.

## Verification

1003 cents before rounding. Observed $failed. Restored SHA-256 $start.

## Next

Check the payment method before rounding.
"@ | Set-Content $note
    & $local work checkpoint checkout first 'Reverted shared change' | Out-Null
    # All commands are synchronous. First writer has exited. Back up the closed workspace.
    Set-Location ..
    Copy-Item Studio backup -Recurse -Force
    Set-Location Studio
    $report = & $local work show checkout | Out-String
    if ($report -notmatch 'handoff current' -or !(Select-String -LiteralPath $note -SimpleMatch $failed)) {
        throw 'Second process did not recover the checkpoint'
    }
    & $local work transfer checkout first second 'First writer stopped' | Out-Null
    & $local work check checkout second $path | Out-Null
    $params,'if ($method -eq "cash") {',$round,'} else { $cents }' | Set-Content $path
    $result = Test-Totals
    if ($result -ne 'cash=1005 card=1003') { throw $result }
    & $local work done checkout second $result | Out-Null
    # Exercise the isolated copy directly. Windows may still hold the original executable open.
    Set-Location ../backup
    $local = Join-Path $PWD ".okhema/bin/$name"
    if ((Get-FileHash $local).Hash -ne $build.sha256) { throw 'Restored executable mismatch' }
    $restored = & $local work show checkout | Out-String
    if ($restored -notmatch 'handoff current' -or (Get-FileHash $path).Hash -ne $start -or
        !(Select-String -LiteralPath $note -SimpleMatch $failed)) { throw 'Isolated restore failed' }
    & $local work check checkout first $path | Out-Null
    Write-Host "Shared change $failed. After transfer $result. Closed checkpoint restored."
} finally { Pop-Location }
