<div align="center">
  <img src="docs/public/icon.png" width="96" alt="Open TRscreen icon: a glowing screen with a play button above two gold keys">

# Open TRscreen

**Your own videos, GIFs and clock on your CPU cooler's screen, without TRCC.**

[![CI](https://github.com/aiden0rchad/open-trscreen/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/aiden0rchad/open-trscreen/actions/workflows/ci.yml)
[![Docs](https://github.com/aiden0rchad/open-trscreen/actions/workflows/docs.yml/badge.svg?branch=main)](https://aiden0rchad.github.io/open-trscreen/)
[![Release](https://img.shields.io/github/v/release/aiden0rchad/open-trscreen?display_name=tag&sort=semver&color=5b9dff)](https://github.com/aiden0rchad/open-trscreen/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-5b9dff.svg)](LICENSE)

**[Download for Windows](https://github.com/aiden0rchad/open-trscreen/releases/latest)** · [User guide](https://aiden0rchad.github.io/open-trscreen/) · [FAQ](https://aiden0rchad.github.io/open-trscreen/faq) · [Releases](https://github.com/aiden0rchad/open-trscreen/releases)

</div>

Open TRscreen replaces TRCC, the program that comes with Thermalright's screen coolers. Drop in a file, drag a clock where you want it, and press **Show on cooler**. Then close the window: only a 0.3 MB player keeps running, and it pauses the animation while you play.

![Open TRscreen with the Reactor sample open](docs/public/editor.png)

## Why I made this

Thermalright's official app, TRCC, used way too much CPU and memory just to show a small animation. So I made a lighter one.

| On my PC, showing an animation | CPU (share of one core) | Memory |
|---|---|---|
| TRCC and its helper programs | about 17 % | about 340 MB |
| Open TRscreen | about 0.4 % | 24–30 MB |

It cost me a few frames too. In Cyberpunk 2077, with the processor as the limit, TRCC took about **3 FPS off the 1 % lows** (75 instead of 78) and less than 1 FPS off the average. That's three runs each at a low resolution. At 4K, where the graphics card is the limit, I saw no difference.

## Will it work with my cooler?

It's made for the **Thermalright Frozen Warframe** with the **320×240 screen** (USB ID `0402:3922`), on 64-bit Windows. Other Thermalright screens aren't supported. [How to check yours](https://aiden0rchad.github.io/open-trscreen/getting-started#will-it-work-with-my-cooler).

## Install

1. Download **Open-TRscreen-1.0.0-windows-x64.zip** from the [latest release](https://github.com/aiden0rchad/open-trscreen/releases/latest).
2. Right-click it, choose **Extract All**, and open the new folder.
3. Double-click **Install Open TRscreen.cmd** and allow the change.
4. Start **Open TRscreen** from the Start menu.

The programs aren't code-signed, so Windows may warn you first. The [install guide](https://aiden0rchad.github.io/open-trscreen/getting-started) covers that, and explains what the installer changes.

GIFs, pictures and TRCC themes work right away. MP4 and other videos need ffmpeg. If you don't have TRCC, which includes it, run `winget install Gyan.FFmpeg` once.

## Ten screens to start with

All animated, all with live readings or a clock already in place. Click one, press **Show on cooler**, done. Or change anything you like about it.

![The ten samples: Reactor, Circuit, Monitor, Data core, Radar, Spectrum, Memory, Wafer, Hex grid and Tunnel](docs/public/samples.webp)

## What it does

- **Plays** MP4, MOV, MKV, WebM, GIF, WebP, PNG, JPG and TRCC's own `.zt` themes.
- **Adds** a clock, the date, your own words, and the load of your processor, memory and graphics card, or the card's temperature.
- **Edits** crop, zoom, rotation, colours, speed, and where the loop starts and ends.
- **Keeps** as many looks as you like, saved as you go.
- **Stays out of your games.** The animation holds still, and the player drops to 6 MB of memory and 0.04 % of one processor core. You can turn that off for each look.
- **Lets TRCC back in.** Open TRCC and the player lets go of the screen. One command [removes Open TRscreen](https://aiden0rchad.github.io/open-trscreen/getting-started#remove-or-go-back-to-trcc) and turns TRCC on again.

## Good to know

- **No CPU temperature.** Windows only gives it to programs with their own kernel driver, which is too much for a small screen.
- **The player runs as administrator,** because Windows requires that for direct commands to the screen. The editor doesn't.
- **Tested on one cooler** with Windows 11. [Tell me](https://github.com/aiden0rchad/open-trscreen/issues/new/choose) how it goes on yours.
- **Nothing is sent anywhere.** No account, no telemetry, no update checks.

## Bugs and contributions

If something doesn't work, look at [troubleshooting](https://aiden0rchad.github.io/open-trscreen/troubleshooting) or [open an issue](https://github.com/aiden0rchad/open-trscreen/issues/new/choose). PRs are welcome: [CONTRIBUTING.md](.github/CONTRIBUTING.md) has the checks to run, and the [development guide](https://aiden0rchad.github.io/open-trscreen/development) explains how to build it. Please report security problems privately, as described in [SECURITY.md](.github/SECURITY.md).

If you like it, you can [buy me a coffee](https://www.buymeacoffee.com/aiden0rchad).

## License

[MIT](LICENSE). Parts by others keep their own licenses, listed in the [third-party notices](docs/THIRD_PARTY_NOTICES.md). The screen's commands were learned from [thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux), which also supports many other coolers.

This is an unofficial hobby project, not connected with or endorsed by Thermalright.
