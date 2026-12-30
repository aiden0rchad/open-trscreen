# How it works

There are two programs, so that the one that always runs can be tiny:

- **The editor** decodes, crops, colours and draws. It writes finished 320×240 pictures and the shapes of the letters into one file, `current.reel`.
- **The player** reads that file, writes the clock and readings into each picture, and sends it to the screen.

A picture that's already on the screen isn't sent again, except about once a second to keep the screen awake. Reels up to 32 MB are played from memory. The player runs as administrator while the reel can be written by any of your programs, so it checks everything in the file before using it.

Pictures go to the panel as three USB storage commands with 153,600 bytes in all, in 16-bit colour. The panel can also store pictures in its own memory. Open TRscreen never writes there.
