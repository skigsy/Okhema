# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run only in a disposable test directory immediately after the offline demo.
#requires -Version 7.2
param([Parameter(Mandatory)][string]$Executable)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$studio = 'okhema-demo/studio'
$manifest = Join-Path $PSScriptRoot '../Cargo.toml'
$version = (Select-String -LiteralPath $manifest -Pattern '^version = "([^"]+)"$').Matches.Groups[1].Value
if (!$version -or (& $Executable --version) -cne "okhema $version") { throw 'Unexpected installed version' }
$start = & $Executable | Out-String
if (!$start.Contains('okhema trial swarm okhema-demo-2') -or (Test-Path 'okhema-demo-2')) {
    throw 'Expected a fresh demo suggestion without creating another folder'
}
$handoff = & $Executable -C $studio work show lens | Out-String
if (!$handoff.Contains('History') -or !$handoff.Contains('transfer') -or !$handoff.Contains('Verified the saved iris')) {
    throw 'Missing handoff history or verification'
}
& $Executable -C $studio work claim proof one Projects/proof --brief 'Review the drawing' | Out-Null
$status = & $Executable -C $studio work status | Out-String
$brief = & $Executable -C $studio brief | Out-String
foreach ($text in $status, $brief) {
    if ($text -notmatch 'Open work · 1' -or ([regex]::Matches($text, 'proof · one · active')).Count -ne 1 -or
        $text.Contains('blocked by []')) { throw 'Expected one open job and no empty blockers' }
}
if (!$brief.Contains('Recent handoffs') -or !$brief.Contains('lens · four · done')) {
    throw 'Expected the completed handoff after open work'
}
Write-Host "Verified Okhema $version, welcome, work status, brief and handoff history"
