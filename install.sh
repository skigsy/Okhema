#!/bin/sh
# Copyright (C) 2026 Micah Robertson
# SPDX-License-Identifier: MIT
# Run as a script or pipe to sh. All writes stay in the chosen bin directory.
(
    set -eu
    version='1.2.0'
    fail() { printf 'Okhema: %s\n' "$*" >&2; exit 1; }

    if [ "$(uname -s)" = 'Darwin' ] &&
        { [ "$(uname -m)" = 'arm64' ] || [ "$(sysctl -in sysctl.proc_translated 2>/dev/null || true)" = '1' ]; }; then
        fail 'For Okhema 1.2.0 on Apple silicon, build from source. See https://github.com/skigsy/Okhema/blob/main/INSTALL.md#build-from-source'
    fi

    case "$(uname -s)/$(uname -m)" in
        Linux/x86_64) target=x86_64-unknown-linux-gnu ;;
        Linux/aarch64|Linux/arm64) target=aarch64-unknown-linux-gnu ;;
        Darwin/x86_64) target=x86_64-apple-darwin ;;
        *) fail "No native build for $(uname -s) $(uname -m). See https://github.com/skigsy/Okhema/blob/main/INSTALL.md" ;;
    esac
    case "$target" in
        aarch64-unknown-linux-gnu)
            archive_sha=c3576282642110d90f6a42db3afb36fb9ef8994c034843f20abafeab8b59286a
            exe_sha=cfbd00b4588da8d7b241bced67a42f5a0c32de1f7518be6aa97e7af68a0ec331 ;;
        x86_64-unknown-linux-gnu)
            archive_sha=6b8d388484ab882e9c4448f70ee1c7717bcf3201076f746823997c0ddfde81aa
            exe_sha=04f0ba66c7a9d309ac6e4e65b75ce4b2b303a7216b38fd04065fdb19a92004d7 ;;
        x86_64-apple-darwin)
            archive_sha=3978a930f313986797cb36b1099cb3dc29dfc842fd3ea7fdd25b60f2ad06b90a
            exe_sha=3dfbdb0de2d338fbbb2590d955722d810ef51e39449e2aeb8f2d9a636bf1a39f ;;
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
