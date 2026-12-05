# Building mend

mend builds only from source. It depends on a fork of [edtui](https://github.com/preiter93/edtui)
whose changes are not yet contributed upstream, so mend and the fork are cloned side by side, in
the same parent folder, with the fork's `mend` branch checked out:

```
src/
├── mend/     https://github.com/adn770/mend.git, branch main
└── edtui/    https://github.com/adn770/edtui.git, branch mend
```

The [build script](#the-build-script) does all of this in one command. The rest of this page is
the same route by hand.

## The tools

- `git`;
- Rust 1.89 or newer, with `cargo` and `rustc`, best installed with [rustup](https://rustup.rs);
- a C compiler, `cc`, used by some dependencies.

**macOS**: the Xcode command line tools give `git` and `cc`, then rustup gives Rust:

```sh
xcode-select --install
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Arch Linux and derivatives**:

```sh
sudo pacman -S --needed base-devel git rustup
rustup default stable
```

**Debian, Ubuntu and derivatives**: their packaged `rustc` is usually older than mend needs, so
install Rust with rustup:

```sh
sudo apt install build-essential git curl
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

**Other systems**: install `git` and a C compiler with the system's package manager, and Rust
with rustup.

An older Rust installed with rustup is brought up to date with `rustup update`.

## Cloning

In the parent folder of your choice (here `~/src`):

```sh
cd ~/src
git clone https://github.com/adn770/mend.git
git clone -b mend https://github.com/adn770/edtui.git
```

## Building and installing

```sh
cd ~/src/mend
cargo build --release --locked
cp target/release/mend ~/.local/bin/
```

Any folder on your `PATH` will do instead of `~/.local/bin`. When the folder is not on `PATH`
yet, add it in your shell profile:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

## Updating

Bring both clones up to date, each on its branch, then build and copy the binary again:

```sh
cd ~/src/mend && git switch main && git pull --ff-only
cd ~/src/edtui && git switch mend && git pull --ff-only
cd ~/src/mend && cargo build --release --locked
cp target/release/mend ~/.local/bin/
```

## The build script

`scripts/build.sh` follows the route above. It runs from a checkout, or straight from GitHub:

```sh
/bin/sh -c "$(curl -fsSL \
    https://raw.githubusercontent.com/adn770/mend/main/scripts/build.sh)"
```

Options go after `--`, for example:

```sh
/bin/sh -c "$(curl -fsSL \
    https://raw.githubusercontent.com/adn770/mend/main/scripts/build.sh)" \
    -- --dir ~/code
```

What it does:

- checks the tools first; every one missing or too old is listed in one message with how to get
  it on your system, and the script stops: it never installs a tool, nor uses `sudo`;
- puts the clones in the parent folder: `--dir`, else the parent of the checkout the script runs
  from, else `~/src`; a `mend` or `edtui` folder there that holds something other than the clone
  stops it before it does anything;
- clones what is missing, and refreshes an existing clone: it fetches, then fast-forwards the
  clone only when it is on its branch (`main`, `mend`) with no uncommitted change; otherwise it
  leaves the clone as it is with a warning, and builds with what is there;
- prints its plan and, when run in a terminal, waits for RETURN (ctrl+c stops it, doing nothing);
- builds with `cargo build --release --locked` and copies `target/release/mend` into the first
  of `~/bin`, `~/.local/bin`, `~/.cargo/bin` that exists and is on `PATH`, else the first that
  exists, else a new `~/.local/bin`, and prints the line that adds that folder to `PATH` when it
  is not there.

| Option | Effect |
|---|---|
| `--dir <folder>` | parent folder of the clones |
| `--bin-dir <folder>` | folder the binary is copied into |
| `--no-refresh` | do not fetch or fast-forward existing clones |
| `--no-install` | build only, copy nothing |
| `--yes` | do not wait for RETURN |
| `--help` | print the options |
