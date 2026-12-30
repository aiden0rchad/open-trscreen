# Troubleshooting

The top of the Open TRscreen window shows what's going on with the cooler. More detail is in `C:\Program Files\TRscreen\trscreen.log`.

## The cooler

**"Cooler screen not found".** Check the USB cable between the cooler and the motherboard, and that yours is [the supported screen](/getting-started#will-it-work-with-my-cooler).

**"TRCC is open and using the screen".** Close TRCC, also in the notification area. Only one program can use the screen.

**"Player is not running".** Press **Start** beside it, or sign out and in again.

**"Player is not installed".** Run **Install Open TRscreen.cmd** from the download.

**The cooler shows its own logo.** Nothing is sending pictures. Look at the message at the top of the window.

**The animation stops in games.** That's on purpose. [Change it for a look](/player#while-you-play) with **Keep playing**.

## Files

**"Videos need ffmpeg".** Run `winget install Gyan.FFmpeg`, then start Open TRscreen again. GIFs and pictures work without it.

**A video can't be read.** Open **Details** in the message to see the reason. Often the file is incomplete. Try whether it plays in another program.

**Graphics shows no temperature.** The number comes from Windows, and some cards or drivers don't report it, for example the graphics built into processors. If Task Manager shows no temperature under **Performance → GPU**, Open TRscreen can't either. It has only been tested with an NVIDIA card.

## Installing

**Nothing happens, or the window closes at once.** Extract the whole ZIP first, then start **Install Open TRscreen.cmd** from the new folder.

**Windows blocks it.** See [the warnings and what they mean](/getting-started#install).

**"The new player did not reach the cooler".** Everything is back as it was. Close TRCC, replug the cooler's USB cable or restart the PC, and install again.

**It's installed for the wrong user.** If you entered another account's password during the install, Open TRscreen belongs to that account. Remove it, sign in with an administrator account and install again.

## Still stuck?

[Open an issue](https://github.com/aiden0rchad/open-trscreen/issues/new/choose) with what you did, what happened, your cooler and the end of the log file.
