#!/bin/sh
# Clones mend and its edtui fork side by side, checks the tools, refreshes existing clones safely,
# builds and installs mend (D077). POSIX sh: runs from a checkout or straight from GitHub:
#
#   /bin/sh -c "$(curl -fsSL https://raw.githubusercontent.com/adn770/mend/main/scripts/build.sh)"
#
# For testing only, these environment variables replace what the script would otherwise use:
#   MEND_BUILD_MEND_URL    the URL mend is cloned from
#   MEND_BUILD_EDTUI_URL   the URL the edtui fork is cloned from
#   MEND_BUILD_OS_RELEASE  the path of /etc/os-release, read for the install hints

set -u

MIN_RUST_MAJOR=1
MIN_RUST_MINOR=89
MIN_RUST="$MIN_RUST_MAJOR.$MIN_RUST_MINOR"

MEND_URL=${MEND_BUILD_MEND_URL:-https://github.com/adn770/mend.git}
EDTUI_URL=${MEND_BUILD_EDTUI_URL:-https://github.com/adn770/edtui.git}
OS_RELEASE=${MEND_BUILD_OS_RELEASE:-/etc/os-release}

usage() {
    cat <<'EOF'
Usage: build.sh [options]

Clones mend and the edtui fork side by side, refreshes existing clones,
builds mend and installs it.

Options:
  --dir <folder>      parent folder of the clones (default: the parent of the
                      checkout this script runs from, else $HOME/src)
  --bin-dir <folder>  folder to install mend in (default: the first of
                      $HOME/bin, $HOME/.local/bin, $HOME/.cargo/bin on PATH)
  --no-refresh        do not fetch or fast-forward existing clones
  --no-install        build only, install nothing
  --yes               do not wait for RETURN before acting
  --help              print this help
EOF
}

# Every message of the script begins "build.sh: ".
say() {
    printf 'build.sh: %s\n' "$1" >&2
}

# A failure: one message, then exit 1.
fail() {
    say "$1"
    exit 1
}

usage_error() {
    say "$1"
    usage >&2
    exit 2
}

warn() {
    say "warning: $1"
}

# ---- options

dir=
bin_dir=
refresh=1
install=1
yes=0
while [ $# -gt 0 ]; do
    case $1 in
    --dir | --bin-dir)
        [ $# -ge 2 ] && [ -n "$2" ] || usage_error "$1 needs a folder"
        if [ "$1" = --dir ]; then dir=$2; else bin_dir=$2; fi
        shift 2
        ;;
    --no-refresh) refresh=0; shift ;;
    --no-install) install=0; shift ;;
    --yes) yes=1; shift ;;
    --help) usage; exit 0 ;;
    *) usage_error "unknown option: $1" ;;
    esac
done

# Checked here: under set -u an unset HOME would stop the script with the shell's own message.
[ -n "${HOME:-}" ] || fail "HOME is not set"

# ---- the tools

# Prints the hints that get the missing tools on this system.
system_hints() {
    system=other
    if [ -r "$OS_RELEASE" ]; then
        ids=$(sed -n -e 's/^ID=//p' -e 's/^ID_LIKE=//p' "$OS_RELEASE" | tr -d "\"'")
        for id in $ids; do
            case $id in arch) system=arch ;; esac
        done
        if [ "$system" = other ]; then
            for id in $ids; do
                case $id in debian | ubuntu) system=debian ;; esac
            done
        fi
    elif [ "$(uname -s)" = Darwin ]; then
        system=macos
    fi
    rustup="curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    case $system in
    arch)
        printf '  sudo pacman -S --needed base-devel git rustup\n'
        printf '  rustup default stable\n'
        ;;
    debian)
        printf '  sudo apt install build-essential git curl\n'
        printf '  %s   (rustup: the rustc of apt is usually older than %s)\n' "$rustup" "$MIN_RUST"
        ;;
    macos)
        printf '  xcode-select --install\n'
        printf '  %s   (rustup)\n' "$rustup"
        ;;
    *)
        printf '  install git and a C compiler with the system package manager\n'
        printf '  %s   (rustup)\n' "$rustup"
        ;;
    esac
}

