#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='1.5.0'
    fail() { printf 'Okhema: %s\n' "$*" >&2; exit 1; }

    os=$(uname -s)
    arch=$(uname -m)
    # A shell running under Rosetta reports the translated architecture.
    if [ "$os" = 'Darwin' ] && [ "$arch" = 'x86_64' ] &&
        [ "$(sysctl -in sysctl.proc_translated 2>/dev/null || true)" = '1' ]; then
        arch=arm64
    fi

    case "$os/$arch" in
        Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
        Linux/aarch64|Linux/arm64) target=aarch64-unknown-linux-gnu ;;
        Darwin/arm64) target=aarch64-apple-darwin ;;
        Darwin/x86_64) target=x86_64-apple-darwin ;;
        *) fail "No native build for $os $arch. See https://github.com/skigsy/Okhema/blob/main/INSTALL.md" ;;
    esac
    case "$target" in
        aarch64-unknown-linux-gnu)
            archive_sha=d41d6f2eccaf75b3f6cbc3903ea0b9b7c2d40cbcc87d9b96d9c65ec90d6d8e9d
            exe_sha=ee8386d62e1284386b0f0c71e6081ce6e7b27d222b17e9cb74948798f45434ea ;;
        x86_64-unknown-linux-gnu)
            archive_sha=8343aff91f7c0b7ed24d6a307b060e239da62dd809b4321075aee4d65b7f6ca8
            exe_sha=2ed86039e4a925613b3fd1a02056cbdc958461f7fe1e740b1ef06288bd2268ee ;;
        aarch64-apple-darwin)
            archive_sha=0000000000000000000000000000000000000000000000000000000000000000
            exe_sha=0000000000000000000000000000000000000000000000000000000000000000 ;;
        x86_64-apple-darwin)
            archive_sha=3f4ce2c1f8674995b76634343219698773daf9ca9c237cb630b18b6860e937b2
            exe_sha=67ff99f3847f8de1ad2b05ccd420d03ecf27314584073aeeb92bc41a6116af2b ;;
    esac

    # A candidate installer must wait for verified native package hashes.
    case "$archive_sha" in
        *[!0]*) ;;
        *) fail 'This package is awaiting verification. See https://github.com/skigsy/Okhema/blob/main/INSTALL.md#build-from-source' ;;
    esac

    digest() {
        if command -v sha256sum >/dev/null 2>&1; then
            sha256sum < "$1" | cut -d ' ' -f 1
        else
            shasum -a 256 < "$1" | cut -d ' ' -f 1
        fi
    }

    bin=${OKHEMA_INSTALL_DIR:-"$HOME/.local/bin"}
    case "$bin" in /*) ;; *) fail 'Choose an absolute OKHEMA_INSTALL_DIR.' ;; esac
    dest=$bin/okhema
    if [ -L "$dest" ] || [ -e "$dest" ]; then
        [ ! -L "$dest" ] && [ -f "$dest" ] && [ -x "$dest" ] && [ "$(digest "$dest")" = "$exe_sha" ] ||
            fail "Keeping the existing $dest. Choose a different OKHEMA_INSTALL_DIR."
    else
        mkdir -p "$bin"
        tmp=$(mktemp -d "$bin/.okhema.XXXXXXXX")
        trap 'rm -f "$tmp/download" "$tmp/okhema"; rmdir "$tmp"' EXIT
        trap 'exit 1' HUP INT TERM
        archive=${OKHEMA_ARCHIVE:-}
        if [ -z "$archive" ]; then
            archive=$tmp/download
            curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 \
                "https://github.com/skigsy/Okhema/releases/download/v$version/okhema-$version-$target.tar.gz" -o "$archive"
        fi
        [ "$(digest "$archive")" = "$archive_sha" ] || fail 'Archive checksum mismatch.'
        tar -xOzf "$archive" ./okhema > "$tmp/okhema"
        [ "$(digest "$tmp/okhema")" = "$exe_sha" ] || fail 'Executable checksum mismatch.'
        chmod 755 "$tmp/okhema"
        [ "$("$tmp/okhema" --version)" = "okhema $version" ] || fail 'This build cannot run here. See INSTALL.md.'
        ln "$tmp/okhema" "$dest"
    fi
    printf 'Okhema %s installed at %s\n' "$version" "$dest"
    if [ "$(command -v okhema || true)" = "$dest" ]; then
        cmd=okhema
    elif [ -z "${OKHEMA_INSTALL_DIR:-}" ]; then
        cmd='"$HOME/.local/bin/okhema"'
        printf '%s\n' 'To use okhema by name in this terminal, run export PATH="$HOME/.local/bin:$PATH"'
    else
        cmd="'$(printf '%s' "$dest" | sed "s/'/'\\\\''/g")'"
    fi
    printf '%s\n' \
        'Try an offline handoff in a local folder outside cloud sync.' \
        'Preview first. The second command creates okhema-demo. The third shows who finished the work.' \
        "$cmd trial swarm okhema-demo" \
        "$cmd trial swarm okhema-demo --apply" \
        "$cmd -C okhema-demo/studio work show lens" \
        'For your own workspace, run the interactive guide.' \
        "$cmd guide"
)
