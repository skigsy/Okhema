#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='1.8.0'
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
            archive_sha=b4f6e56c5e9694a0282ef22467bbc45d7fbc42fda351a3284c1640696f1dd82a
            exe_sha=9797323173469bc9404663150f61cf2a9c461c776c21ca46d086d38c231dc965 ;;
        x86_64-unknown-linux-gnu)
            archive_sha=00d9c48982c7eabedbdf5a8530378c56cca96ced7346fe6a1d09b0e87fd8e1cb
            exe_sha=56f370a582ad74865af710864ab2c529c7b09bbba88e68be317d5fab494ab743 ;;
        aarch64-apple-darwin)
            archive_sha=8f6d7a88a32260fd0e7ea7afa52e0ddf96ea0ff0cbd62959288fefb0a9f42b21
            exe_sha=7cacc14ad6de190bc86a60ea7e64104fd3ed0b7c7ddc5d289381b27bd3a8ddb4 ;;
        x86_64-apple-darwin)
            archive_sha=08db5fcff5d7382d712d5437829f86b7fa7f1530c7ad0bc621349cce80d8f5eb
            exe_sha=72a4d3556a9290208ccf00b11e31ca4f67b469546b1a7ca1cb15a0a4056e5929 ;;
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
