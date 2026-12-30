# The player

`trscreen-player.exe` is the only part that keeps running. It's 0.3 MB, starts when you sign in, and sends finished pictures to the cooler. It decodes nothing, because the editor prepared everything.

## While you play

When a game or video fills the screen, the player **holds the animation still**. The clock and readings go on. A second or two after you leave the game, the animation continues.

To change that for a look, go to **Motion → While a game or video fills the screen** and choose **Keep playing**.

It only checks the size and style of the window in front. It never touches the game.

## How much it uses

Measured on an i9-14900K with Windows 11, with the samples playing:

| | Processor, share of one core | Memory |
|---|---|---|
| Animation playing | about 0.4 % | 24 to 30 MB |
| **A game fills the screen** | **about 0.04 %** | **6 MB** |

- **On the desktop** it keeps short animations in memory, up to 32 MB of pictures, because reading them from the disk each time would be more work.
- **When a game starts** it gives that memory back, and wakes up only a few times a second.
- On processors with efficiency cores, it stays on those.
- It loads no library of the graphics card's maker. NVIDIA's alone would add 23 MB. The numbers come from Windows.

### In a game

Cyberpunk 2077's built-in benchmark at 4K, on an i9-14900K and an RTX 3080 Ti:

| | Average | Lowest |
|---|---|---|
| Player on, two runs | 109.8 and 109.5 fps | 96.2 and 96.1 fps |
| Player off, two runs | 109.7 and 109.4 fps | 96.0 and 96.3 fps |

The difference is smaller than between two runs of the same kind.

## The screen and other programs

- The screen returns to its own logo after 2 to 3 seconds without a picture, so the player sends one at least once a second.
- Only one program can use the screen. If you open TRCC, the player lets go, and takes the screen back when TRCC closes.
- After sleep or unplugging, it finds the screen again by itself.

## If something is wrong

The top of the Open TRscreen window shows the state, for example **Cooler connected** or **Cooler screen not found**. The player writes problems to `C:\Program Files\TRscreen\trscreen.log`. See also [troubleshooting](/troubleshooting).
