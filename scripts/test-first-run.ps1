# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run only in a disposable test directory immediately after the offline demo.
#requires -Version 7.2
param([Parameter(Mandatory)][string]$Executable, [switch]$RequireRecall)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$studio = 'okhema-demo/studio'
$manifest = Join-Path $PSScriptRoot '../Cargo.toml'
$version = (Select-String -LiteralPath $manifest -Pattern '^version = "([^"]+)"$').Matches.Groups[1].Value
$actual = & $Executable --version
$published = !$RequireRecall -and $actual -ceq 'okhema 1.6.0'
$pickupCommand = 'recall'
$badgeTrial = 'badges'
if ($published) {
    # The pinned installer can lag the source. Verify its exact binary before
    # selecting the release's spellings for the same two behavioral tests.
    $installer = if ($IsWindows) { '../install.ps1' } else { '../install.sh' }
    $pins = Get-Content -LiteralPath (Join-Path $PSScriptRoot $installer) -Raw
    $installedHash = (Get-FileHash -LiteralPath $Executable).Hash.ToLowerInvariant()
    if ($pins -notmatch "version\s*=\s*'1\.6\.0'" -or
        $pins -notmatch "(?:exeSha\s*=\s*'|exe_sha=)$installedHash") { throw 'Unrecognized public build' }
    $version = '1.6.0'
    if ((& $Executable --help | Out-String) -notmatch '(?m)^\s*([a-z]+)\s+Pick up verified work') { throw 'Missing pickup command' }
    $pickupCommand = $Matches[1]
    if ((& $Executable trial --help | Out-String) -notmatch '(?m)^\s*([a-z]+)\s+Recall a corrected count') { throw 'Missing badge trial' }
    $badgeTrial = $Matches[1]
} elseif (!$version -or $actual -cne "okhema $version") {
    throw 'Unexpected installed version'
}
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
$recall = & $Executable -C $studio $pickupCommand pickup Projects/proof
if ($recall -cne $scoped) { throw 'Recall changed the approved Memory selection' }
$learning = & $Executable -C $studio $pickupCommand learning status Projects/proof | ConvertFrom-Json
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

# Test the installed CLI in a new directory. No encoder or outside evidence is needed.
$desk = 'badge-demo'
$scope = 'Projects/studio'
& $Executable trial $badgeTrial $desk | Out-Null
if (Test-Path -LiteralPath $desk) { throw 'Memory preview wrote a workspace' }
& $Executable trial $badgeTrial $desk --apply | Out-Null
if (!$published) {
    $examples = Join-Path $PSScriptRoot '../examples'
    & $Executable trial memory memory-demo --apply | Out-Null
    foreach ($trial in @(@($desk, 'recall.html'), @('memory-demo', 'orbit.html'))) {
        $folder, $source = $trial
        if ((Test-Path "$folder/Orbit.html") -or
            (Get-FileHash "$folder/Memory.html").Hash -cne (Get-FileHash "$examples/$source").Hash) {
            throw 'The installed graph differs from the reviewed offline example'
        }
    }
    & "$PSScriptRoot/memory-map.ps1" -Binary $Executable -Check
    Write-Host 'Verified the badge, handoff and cross-project graphs.'
}
$basic = & $Executable -C $desk memory pickup $scope
$proof = $basic | ConvertFrom-Json
$pick = & $Executable -C $desk $pickupCommand pickup $scope | ConvertFrom-Json
$source = "$desk/Handoffs/proof.md"
if ($proof.sha256 -ne (Get-FileHash -LiteralPath $source).Hash -or
    $proof.limits -cne 'Draft only. Wait for signed proof before printing.' -or
    $proof.action_authorized -ne $false -or !$proof.receipt -or $pick.receipt -cne $proof.receipt -or
    $pick.limits -cne $proof.limits -or $pick.action_authorized -ne $false -or
    $pick.learning.method -cne 'exact_coverage' -or $pick.learning.outcome -cne 'mismatch' -or
    ($pick.learning.duplicate -join ',') -cne '7' -or ($pick.learning.missing -join ',') -cne '8' -or
    $pick.learning.sources.Count -ne 3 -or $pick.learning.action_authorized -ne $false) {
    throw 'Memory lost the draft evidence, duplicate IDs or the signature requirement'
}
# Omit the encoder even if its path was set in the calling environment.
$python = $env:OKHEMA_MEMORY_PYTHON
try {
    $env:OKHEMA_MEMORY_PYTHON = $null
    $fallback = & $Executable -C $desk $pickupCommand pickup $scope --advanced --topic 'Which marker lasted through a soaking?' | ConvertFrom-Json
} finally {
    $env:OKHEMA_MEMORY_PYTHON = $python
}
if ($fallback.advanced.state -cne 'unavailable' -or $fallback.advanced.lead -or
    $fallback.handoff -cne $proof.handoff -or $fallback.receipt -cne $proof.receipt -or
    $fallback.limits -cne $proof.limits -or $fallback.action_authorized -ne $false -or
    $fallback.learning.outcome -cne 'mismatch') { throw 'Missing encoder changed the verified pickup' }
$noon = "$desk/Handoffs/done/noon.md"
$original = (Get-FileHash -LiteralPath $noon).Hash
$withdrawn = & $Executable -C $desk $pickupCommand learning withdraw $scope noon | ConvertFrom-Json
if ($withdrawn.state -cne 'collecting' -or $withdrawn.sources.Count -ne 2 -or
    $withdrawn.sources.job -contains 'noon' -or (Get-FileHash -LiteralPath $noon).Hash -ne $original -or
    (& $Executable -C $desk $pickupCommand pickup $scope) -cne $basic) {
    throw 'Withdrawal must remove the learned check and preserve the original pickup'
}
Write-Host 'Verified Memory duplicate 7, missing 8, independent print hold, offline fallback and withdrawal.'
