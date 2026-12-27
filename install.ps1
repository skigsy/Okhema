# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Keep preferences and variables local when run via Invoke-Expression.
& {
    $ErrorActionPreference = 'Stop'
    $version = '0.5.0-alpha.12'
    $archiveSha = '5ab3eb8757db2aebce03d3042c274dd349817e52c6e33e887945508778f8093c'
    $exeSha = '6038894a3029eb492f6aacca35faaa9be51fdd7c6be51fa92a6e5cd491609e3a'
    $cpu = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    if ($env:OS -ne 'Windows_NT' -or $cpu -ne 'AMD64') {
        throw 'This installer requires x64 Windows. See https://github.com/skigsy/Okhema/blob/main/INSTALL.md'
    }

    $bin = if ($env:OKHEMA_INSTALL_DIR) { $env:OKHEMA_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA 'Programs\Okhema' }
    if ($bin -notmatch '^[A-Za-z]:[\\/]' -or $bin.Contains(';')) { throw 'Choose an absolute local OKHEMA_INSTALL_DIR without semicolons.' }
    $bin = [IO.Path]::GetFullPath($bin)
    $dest = Join-Path $bin 'okhema.exe'
    if (Test-Path -LiteralPath $dest) {
        $item = Get-Item -Force -LiteralPath $dest
        if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -or
            (Get-FileHash -Algorithm SHA256 -LiteralPath $dest).Hash -ne $exeSha) {
            throw "Keeping the existing $dest. Choose a different OKHEMA_INSTALL_DIR."
        }
    } else {
        [void][IO.Directory]::CreateDirectory($bin)
        $tmp = Join-Path $bin ('.okhema-' + [guid]::NewGuid())
        [void][IO.Directory]::CreateDirectory($tmp)
        $download = Join-Path $tmp 'download.zip'
        $candidate = Join-Path $tmp 'okhema.exe'
        try {
            $archive = $env:OKHEMA_ARCHIVE
            if (!$archive) {
                $archive = $download
                $ProgressPreference = 'SilentlyContinue'
                $url = "https://github.com/skigsy/Okhema/releases/download/v$version/okhema-$version-x86_64-pc-windows-msvc.zip"
                Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile $archive
            }
            if ((Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash -ne $archiveSha) { throw 'Archive checksum mismatch.' }
            Add-Type -AssemblyName System.IO.Compression.FileSystem
            $zip = [IO.Compression.ZipFile]::OpenRead($archive)
            try {
                [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry('okhema.exe'), $candidate)
            } finally { $zip.Dispose() }
            if ((Get-FileHash -LiteralPath $candidate -Algorithm SHA256).Hash -ne $exeSha) { throw 'Executable checksum mismatch.' }
            if ((& $candidate --version) -cne "okhema $version" -or $LASTEXITCODE) { throw 'Could not run this build.' }
            [IO.File]::Move($candidate, $dest)
        } finally {
            [IO.File]::Delete($download)
            [IO.File]::Delete($candidate)
            [IO.Directory]::Delete($tmp)
        }
    }
    if (!$env:OKHEMA_INSTALL_DIR) {
        # Preserve variables such as %USERPROFILE% in existing entries.
        $userKey = [Microsoft.Win32.Registry]::CurrentUser.OpenSubKey('Environment')
        try {
            $userPath = if ($userKey) { $userKey.GetValue('Path', '', 'DoNotExpandEnvironmentNames') }
        } finally { if ($userKey) { $userKey.Dispose() } }
        if ($bin -notin ($userPath -split ';')) {
            $newPath = if ($userPath) { "$userPath;$bin" } else { $bin }
            if ($newPath.Contains('%')) {
                # SetEnvironmentVariable would silently convert expandable values to literal text.
                Write-Host "Add $bin to your user PATH for future terminals."
            } else {
                [Environment]::SetEnvironmentVariable('Path', $newPath, 'User')
            }
        }
        if ($bin -notin ($env:Path -split ';')) { $env:Path += ";$bin" }
    }
    Write-Host "Okhema $version installed at $dest"
    $installed = (Get-Command okhema -ErrorAction SilentlyContinue).Source
    $cmd = if ($installed -eq $dest) { 'okhema' } else { "& '" + $dest.Replace("'", "''") + "'" }
    Write-Host 'Try an offline handoff in a local folder outside cloud sync.'
    Write-Host 'Preview first. The second command creates okhema-demo. The third shows who finished the work.'
    Write-Host "$cmd trial swarm okhema-demo"
    Write-Host "$cmd trial swarm okhema-demo --apply"
    Write-Host "$cmd -C okhema-demo/studio work show lens"
    Write-Host 'For your own workspace, run the interactive guide.'
    Write-Host "$cmd guide"
}
