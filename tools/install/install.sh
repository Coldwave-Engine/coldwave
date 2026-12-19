#!/bin/sh
# Coldwave's installer, and its upgrade: the same lines, run again.
#
#     curl -fsSL https://coldwave.sh/install | sh
#     curl -fsSL https://coldwave.sh/install | sh -s -- --agent claude|codex|cursor [GAME]
#     curl -fsSL https://coldwave.sh/install | sh -s -- --csharp --yes
#
# Fetches the newest download for this system, holds it to its sha256, unpacks it as
# ~/.coldwave (frost with its players/ and templates/ beside it, which it reads from
# there), puts that folder on PATH in the shell's profile, and prints `frost doctor`.
# With --agent it then sets a game up for that coding agent's harness: the folder GAME
# (the game in this folder when it has a game.toml, else my-game), made by
# `frost new GAME --agent NAME` when it holds no game, or given the harness's files by
# `frost skills --here --agent NAME` when it does.
# Then the parts (`frost install PART`, which `frost doctor` lists): those the options name
# (--csharp), those a person chooses when asked (what gameplay is written in, where the
# game will run, the C# debugger and a coding agent; asked on the terminal, never with
# --yes or when the output is not a terminal), and those that were installed before an
# upgrade. frost fetches and checks its own (csharp); of the others (the .NET SDK, Xcode,
# the Android SDK, netcoredbg) it says the command or link and installs nothing.
# Run again, it replaces the folder with the newest download, whole: the old one is moved
# aside, the new one takes its name, and only then is the old one deleted. A file curl
# fetched has no quarantine mark, so macOS starts frost and the players without `xattr`.
#
# What it reads, each optional:
#     COLDWAVE_HOME        the folder to install into (~/.coldwave)
#     COLDWAVE_VERSION     the download to take (the newest: releases/latest.txt)
#     COLDWAVE_FROM        where the downloads are (https://coldwave.sh)
#     COLDWAVE_NO_PROFILE  set: leave the shell's profile alone
#     FROST_PARTS, FROST_PARTS_FROM  frost's own: where parts are kept (~/.coldwave/parts)
#                          and fetched from (this version's release on GitHub)
#
# What it expects there, a folder any static host serves:
#     install                                               this file
#     releases/latest.txt                                   one line, VERSION
#     releases/VERSION/coldwave-VERSION-SYSTEM.tar.gz       what scripts/release packs
#     releases/VERSION/coldwave-VERSION-SYSTEM.tar.gz.sha256
#
# Proved on macOS on Apple silicon. The Linux lines are written and have never run.
set -eu

fail() {
    echo "coldwave: $1" >&2
    exit 1
}

# Fetches $1 into the file $2, or fails saying why: no answer, or nothing there ($3 says
# what that means).
fetch() {
    code=$(curl -sSL --retry 2 -o "$2" -w '%{http_code}' "$1" 2>/dev/null) || code=${code:-000}
    case "$code" in
        2??) ;;
        000) fail "could not reach $1: no answer (offline, or no server there): nothing was installed" ;;
        404) fail "$1 is not there (HTTP 404): $3, so nothing was installed. Until there is, build frost from source: https://github.com/Coldwave-Engine/coldwave" ;;
        *) fail "could not fetch $1 (HTTP $code): nothing was installed" ;;
    esac
}

# The sha256 of a file, by whichever of the two programs this system has.
sum_of() {
    if command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d' ' -f1
    elif command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d' ' -f1
    else
        fail "neither shasum nor sha256sum is on PATH: the download cannot be checked, so it is not installed"
    fi
}

# The file a new shell of this person's reads, by the shell they use.
profile_of() {
    case "${SHELL##*/}" in
        zsh) echo "${ZDOTDIR:-$HOME}/.zshrc" ;;
        bash) if [ "$(uname -s)" = Darwin ]; then echo "$HOME/.bash_profile"; else echo "$HOME/.bashrc"; fi ;;
        fish) echo "${XDG_CONFIG_HOME:-$HOME/.config}/fish/conf.d/coldwave.fish" ;;
        *) echo "$HOME/.profile" ;;
    esac
}

