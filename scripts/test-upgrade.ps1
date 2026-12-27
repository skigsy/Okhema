# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Use only from test-install.ps1 with a disposable native package.
#requires -Version 7.2
param([Parameter(Mandatory)][string]$Candidate, [Parameter(Mandatory)][string]$PreviousArchive)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

# Pinned published alpha.8 packages. Never apply a plan to a caller-supplied workspace.
$known = @{
    'aarch64-apple-darwin.tar.gz' = '9f175f1e29e12374dc1b9663fbde61b2e60045de12639f4390ce950c7ac0fdfd'
    'aarch64-unknown-linux-gnu.tar.gz' = 'aa7703f6a22e15fdc630da1067a52aab667a5a642af283dce15e060f01509a01'
    'x86_64-apple-darwin.tar.gz' = '952cdc7fb608f12de3a474d23487eb84d22b566ae4dd9393f07976db9cfeecda'
    'x86_64-pc-windows-msvc.zip' = '30800f6a69e57aeb27252bf14c54d2c7fc5dbc0e9a00f8bbe17fb307c27465fd'
    'x86_64-unknown-linux-gnu.tar.gz' = 'e9e80d1370c52abf75b4770bf359ee8c46bbb7ae62bdf49ed40407f5bab37f5d'
}
$target = (Split-Path $PreviousArchive -Leaf) -replace '^okhema-0\.5\.0-alpha\.8-', ''
if ((Get-FileHash -LiteralPath $PreviousArchive).Hash -ne $known[$target]) { throw 'Previous package mismatch' }
# Keep SQLite backup paths short even when the installer itself is testing a nested path.
$folder = Join-Path ([IO.Path]::GetTempPath()) "up-$([IO.Path]::GetRandomFileName())"
$trial = (New-Item -ItemType Directory -Path $folder).FullName
if ($IsWindows) { Expand-Archive -LiteralPath $PreviousArchive -DestinationPath $trial }
else { tar -xf $PreviousArchive -C $trial }
$suffix = if ($IsWindows) { '.exe' } else { '' }
$old = "$trial/okhema$suffix"
$original = (Get-FileHash $old).Hash
$current = (Get-FileHash $Candidate).Hash
& $old trial swarm "$trial/demo" --apply | Out-Null
$root = "$trial/demo/studio"
$binary = ".okhema/bin/okhema$suffix"
$previous = ".okhema/bin/okhema-previous$suffix"
$build = '.okhema/build.json'
$lens = 'Handoffs/done/lens.md'
$art = 'Projects/orbit/relic.svg'
$include = @('--include', $lens, '--include', $art)
$history = & $old -C $root handoff-read lens | Out-String
$proof = (Get-FileHash "$root/$art").Hash
$review = & $Candidate -C $root update-plan @include | ConvertFrom-Json -AsHashtable
$plan = $review.plan
if ($plan.blockers.Count -or $plan.migrations.Count -or $plan.schema -ne 13 -or
    $plan.installed.sha256 -ne $original -or $plan.candidate.sha256 -ne $current -or
    $plan.changes[$binary].write.sha256 -ne $current -or $plan.changes[$previous].write.sha256 -ne $original -or
    !$plan.changes[$build].write.sha256 -or $plan.changes.Count -ne 3) { throw 'Unexpected upgrade plan' }
$hash = $review.sha256
$receipt = & $Candidate -C $root upgrade --plan $hash @include | Out-String
$backup = "$root/.okhema/backups/$hash"
if ((Get-FileHash "$backup/plan.json").Hash -ne $hash -or
    !$receipt.ToLowerInvariant().Contains((Get-FileHash "$backup/applied.json").Hash.ToLowerInvariant())) {
    throw 'Upgrade receipt mismatch'
}
foreach ($file in $plan.changes.Keys) {
    if ((Get-FileHash "$root/$file").Hash -ne $plan.changes[$file].write.sha256) { throw "Wrong output $file" }
}
function Test-Transfer([string]$Expected) {
    if ((Get-FileHash "$root/$binary").Hash -ne $Expected -or
        (Get-FileHash "$root/$art").Hash -ne $proof -or
        (& "$root/$binary" -C $root handoff-read lens | Out-String) -cne $history -or
        (& "$root/$binary" -C $root doctor | Out-String) -notmatch 'Ready') { throw 'Transfer mismatch' }
}
Test-Transfer $current
# Exercise Memory on an isolated copy, keeping the rollback inputs unchanged.
$copyRoot = "$trial/continuation"
Copy-Item -LiteralPath $root -Destination $copyRoot -Recurse -Force
$upgraded = "$copyRoot/$binary"
& $upgraded -C $copyRoot work claim check reviewer Projects/proof --brief 'Review the proof' | Out-Null
& $upgraded -C $copyRoot memory enable studio check --limits 'No printing' | Out-Null
& $upgraded -C $copyRoot work check check reviewer Projects/proof | Out-Null
Set-Content "$copyRoot/Handoffs/check.md" 'Use wax pencil.' -NoNewline
& $upgraded -C $copyRoot work checkpoint check reviewer 'Material verified' | Out-Null
$read = & $upgraded -C $copyRoot memory pickup Projects/proof | ConvertFrom-Json
if ($read.handoff -cne 'Use wax pencil.' -or $read.limits -cne 'No printing') { throw 'Upgraded recall failed' }
# The rehearsal has no live writers and no migrations. Restore the two replaced files.
foreach ($file in $binary, $build) {
    $copy = "$backup/original/$file"
    if ((Get-FileHash $copy).Hash -ne $plan.inputs[$file].sha256) { throw "Backup mismatch $file" }
    Copy-Item -LiteralPath $copy -Destination "$root/$file" -Force
    if ((Get-FileHash "$root/$file").Hash -ne $plan.inputs[$file].sha256) { throw "Restore mismatch $file" }
}
$park = Join-Path $trial "parked$suffix"
if ((Resolve-Path -LiteralPath "$root/$previous").Path -cne [IO.Path]::GetFullPath("$root/$previous") -or
    (Test-Path -LiteralPath $park)) { throw 'Unexpected rollback path' }
Move-Item -LiteralPath "$root/$previous" -Destination $park
Test-Transfer $original
$restored = (& $old -C $root update-plan @include | ConvertFrom-Json -AsHashtable).plan
# The previous-executable slot is observed only when a swap is proposed.
if ($restored.blockers.Count -or $restored.changes.Count -or (Test-Path "$root/$previous") -or
    $null -ne $plan.inputs[$previous]) { throw 'Unexpected restored plan' }
foreach ($path in ($plan.inputs.Keys + $restored.inputs.Keys | Sort-Object -Unique)) {
    if ($path -ceq $previous) { continue }
    $before = $plan.inputs[$path]
    $after = $restored.inputs[$path]
    if (!$plan.inputs.Contains($path) -or !$restored.inputs.Contains($path) -or
        $before.sha256 -cne $after.sha256 -or $before.access_sha256 -cne $after.access_sha256 -or
        $before.readonly -ne $after.readonly) { throw "Rollback mismatch for $path" }
}
Write-Host "Verified alpha.8 upgrade and rollback with original handoff and artwork. Plan $hash"
