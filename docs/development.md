# Development

## What is where

| Folder | Contents |
|---|---|
| `core` | The picture engine and the files the two programs share |
| `studio` | `trscreen.exe`, the editor, made with [egui](https://github.com/emilk/egui) |
| `player` | `trscreen-player.exe`, the small program that keeps running |
| `windows` | The installer and its tests |
| `docs` | This site, made with VitePress |
| `tools` | Scripts for releases |

## Build

It builds on macOS and Linux for Windows. You need [Rust](https://rustup.rs), mingw-w64 and the Windows target:

```sh
rustup target add x86_64-pc-windows-gnu
./verify.sh                 # format, lint, tests, and the Windows programs
windows/test-install.sh     # the installer with stand-ins for Windows; needs PowerShell (pwsh)
```

Use a current mingw-w64, such as the one in Homebrew or Ubuntu 26.04. With the older one in Ubuntu 24.04 everything builds, but the programs crash when they start.

The programs end up in `target-win/x86_64-pc-windows-gnu/release/`.

To try the editor on macOS or Linux, without a cooler: `cargo run --release -p trscreen`.

`cargo test -p trscreen --test shots` draws pictures of the real window into `target/shots`.

The samples are drawn by a script. After changing it, run it, then the test that makes their small pictures:

```sh
uv run --with skia-python python tools/make_samples.py          # or one name; needs img2webp
SAVE_THUMBS=1 cargo test -p trscreen --test samples
uv run --with pillow python tools/make_gallery.py                # docs/public/samples.webp
```

The icon is `studio/assets/icon.svg`, with `icon-small.svg` for 16 and 24 pixels. `icon.ico` and `icon.png` are made from them.

## This site

```sh
npm --prefix docs ci
npm --prefix docs run dev
```

## Make a release

1. Set the new version in the three `Cargo.toml` files and run `cargo check`.
2. Update the file name in the README and the install guide, and write `docs/releases/vX.Y.Z.md`.
3. Run `python3 tools/check_version.py vX.Y.Z`.
4. Push a tag `vX.Y.Z`. GitHub builds, tests and publishes the download from that commit.
