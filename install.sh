#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='1.6.0'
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
            archive_sha=a28c18f73f39b69e7b4f7deb6d797914cbfdd1670f185903ad6f08e7051a4d83
            exe_sha=a9c89b920de586ca571402c987c425d1c958eb156271a6482faa1ddffaa91050 ;;
        x86_64-unknown-linux-gnu)
            archive_sha=20b736029bfcbb2cea2ce3b918653a031703c2c23a762309b865a1a600a2c11c
            exe_sha=8c4e490be9ae030d6afdc815105fbd600d680dcf8297818c70e491a7755036ff ;;
        aarch64-apple-darwin)
            archive_sha=96c7d706795abd17504e24825f91761a257d9224d0c783a7875648c8489d5a62
            exe_sha=a0d73925a7e2105f58e9a5fcd849b35aabeea8f8aaf5864497afeb056fe33a16 ;;
        x86_64-apple-darwin)
            archive_sha=842a26c4a770c6cdce5b6c02a23411074b43974397e39ab9c969c9249e611974
            exe_sha=563c991795deef9e3196d6d9933825b7e88ec37847585a4a3ef20a6467ccd5f4 ;;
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
