#!/usr/bin/env bash
# The gate on Arch under a tiling compositor. Pass --ui after touching the UI.
# Pass --quick while iterating: it tests and lints only the crates with
# uncommitted changes and leaves out the Docker suites. Run the full gate
# before a commit.
#
# a11y-names.sh looks for the accessibility registry where Ubuntu keeps it,
# so the name check runs from a copy that looks in /usr/lib.
#
# The Docker suites call plain `docker`, which follows the active context.
# Pinning DOCKER_CONTEXT keeps them on this computer when another context,
# such as a remote server, is selected.
#
# The OAuth clients .envrc exports would make the sign-in tests find a client
# in the environment where they expect none, so the gate runs without them.
#
# Tests that need a home folder of their own move HOME. An exported
# XDG_CONFIG_HOME or its like would win over that and send them to the real
# folders, so the gate runs without those too.
#
# The app's tests build the whole app over the demo store, which posts its
# sample reminders. They run on a session bus of their own that can start no
# services, so none of it reaches the desktop. Their display is larger than
# xvfb-run's 640x480, where the window is too short for the list to sit
# above the message.
#
# Clippy runs from the Rust version Cargo.toml names, since a newer one adds
# lints that upstream's code does not pass yet. Tests build with the default.
set -euo pipefail

cd "$(dirname "$0")/.."

quick=false
ui=false
for arg in "$@"; do
    case $arg in
    --quick) quick=true ;;
    --ui) ui=true ;;
    *)
        echo "usage: $0 [--quick] [--ui]" >&2
        exit 2
        ;;
    esac
done

unset DOCKER_HOST
unset PENGUIN_MAIL_GOOGLE_CLIENT_ID PENGUIN_MAIL_GOOGLE_CLIENT_SECRET PENGUIN_MAIL_MICROSOFT_CLIENT_ID
unset XDG_CONFIG_HOME XDG_DATA_HOME XDG_STATE_HOME XDG_CACHE_HOME
export DOCKER_CONTEXT=default
run=(nice -n 19 ionice -c2 -n7)

scope=(--workspace)
if $quick; then
    export DOCKER_HOST=unix:///nonexistent
    unset DOCKER_CONTEXT
    scope=()
    while read -r dir; do
        case $dir in
        Cargo.toml | Cargo.lock | vendor | .cargo)
            scope=(--workspace)
            break
            ;;
        esac
        if [ -f "$dir/Cargo.toml" ]; then
            scope+=(-p "$(sed -n 's/^name = "\(.*\)"/\1/p' "$dir/Cargo.toml" | head -1)")
        fi
    done < <( (git diff --name-only HEAD; git ls-files -o --exclude-standard) | cut -d/ -f1 | sort -u)
    if [ ${#scope[@]} -eq 0 ]; then
        echo "gate --quick: no uncommitted changes to a crate"
        exit 0
    fi
    echo "gate --quick: ${scope[*]}"
fi

bus=$(mktemp)
copy=
trap 'rm -f "$bus" ${copy:+"$copy"}' EXIT
cat >"$bus" <<'XML'
<busconfig>
  <type>session</type>
  <listen>unix:tmpdir=/tmp</listen>
  <policy context="default">
    <allow send_destination="*"/>
    <allow receive_sender="*"/>
    <allow own="*"/>
  </policy>
</busconfig>
XML

GDK_BACKEND=x11 "${run[@]}" dbus-run-session --config-file="$bus" -- \
    xvfb-run -a -s "-screen 0 1920x1080x24" cargo test "${scope[@]}"
rust=$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)
if ! cargo "+$rust" clippy --version >/dev/null 2>&1; then
    rustup toolchain install "$rust" --profile minimal --component clippy
fi
"${run[@]}" cargo "+$rust" clippy "${scope[@]}" --all-targets -- -D warnings
if $ui; then
    copy=scripts/a11y-names.arch.sh
    sed 's#/usr/libexec/#/usr/lib/#' scripts/a11y-names.sh >"$copy"
    "${run[@]}" bash "$copy"
fi
