#requires -Version 7.4
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Rebuild the portable example from fictional notes with the compiled reader.
[CmdletBinding()]
param([Parameter(Mandatory)][string]$Binary,[switch]$Check)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$exe = (Resolve-Path -LiteralPath $Binary).Path
$target = Join-Path $PSScriptRoot '../examples/memory-map.html'
$files = [ordered]@{
    Fieldwork = @'
# Coastal field notes
Goal: Document the coastline through the seasons
Person: River Chen
Role: Field photographer
Decision: Return to the same three viewpoints
Reason: A steady frame makes seasonal changes visible.
Tool: Field recorder
Preference: Keep the original sound with each photograph
Idea: Pair the wide view with a close study of the tide
'@
    Exhibition = @'
# The tide room
Goal: Recreate the coastline indoors
Idea: Let the sound guide visitors between viewpoints
Tool: Field recorder
Hold: Wait for permission before using recordings of voices
Decision: Arrange the photographs by season
Purpose: Show how the shore changes throughout the year.
Depends on: Projects/Fieldwork
'@
    Journal = @'
# A year at the waterline
Goal: Publish a photographic journal
Preference: Put the season and location beside each photograph
Idea: Trace the tide across facing pages
Decision: Use one photograph per page
Correction: replaces L5 with a full opening spread of the coastline.
Reason: The whole shoreline gives the close views a sense of scale.
'@
}
$temp = [IO.Directory]::CreateTempSubdirectory('okhema-map-').FullName
$workspace = Join-Path $temp 'Workspace'
Push-Location -LiteralPath $temp
try {
    $null = & $exe init Workspace --apply
    $day = [datetime]::new(2025, 4, 8, 12, 0, 0, [DateTimeKind]::Utc)
    foreach ($project in $files.Keys) {
        $dir = [IO.Directory]::CreateDirectory("$workspace/Projects/$project")
        $path = Join-Path $dir.FullName 'STATUS.md'
        [IO.File]::WriteAllText($path, ($files[$project] -replace '\r\n', [char]10))
        [IO.File]::SetLastWriteTimeUtc($path, $day)
        $day = $day.AddDays(4)
    }
    Set-Location -LiteralPath $workspace
    $html = & $exe reader view Projects/Fieldwork --note STATUS.md --notes-only --also Projects/Exhibition --also Projects/Journal --map
    $page = ($html -join [char]10).TrimEnd() + [char]10
    # The example has a fixed display date, independent of build time.
    $page = $page -replace '"generated":"[^"]+"','"generated":"2025-04-17 12:00:00"'
    $page = $page.Replace('Offline snapshot','Fictional example')
    if (!$page.Contains('Projects/Fieldwork/STATUS.md') -or !$page.Contains('Projects/Journal/STATUS.md') -or
        !$page.Contains('Projects/Exhibition/STATUS.md') -or !$page.Contains('Fictional example')) {
        throw 'Example assembly failed.'
    }
    if ($Check) {
        if ([IO.File]::ReadAllText($target).Replace(([string][char]13+[char]10),[string][char]10) -cne $page) {
            throw 'Rebuild examples/memory-map.html with scripts/memory-map.ps1'
        }
    } else {
        [IO.File]::WriteAllText($target, $page)
    }
} finally {
    Pop-Location
    $full = (Resolve-Path -LiteralPath $temp).Path
    $base = (Resolve-Path -LiteralPath ([IO.Path]::GetTempPath())).Path
    if ($full -ceq $temp -and ([IO.Path]::GetFileName($full)).StartsWith('okhema-map-') -and
        (Split-Path $full -Parent) -eq $base.TrimEnd('\','/') -and !(Get-Item -LiteralPath $full).LinkType) {
        Remove-Item -LiteralPath $full -Recurse -Force
    }
}