# Asks $1 on the terminal and holds for yes: standard input is this file when curl pipes it.
ask() {
    printf 'coldwave: %s [y/N] ' "$1" >/dev/tty
    read -r answer </dev/tty || answer=
    case "$answer" in y | Y | yes | Yes) return 0 ;; *) return 1 ;; esac
}

# Adds to $parts, and names $agent, what a person chooses: the same questions everywhere.
choose() {
    [ -z "$yes" ] && [ -t 1 ] && (: </dev/tty) 2>/dev/null || return 0
    echo
    case " $parts " in
        *" csharp "*) ;;
        *) if ask "Gameplay is written in Luau, which is built in. Add C# too?"; then parts="$parts csharp dotnet"; fi ;;
    esac
    if ask "A game runs on the desktop and the web with nothing more. On iPhone too?"; then parts="$parts ios"; fi
    if ask "On Android too?"; then parts="$parts android"; fi
    case " $parts " in
        *" csharp "*) if ask "The C# debugger, for breakpoints in your editor?"; then parts="$parts debugger"; fi ;;
    esac
    if [ -z "$agent" ]; then
        printf 'coldwave: Set a game up for your coding agent? claude, codex, cursor, or Enter for none: ' >/dev/tty
        read -r agent </dev/tty || agent=
        case "$agent" in claude | codex | cursor) ;; *) agent= ;; esac
    fi
}

# Has frost install each of $parts, once: it says what it did, or what gets a part of
# someone else's.
install_parts() {
    done_parts=
    for part in $parts; do
        case " $done_parts " in *" $part "*) continue ;; esac
        done_parts="$done_parts $part"
        "$home/frost" install "$part" 2>&1 ||
            fail "frost is installed in $home, and the part $part is not: \`frost install $part\` tries again"
    done
}

