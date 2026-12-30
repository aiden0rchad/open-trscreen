# Install

## Will it work with my cooler?

It's made for the **Thermalright Frozen Warframe** with the 320×240 screen, on **64-bit Windows**. It has been tested on that cooler with Windows 11.

To be sure, open Device Manager and look under **Disk drives** for a name with `USBLCD` and `USB PRC System`. Other Thermalright screens use other commands and sizes, and aren't supported.

## Install

1. Download **Open-TRscreen-1.0.0-windows-x64.zip** from the [latest release](https://github.com/aiden0rchad/open-trscreen/releases/latest).
2. Right-click the ZIP and choose **Extract All**. Don't run it from inside the ZIP.
3. Double-click **Install Open TRscreen.cmd** and allow the change.
4. Start **Open TRscreen** from the Start menu.

::: details Windows shows a warning
If it says **The publisher could not be verified**, choose **Run** if you trust the download.

The programs aren't code-signed, so SmartScreen may say it doesn't know them. If you trust the download, choose **More info → Run anyway**. You can compare the file with `SHA256SUMS` from the release first, in PowerShell:

```powershell
Get-FileHash .\Open-TRscreen-1.0.0-windows-x64.zip
```

You can also [build it yourself](/development).

If the message comes from **Smart App Control**, a single program can't be allowed. Open TRscreen then only works with Smart App Control turned off. That makes Windows less strict about every program, so decide whether it's worth it to you.
:::

::: details What the installer does
- Copies the programs to `C:\Program Files\TRscreen`.
- Adds a task called **TRscreen**, which starts the player when you sign in. It runs as administrator, because Windows only allows that for direct commands to the screen.
- Turns off TRCC's automatic start and closes TRCC. It doesn't uninstall TRCC.
- Adds a Start menu entry.

If an update can't reach the cooler, the version from before comes back by itself.

Prefer to do it by hand? Open PowerShell as administrator in the unzipped folder and run:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```
:::

Sign in to Windows with an administrator account when you install. If you enter another account's password in the prompt, Open TRscreen is set up for that account.

## Videos need ffmpeg

GIF, WebP, PNG, JPG and TRCC's `.zt` themes work right away. For MP4, MOV, MKV or WebM, Open TRscreen uses `ffmpeg`. If TRCC is installed, its copy is used. Otherwise run this once and start Open TRscreen again:

```powershell
winget install Gyan.FFmpeg
```

## Update

Download the new version and install it the same way. Your looks stay, and what's playing keeps playing.

## Remove, or go back to TRCC

In PowerShell as administrator:

```powershell
powershell -ExecutionPolicy Bypass -File "$env:ProgramFiles\TRscreen\install.ps1" -Undo
```

If TRCC is installed, it starts with Windows again. Your looks stay in `%LOCALAPPDATA%\TRscreen` until you delete that folder.

Next: [make a look](/looks).
