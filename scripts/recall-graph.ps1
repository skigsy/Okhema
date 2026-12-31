# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Build the two standalone downloads. Cargo embeds the committed outputs as-is.
[CmdletBinding()]
param([switch]$Check)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
function Read-GraphSource([string]$Name) {
    [IO.File]::ReadAllText("$root/assets/memory/$Name").Replace("`r`n","`n").TrimEnd()
}
$template = (Read-GraphSource 'graph.html').Replace('<!-- WORDMARK -->', (Read-GraphSource 'map/wordmark.svg')).Replace('<!-- STYLE -->', (Read-GraphSource 'graph.css')).Replace('<!-- SCRIPT -->', (Read-GraphSource 'graph.js'))
# Keep the original Memory download URL working for existing bookmarks.
foreach ($item in @{Source='order'; File='recall'}, @{Source='memory'; File='orbit'}) {
    $html = $template.Replace('<!-- NOTES -->', (Read-GraphSource "$($item.Source).html")) + "`n"
    $path = "$root/examples/$($item.File).html"
    if ($Check) {
        if ([IO.File]::ReadAllText($path).Replace("`r`n","`n") -cne $html) {
            throw "Stale graph at $path. Run scripts/recall-graph.ps1."
        }
    } else {
        [IO.File]::WriteAllText($path, $html, [Text.UTF8Encoding]::new($false))
    }
}
