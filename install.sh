#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='1.7.0'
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
            archive_sha=cff9b870093a693a7ee50a91d2e2de81cda77e945304cd6cedbb24cc3f3464d5
            exe_sha=e971a6426a2b479a2ad40e8f0757efdb770de6550b6b5ecc104a9ec4675089ec ;;
        x86_64-unknown-linux-gnu)
            archive_sha=a97617524277c41c41ea4059706838cefbbd15ba70ea303aaad0f733daf824ed
            exe_sha=5bfcb8bf7aaf0408250700b9f18ea3bb0f15466b25ce75ff8378585756b7f607 ;;
        aarch64-apple-darwin)
            archive_sha=f726721347c62f27954d7a1749c2846155395b635bdf93d0d54011d831514514
            exe_sha=954de6d685c2ff1cf26227849fae7d98996b0c624cf97796482cbe6f4926fae1 ;;
        x86_64-apple-darwin)
            archive_sha=0f045285fdd874361f46c772686a0e8b966f042fb3831d18f5b9832302277d3a
            exe_sha=ca9bf5007a4b280423ba7f70d43ced1336c5d2952d116901f32731528e69ae0d ;;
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
