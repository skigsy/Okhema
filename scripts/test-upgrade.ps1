# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Use only from test-install.ps1 with a disposable native package.
#requires -Version 7.2
param([Parameter(Mandatory)][string]$Candidate, [Parameter(Mandatory)][string]$PreviousArchive)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

# Pinned public alpha.11 packages. Run only in fresh temporary directories.
$known = @{
    'aarch64-apple-darwin.tar.gz' = 'd47de8bca907cb3b44cc99ef7481959588c1091b2caa7f1b024c6e642d36ddbd'
    'aarch64-unknown-linux-gnu.tar.gz' = '50a3493111e362dc18eb370154ad8b168542c401d625983e7b5e18efad714a9b'
    'x86_64-apple-darwin.tar.gz' = '60f2e6a585ed1b4e49ca9856fcd2b6644eba779bf7fded03d693d65ea8981602'
    'x86_64-pc-windows-msvc.zip' = '932f471af948298f8fd6493daded21b65655275cbeb0e4754bdb00db4f125917'
    'x86_64-unknown-linux-gnu.tar.gz' = '6ca59f95ec4751046089719163231e1170ee1d249754f1e1992b8118eaf05291'
}
$name = Split-Path $PreviousArchive -Leaf
if ($name -cnotmatch '^okhema-0\.5\.0-alpha\.11-(.+)$' -or
    (Get-FileHash -LiteralPath $PreviousArchive).Hash -ne $known[$Matches[1]]) { throw 'Previous package mismatch' }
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

# The old binary owns both selections. An update must not recreate them.
foreach ($assignment in @(
    @('print', 'Projects/proof', 'Signed proof required.', 'Eight confirmed. Hold printing until signed.'),
    @('ink', 'Projects/materials', 'No printing.', 'Paper labels smeared. Use wax pencil.')
)) {
    $job, $scope, $limits, $body = $assignment
    & $old -C $root work claim $job reviewer $scope --brief 'Check the proof' | Out-Null
    & $old -C $root memory enable $job $job --limits $limits | Out-Null
    & $old -C $root work check $job reviewer $scope | Out-Null
    Set-Content -LiteralPath "$root/Handoffs/$job.md" -Value $body -NoNewline
    & $old -C $root work checkpoint $job reviewer 'Verified the proof' | Out-Null
}
$pickup = @('pickup', 'Projects/proof', '--with', 'Projects/materials', '--topic', 'waterproof labels', '--alternate', 'paper labels')
$baseline = & $old -C $root memory @pickup
$first = $baseline | ConvertFrom-Json
if (!$first.receipt -or $first.related.Count -ne 1 -or !$first.related[0].receipt -or
    $first.limits -cne 'Signed proof required.' -or $first.related[0].limits -cne 'No printing.' -or
    $first.action_authorized -ne $false -or $first.related[0].action_authorized -ne $false) {
    throw 'Missing original selections or independent restrictions'
}
Add-Content -LiteralPath "$root/START_HERE.md" -Value '## Keep the custom proof checklist'
$custom = (Get-FileHash "$root/START_HERE.md").Hash
$prior = (& $old -C $root update-plan @include | ConvertFrom-Json -AsHashtable).plan
$files = @{}
foreach ($item in Get-ChildItem -LiteralPath $root -File -Recurse -Force) {
    $files[[IO.Path]::GetRelativePath($root, $item.FullName)] = (Get-FileHash -LiteralPath $item.FullName).Hash
}
$folders = Get-ChildItem -LiteralPath $root -Directory -Recurse -Force
$review = & $Candidate -C $root update-plan --instructions @include | ConvertFrom-Json -AsHashtable
$plan = $review.plan
$allowed = @($binary, $previous, $build, '.okhema/UPDATE.md', '.okhema/instructions.json', '.okhema/updates/START_HERE.md', 'SOUL.md')
if ($plan.blockers.Count -or $plan.migrations.Count -or $plan.schema -ne 13 -or
    $plan.installed.sha256 -ne $original -or $plan.candidate.sha256 -ne $current -or
    $plan.changes[$binary].write.sha256 -ne $current -or $plan.changes[$previous].write.sha256 -ne $original -or
    (Compare-Object $allowed @($plan.changes.Keys))) { throw 'Unexpected upgrade plan' }
