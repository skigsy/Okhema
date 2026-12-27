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

$limits = 'Draft only. Hold printing.'
$note = "Corrected the count to eight. Paper labels smeared. Use wax pencil.`nSaved ``copperleaf-sample.md``.`n## Next`nCopper Leaf printing is on hold until the proof is signed."
$file = Join-Path $studio 'Handoffs/proof.md'
& $Executable -C $studio memory enable studio proof --limits $limits | Out-Null
& $Executable -C $studio work check proof one Projects/proof | Out-Null
Set-Content -LiteralPath $file -Value $note -Encoding utf8NoBOM -NoNewline
& $Executable -C $studio work checkpoint proof one 'Checked the count and hold' | Out-Null
$named = & $Executable -C $studio memory read studio
$scoped = & $Executable -C $studio memory pickup Projects/proof
if ($scoped -cne $named) { throw 'Scope pickup differs from the selected handoff' }
$ikhnos = & $Executable -C $studio ikhnos pickup Projects/proof
if ($ikhnos -cne $scoped) { throw 'Ikhnos changed the approved Memory selection' }
$learning = & $Executable -C $studio ikhnos learning status Projects/proof | ConvertFrom-Json
if ($learning.state -cne 'disabled' -or $learning.action_authorized -ne $false) { throw 'Unexpected learning enrollment' }
$read = $scoped | ConvertFrom-Json
if ($read.job -cne 'proof' -or $read.handoff -cne $note -or $read.limits -cne $limits -or
    $read.sha256 -ne (Get-FileHash $file).Hash -or !$read.receipt -or
    $read.action_authorized -isnot [bool] -or $read.action_authorized) { throw 'Memory readback failed' }
$topic = & $Executable -C $studio memory pickup Projects/proof --topic "printing proof" | ConvertFrom-Json
if ($topic.check.source -cne $read.source -or $topic.check.sha256 -cne $read.sha256 -or
    $topic.check.line -ne 4 -or $topic.check.reason -cne 'restriction' -or
    $topic.receipt -cne $read.receipt -or $topic.action_authorized -ne $false) { throw 'Printing hold missing' }
Write-Host "Verified topic pickup against the original printing hold."
$pair = & $Executable -C $studio memory pickup Projects/proof --topic "waterproof labels" --alternate "paper labels" | ConvertFrom-Json
$lead = $pair.search.leads[0]
if ($pair.search.state -cne 'review' -or $pair.search.leads.Count -ne 1 -or
    $lead.assisted -ne $true -or $lead.review_required -ne $true -or $lead.line -ne 1 -or
    $lead.source -cne $read.source -or $lead.sha256 -cne $read.sha256 -or
    $lead.restriction.line -ne 4 -or $lead.restriction.source -cne $read.source -or
    $lead.restriction.sha256 -cne $read.sha256 -or $pair.receipt -cne $read.receipt -or
    $pair.action_authorized -ne $false) { throw 'Alternate pickup lost the original or print hold' }
Write-Host "Verified alternate pickup and separate printing hold."
$brand = & $Executable -C $studio memory pickup Projects/proof --topic "CopperLeaf sample" --alternate "CopperLeaf draft" | ConvertFrom-Json
$ref = $brand.search.leads[0]
if ($brand.search.leads.Count -ne 1 -or $ref.line -ne 2 -or $ref.assisted -ne $false -or
    $ref.source -cne $read.source -or $ref.sha256 -cne $read.sha256 -or
    $ref.restriction.line -ne 4 -or $ref.restriction.sha256 -cne $read.sha256 -or
    $brand.receipt -cne $read.receipt -or $brand.action_authorized -ne $false) {
    throw 'Compound filename or independent hold missing'
}
$spaced = & $Executable -C $studio memory pickup Projects/proof --topic "CopperLeaf printing" | ConvertFrom-Json
if ($spaced.check.line -ne 4 -or $spaced.check.reason -cne 'restriction' -or
    $spaced.action_authorized -ne $false) { throw 'Spaced restriction missing' }
Write-Host "Verified compound filename and spaced restriction."
& $Executable -C $studio memory off studio | Out-Null
$paused = & $Executable -C $studio memory status studio | ConvertFrom-Json
if ($paused.enabled -isnot [bool] -or $paused.enabled -or $paused.job) { throw 'Memory pause failed' }
Write-Host "Verified Project Memory from a fresh process and paused recall. Scope pickup matched the named read."
