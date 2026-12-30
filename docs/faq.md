# FAQ

## Which coolers work?

Only the 320×240 screen of the Thermalright Frozen Warframe (`0402:3922`). [Check yours](/getting-started#will-it-work-with-my-cooler). For others, look at [thermalright-trcc-linux](https://github.com/Lexonight1/thermalright-trcc-linux), which knows many more.

## Do I have to uninstall TRCC?

No. The installer only stops it from starting with Windows. You can still open it: Open TRscreen lets go of the screen and takes it back when TRCC closes. You can also uninstall TRCC, because the installer keeps a copy of its ffmpeg.

## Can I use my TRCC themes?

Yes. They're listed under **From TRCC**, and `.zt` files can be dropped on the window.

## Will it cost me frames in games?

It's built not to. The animation holds still while a game fills the screen, and the player stays on the efficiency cores if your processor has them. In Cyberpunk 2077's benchmark, the frame rate was the same with the player on and off. [The numbers](/player#in-a-game).

## Is it safe with anti-cheat?

It only looks at the size and style of the window in front. It doesn't open the game, read its memory or draw over it, and it brings no driver. No anti-cheat maker has checked it.

## Why does the player need administrator rights?

The screen is driven with direct storage commands over USB, and Windows allows those only to administrators. The editor runs without them. The player's file is in `C:\Program Files`, where normal programs can't replace it.

## Why is there no CPU temperature?

Windows only gives it to programs that bring their own kernel driver. That's too much for a small screen.

## Can it damage the cooler?

It only sends pictures, as TRCC does, and never writes to the cooler's own memory. When it's not running, the cooler shows its own logo again.

## Is there a Mac or Linux version?

The editor runs there [from source](/development) as a preview. Only Windows can send to the cooler.

## Does it collect data?

No. There's no account, no telemetry and no update check. Open TRscreen doesn't contact the internet.