$hash = $review.sha256
$receipt = & $Candidate -C $root upgrade --instructions --plan $hash @include | Out-String
$backup = "$root/.okhema/backups/$hash"
if ((Get-FileHash "$backup/plan.json").Hash -ne $hash -or
    !$receipt.ToLowerInvariant().Contains((Get-FileHash "$backup/applied.json").Hash.ToLowerInvariant())) {
    throw 'Upgrade receipt mismatch'
}
foreach ($file in $plan.changes.Keys) {
    if ((Get-FileHash "$root/$file").Hash -ne $plan.changes[$file].write.sha256) { throw "Wrong output $file" }
}
function Test-Transfer([string]$Workspace, [string]$Expected) {
    $local = "$Workspace/$binary"
    if ((Get-FileHash $local).Hash -ne $Expected -or
        (Get-FileHash "$Workspace/$art").Hash -ne $proof -or
        (Get-FileHash "$Workspace/START_HERE.md").Hash -ne $custom -or
        (& $local -C $Workspace handoff-read lens | Out-String) -cne $history -or
        (& $local -C $Workspace memory @pickup) -cne $baseline -or
        (& $local -C $Workspace doctor | Out-String) -notmatch 'Ready') { throw 'Transfer mismatch' }
}
Test-Transfer $root $current
if ((& "$root/$binary" -C $root ikhnos @pickup) -cne $baseline -or
    !(Select-String -LiteralPath "$root/SOUL.md" -SimpleMatch 'ikhnos pickup') -or
    (Test-Path -LiteralPath "$root/.okhema/ikhnos")) { throw 'Upgrade changed recall or enrolled learning' }

# Rebuild a separate workspace from the verified originals and unchanged files.
$rollback = "$trial/restored"
[void][IO.Directory]::CreateDirectory($rollback)
foreach ($dir in $folders) {
    [void][IO.Directory]::CreateDirectory((Join-Path $rollback ([IO.Path]::GetRelativePath($root, $dir.FullName))))
}
foreach ($file in $files.Keys) {
    $copy = "$backup/original/$file"
    if (!(Test-Path -LiteralPath $copy)) { $copy = "$root/$file" }
    if ((Get-FileHash -LiteralPath $copy).Hash -ne $files[$file]) { throw "Backup mismatch $file" }
    Copy-Item -LiteralPath $copy -Destination "$rollback/$file"
    if ((Get-FileHash -LiteralPath "$rollback/$file").Hash -ne $files[$file]) { throw "Restore mismatch $file" }
}
Test-Transfer $rollback $original
$restored = (& $old -C $rollback update-plan @include | ConvertFrom-Json -AsHashtable).plan
if ($restored.blockers.Count -or $restored.changes.Count -or (Test-Path "$rollback/$previous")) {
    throw 'Unexpected restored plan'
}
foreach ($path in ($prior.inputs.Keys + $restored.inputs.Keys | Sort-Object -Unique)) {
    $before = $prior.inputs[$path]
    $after = $restored.inputs[$path]
    if (!$prior.inputs.Contains($path) -or !$restored.inputs.Contains($path) -or
        ($null -eq $before) -ne ($null -eq $after)) { throw "Rollback mismatch for $path" }
    if ($null -eq $before) { continue }
    $access = if ($IsWindows) { 'access_sha256' } else { 'mode', 'uid', 'gid' }
    foreach ($key in @('sha256', 'readonly') + $access) {
        if (!$before.Contains($key) -or !$after.Contains($key) -or $before[$key] -cne $after[$key]) {
            throw "Rollback mismatch for $path ($key)"
        }
    }
}
Write-Host "Verified alpha.11 upgrade, two Memory receipts, printing holds, custom instructions and rollback of $($files.Count) files. Plan $hash"
