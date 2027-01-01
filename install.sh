#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='1.8.2'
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
            archive_sha=9ab0132aa98a87695f9305db213f30042b437a69a0415eda4c460880e0d1ec62
            exe_sha=11c96890aeb0bc3234eef73f7f1d42532a88522a7df1b75082a20a4d6dfcfa09 ;;
        x86_64-unknown-linux-gnu)
            archive_sha=d6cb2c6a9191dc5ffbe9e975335cd3f7879318571eaff60b6ad3c559330db0f8
            exe_sha=dce5e4e3155f8f6b5ca1c87489c31bfabaf4a08983bc6574b5b77de8da2cefe9 ;;
        aarch64-apple-darwin)
            archive_sha=a29293a7a20d23f8a647fb24b4a01f7e0d6b6d2b97ec35bc42868a7d5f76a6a3
            exe_sha=9570e0de1875c8bcc081a03511529537d4f280e93bd2df6b8ce983c93072fa54 ;;
        x86_64-apple-darwin)
            archive_sha=4b6f969fa4e623aeb75c6766e54d9b87a6dd7047c1817197ad8a5f8dc2f6a73a
            exe_sha=89c17403e0e599e1df80f31aa7a9380cfc8935b9e9169c36cd4f09fd26971a90 ;;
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