main() {
    agent= game= parts= yes=
    while [ $# -gt 0 ]; do
        case "$1" in
            --agent)
                [ $# -ge 2 ] || fail "--agent needs claude, codex or cursor after it"
                agent=$2
                shift 2
                ;;
            --csharp)
                parts="$parts csharp dotnet"
                shift
                ;;
            --yes)
                yes=1
                shift
                ;;
            -*) fail "$1 is not an option: give --csharp, --yes, --agent claude|codex|cursor and, if you like, a game's folder" ;;
            *)
                [ -z "$game" ] || fail "$1 is a second game: give one folder"
                game=$1
                shift
                ;;
        esac
    done
    case "$agent" in
        "" | claude | codex | cursor) ;;
        *) fail "--agent $agent is not a harness Coldwave sets up: write claude, codex or cursor" ;;
    esac
    [ -z "$game" ] || [ -n "$agent" ] || fail "a game's folder is given with --agent, which says for which harness"

    from=${COLDWAVE_FROM:-https://coldwave.sh}
    from=${from%/}
    home=${COLDWAVE_HOME:-$HOME/.coldwave}
    case "$(uname -s) $(uname -m)" in
        "Darwin arm64") system=macos-arm64 ;;
        "Darwin x86_64") system=macos-x64 ;;
        "Linux x86_64") system=linux-x64 ;;
        "Linux aarch64" | "Linux arm64") system=linux-arm64 ;;
        *) fail "there is no download for $(uname -s) $(uname -m): build frost from source, https://github.com/Coldwave-Engine/coldwave" ;;
    esac
    for tool in curl tar; do
        command -v "$tool" >/dev/null 2>&1 || fail "$tool is not on PATH, and the installer fetches and unpacks with it"
    done
    # Only a folder this installer made, or none, is replaced.
    if [ -e "$home" ] && [ ! -f "$home/SHA256SUMS" ] && [ -n "$(ls -A "$home" 2>/dev/null)" ]; then
        fail "$home is there and is not a Coldwave download: move it away, or name another folder with COLDWAVE_HOME"
    fi

    parent=$(dirname "$home")
    mkdir -p "$parent"
    work=$(mktemp -d "$parent/.coldwave-install.XXXXXX")
    trap 'rm -rf "$work"' EXIT
    if [ -z "${COLDWAVE_VERSION:-}" ]; then
        fetch "$from/releases/latest.txt" "$work/latest.txt" "no Coldwave download is published at $from yet"
    fi
    version=${COLDWAVE_VERSION:-$(cat "$work/latest.txt")}
    version=$(echo "$version" | tr -d ' \r\n')
    case "$version" in
        "" | *[!A-Za-z0-9._-]*) fail "$from/releases/latest.txt does not name a version" ;;
    esac
    archive=coldwave-$version-$system.tar.gz
    address=$from/releases/$version/$archive
    if [ -f "$home/.installed" ] && [ "$(cat "$home/.installed")" = "$archive" ] && [ -z "${COLDWAVE_VERSION:-}" ]; then
        echo "coldwave: $home is $version already, the newest"
        choose
        install_parts
        set_up
        exit 0
    fi

    echo "coldwave: fetching $address"
    fetch "$address" "$work/$archive" "there is no download of $version for $system at $from (today's downloads are for macOS on Apple silicon only)"
    fetch "$address.sha256" "$work/sum" "the download has no sha256 beside it to check it by"
    said=$(cut -d' ' -f1 <"$work/sum")
    have=$(sum_of "$work/$archive")
    [ -n "$said" ] && [ "$said" = "$have" ] ||
        fail "the file fetched is not the one released (its sha256 is $have, and $address.sha256 says $said): nothing was installed"
    mkdir "$work/new"
    tar -xzf "$work/$archive" -C "$work/new" --strip-components 1
    [ -x "$work/new/frost" ] || fail "$archive holds no frost: nothing was installed"
    echo "$archive" >"$work/new/.installed"

    # The parts frost installed for the version before come with it to this one.
    kept=${FROST_PARTS:-$HOME/.coldwave/parts}
    if [ -d "$kept" ]; then
        parts="$parts $(ls "$kept")"
    fi
    if [ -e "$home" ]; then
        mv "$home" "$work/old"
    fi
    mv "$work/new" "$home" || {
        [ -e "$work/old" ] && mv "$work/old" "$home"
        fail "could not put the new folder at $home: the old one is back in its place"
    }
    echo "coldwave: $version is in $home"

    case ":$PATH:" in
        *":$home:"*) ;;
        *)
            profile=$(profile_of)
            if [ -n "${COLDWAVE_NO_PROFILE:-}" ]; then
                echo "coldwave: add $home to PATH to call it frost"
            elif [ -f "$profile" ] && grep -qF "$home" "$profile"; then
                echo "coldwave: $profile puts it on PATH already: open a new terminal"
            else
                mkdir -p "$(dirname "$profile")"
                case "$profile" in
                    *.fish) echo "fish_add_path \"$home\"  # Coldwave" >>"$profile" ;;
                    *) echo "export PATH=\"$home:\$PATH\"  # Coldwave" >>"$profile" ;;
                esac
                echo "coldwave: added to PATH in $profile: open a new terminal, or run  export PATH=\"$home:\$PATH\""
            fi
            ;;
    esac

    choose
    install_parts
    echo
    PATH="$home:$PATH" "$home/frost" doctor || true
    set_up
}

# With --agent: the game, made or opened, set up for that harness by this frost.
set_up() {
    [ -n "$agent" ] || return 0
    if [ -z "$game" ]; then
        if [ -f game.toml ]; then game=.; else game=my-game; fi
    fi
    echo
    if [ -f "$game/game.toml" ]; then
        (cd "$game" && "$home/frost" skills --here --agent "$agent") || fail "could not set $game up for $agent"
    else
        "$home/frost" new "$game" --agent "$agent" || fail "could not make the game $game"
    fi
    case "$agent" in
        claude) start="start claude there and allow the project's MCP server frost when it asks" ;;
        codex) start="start codex there and trust the project, so it reads .codex/config.toml" ;;
        cursor) start="open that folder in Cursor, which reads .cursor/mcp.json and .cursor/skills there" ;;
    esac
    echo "coldwave: $game is set up for $agent: $start"
}

# Nothing runs until the whole file has arrived.
main "$@"
