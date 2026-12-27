#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='0.5.0-alpha.8'
    fail() { printf 'Okhema: %s\n' "$*" >&2; exit 1; }

    case "$(uname -s)/$(uname -m)" in
        Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
        Linux/aarch64|Linux/arm64) target=aarch64-unknown-linux-gnu ;;
        Darwin/x86_64) target=x86_64-apple-darwin ;;
        Darwin/arm64) target=aarch64-apple-darwin ;;
        *) fail "No native build for $(uname -s) $(uname -m). See https://github.com/skigsy/Okhema/blob/main/INSTALL.md" ;;
    esac
    case "$target" in
        aarch64-unknown-linux-gnu)
            archive_sha=aa7703f6a22e15fdc630da1067a52aab667a5a642af283dce15e060f01509a01
            exe_sha=abcb64ac5465f7eee732f849cd453004bca9334260653bf5702f520499c0047d ;;
        x86_64-unknown-linux-gnu)
            archive_sha=e9e80d1370c52abf75b4770bf359ee8c46bbb7ae62bdf49ed40407f5bab37f5d
            exe_sha=37a1f447877b0420fb77b297c0a43c23e13db2ded5911982c325fb479b4b5c91 ;;
        aarch64-apple-darwin)
            archive_sha=9f175f1e29e12374dc1b9663fbde61b2e60045de12639f4390ce950c7ac0fdfd
            exe_sha=38da0580c7fc8efc6adc1fd8aff555b9381562dd529fa01a3dfc7154e956aa8a ;;
        x86_64-apple-darwin)
            archive_sha=952cdc7fb608f12de3a474d23487eb84d22b566ae4dd9393f07976db9cfeecda
            exe_sha=e15cfa0220956e9ee07c7c8001e6e65e6cd0b5428f7b2d2976539fb0d9e1beb7 ;;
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
