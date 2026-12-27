#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='0.5.0-alpha.9'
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
            archive_sha=d88e301566cc1436c03c697fad4908aa38c1d41f21a87627b8b5ba9e7baa0aa3
            exe_sha=066151fff1bbdc14b27afb71e75ea219a38a506c3d8ba301858dab347cf1e674 ;;
        x86_64-unknown-linux-gnu)
            archive_sha=5ff2bb8ccb018f262df76d027af345c0ca46e99c5bac273b6218c17967e60e34
            exe_sha=c22a022f7f1273c6439f14aef41ec63d6eedc895df9e5fab67186d1b4e6b8bd7 ;;
        aarch64-apple-darwin)
            archive_sha=3e010cf30346caebd76b038c7db5f4c61183d32dd0a58541c986a8bca9860136
            exe_sha=d2e250a0824200594ee123b23f32a26ad0797b44329e31d3a898dc6dc9ec4877 ;;
        x86_64-apple-darwin)
            archive_sha=7bfbf7be7d176119231b4293f64dea265c6843507a6929cb91bcecb762b4053f
            exe_sha=277d3c84a00cae0de18d939c8ef51097c1f77243c5cd77fcfec7a36f79c846c5 ;;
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