# Succeeds when the version (like 1.90.0 or 1.90.0-nightly) is at least the minimum.
rust_recent_enough() {
    version=${1%%-*}
    major=${version%%.*}
    rest=${version#*.}
    minor=${rest%%.*}
    case $major$minor in '' | *[!0-9]*) return 1 ;; esac
    [ "$major" -gt "$MIN_RUST_MAJOR" ] ||
        { [ "$major" -eq "$MIN_RUST_MAJOR" ] && [ "$minor" -ge "$MIN_RUST_MINOR" ]; }
}

problems=
missing=0
outdated=0
for tool in git cargo rustc cc; do
    if ! command -v "$tool" >/dev/null 2>&1; then
        problems="$problems
  - $tool is missing"
        missing=1
    fi
done
if command -v rustc >/dev/null 2>&1; then
    rust_version=$(rustc --version 2>/dev/null | awk '{ print $2 }')
    if [ -z "$rust_version" ]; then
        problems="$problems
  - rustc did not report its version"
        outdated=1
    elif ! rust_recent_enough "$rust_version"; then
        problems="$problems
  - rustc $rust_version is older than $MIN_RUST"
        outdated=1
    fi
fi
if [ -n "$problems" ]; then
    {
        printf 'build.sh: cannot build mend, nothing was done:%s\n' "$problems"
        printf 'To get them:\n'
        [ "$missing" = 1 ] && system_hints
        [ "$outdated" = 1 ] && printf '  rustup update\n'
    } >&2
    exit 1
fi

# ---- where

case $0 in
*/build.sh | build.sh)
    if [ -z "$dir" ] && [ -f "$0" ]; then
        case $0 in */*) script_dir=${0%/*} ;; *) script_dir=. ;; esac
        # Only a script in a checkout's scripts/ folder names a parent; a lone copy does not.
        if [ -e "$script_dir/../.git" ]; then
            dir=$(cd "$script_dir/../.." && pwd) || fail "cannot find the folder of $0"
        fi
    fi
    ;;
esac
[ -n "$dir" ] || dir=$HOME/src
case $dir in /*) ;; *) dir=$(pwd)/$dir ;; esac

# GitHub serves a repository under several URLs: they name the same clone.
same_repository() {
    [ "$(normalize_url "$1")" = "$(normalize_url "$2")" ]
}

normalize_url() {
    printf '%s\n' "$1" | sed -e 's|^git@github\.com:|https://github.com/|' \
        -e 's|^ssh://git@github\.com/|https://github.com/|' -e 's|/*$||' -e 's|\.git$||'
}

# Prints "clone" or "refresh" for the folder, or stops when it holds something else.
classify() {
    folder=$1
    url=$2
    if [ ! -e "$folder" ] && [ ! -L "$folder" ]; then
        echo clone
    elif [ -e "$folder/.git" ] &&
        origin=$(git -C "$folder" remote get-url origin 2>/dev/null) &&
        same_repository "$origin" "$url"; then
        echo refresh
    else
        fail "$folder is not a clone of $url; move it away or choose another --dir"
    fi
}

mend_action=$(classify "$dir/mend" "$MEND_URL") || exit 1
edtui_action=$(classify "$dir/edtui" "$EDTUI_URL") || exit 1

on_path() {
    case :$PATH: in *:"$1":*) return 0 ;; esac
    return 1
}

# The first existing folder on PATH, else the first existing one, else a new ~/.local/bin.
if [ -z "$bin_dir" ]; then
    first_existing=
    for d in "$HOME/bin" "$HOME/.local/bin" "$HOME/.cargo/bin"; do
        [ -d "$d" ] || continue
        if on_path "$d"; then bin_dir=$d; break; fi
        [ -n "$first_existing" ] || first_existing=$d
    done
    [ -n "$bin_dir" ] || bin_dir=${first_existing:-$HOME/.local/bin}
fi
case $bin_dir in /*) ;; *) bin_dir=$(pwd)/$bin_dir ;; esac

# ---- the plan

describe() {
    name=$1 action=$2 url=$3 branch=$4
    if [ "$action" = clone ]; then
        printf '  %-6s clone %s into %s, branch %s\n' "$name" "$url" "$dir/$name" "$branch"
    elif [ "$refresh" = 1 ]; then
        printf '  %-6s refresh %s, branch %s\n' "$name" "$dir/$name" "$branch"
    else
        printf '  %-6s use %s as it is, branch %s expected\n' "$name" "$dir/$name" "$branch"
    fi
}

printf 'build.sh will:\n'
printf '  parent folder: %s\n' "$dir"
describe mend "$mend_action" "$MEND_URL" main
describe edtui "$edtui_action" "$EDTUI_URL" mend
printf '  build: cargo build --release --locked in %s\n' "$dir/mend"
if [ "$install" = 1 ]; then
    printf '  install: %s/mend\n' "$bin_dir"
else
    printf '  install: nothing\n'
fi

if [ "$yes" = 0 ] && [ -t 0 ]; then
    trap 'printf "\n"; fail "stopped, nothing was done"' INT
    printf 'Press RETURN to go on, ctrl+c to stop: '
    if ! read -r _; then
        printf '\n'
        fail "stopped, nothing was done"
    fi
    trap - INT
fi

# ---- clone and refresh

mkdir -p "$dir" 2>/dev/null && [ -d "$dir" ] || fail "cannot create the folder $dir"

# Fetches the clone and fast-forwards it only when that cannot lose anything; otherwise leaves it
# as it is with one warning.
refresh_clone() {
    folder=$1 branch=$2
    git -C "$folder" fetch -q origin || {
        warn "$folder left as it is: fetching origin failed"
        return 0
    }
    current=$(git -C "$folder" symbolic-ref -q --short HEAD)
    if [ "$current" != "$branch" ]; then
        warn "$folder left as it is: on branch ${current:-(detached)}, not $branch"
    elif [ -n "$(git -C "$folder" status --porcelain --untracked-files=no)" ]; then
        warn "$folder left as it is: it has uncommitted changes"
    elif ! git -C "$folder" rev-parse -q --verify "refs/remotes/origin/$branch" >/dev/null; then
        warn "$folder left as it is: origin/$branch not found"
    elif git -C "$folder" merge-base --is-ancestor "origin/$branch" HEAD; then
        : # up to date, or ahead of origin: nothing to take
    elif git -C "$folder" merge-base --is-ancestor HEAD "origin/$branch"; then
        git -C "$folder" merge -q --ff-only "origin/$branch" ||
            warn "$folder left as it is: the fast-forward to origin/$branch failed"
    else
        warn "$folder left as it is: $branch and origin/$branch have diverged"
    fi
}

act() {
    name=$1 action=$2 url=$3 branch=$4
    if [ "$action" = clone ]; then
        git clone -q -b "$branch" "$url" "$dir/$name" || fail "cannot clone $name from $url"
    elif [ "$refresh" = 1 ]; then
        refresh_clone "$dir/$name" "$branch"
    fi
}

act mend "$mend_action" "$MEND_URL" main
act edtui "$edtui_action" "$EDTUI_URL" mend

# ---- build and install

(cd "$dir/mend" && cargo build --release --locked) ||
    fail "the build failed (cargo build --release --locked in $dir/mend)"

[ "$install" = 1 ] || exit 0

built=$dir/mend/target/release/mend
next=$bin_dir/.mend.new.$$
mkdir -p "$bin_dir" 2>/dev/null && [ -d "$bin_dir" ] || fail "cannot create the folder $bin_dir"
if ! { cp "$built" "$next" && chmod 755 "$next" && mv -f "$next" "$bin_dir/mend"; }; then
    rm -f "$next"
    fail "cannot install $built into $bin_dir"
fi
printf 'Installed %s/mend\n' "$bin_dir"
if ! on_path "$bin_dir"; then
    printf '%s is not on PATH; add it in your shell profile:\n' "$bin_dir"
    printf '  export PATH="%s:$PATH"\n' "$bin_dir"
fi
