# Make a look

A *look* is one picture or animation with everything you put on top. You can keep as many as you like and switch between them.

## The short version

1. Click one of the **Samples** on the left, or drop a video, GIF or picture on the window.
2. Change what you like: click a text to edit it, or add a clock with **Clock and date** and drag it where you want it.
3. Press **Show on cooler**.

Everything is saved as you go.

![Open TRscreen with the Reactor sample open](/editor.png)

## Samples

Ten animated screens come with the program. Clicking one under **Samples** adds a copy to your looks, so you can change it without losing the original.

![The ten samples](/samples.webp)

| Sample | Shows |
|---|---|
| **Reactor**, **Monitor**, **Data core**, **Radar** | CPU load, graphics card temperature, memory |
| **Circuit** | CPU load |
| **Spectrum** | CPU load, clock, graphics card load |
| **Memory**, **Wafer**, **Hex grid**, **Tunnel** | Clock and date |

The numbers are live. The graphs, bars and codes around them are decoration. They use the font **Chakra Petch**, which you can also pick for your own texts.

## Add a file

Drop it on the window, or click **Video, GIF or picture** on the left. A video longer than a minute opens **Which part?**, where you choose what to use. Short parts loop best.

![The Which part? window with a start slider and lengths of 10, 30 and 60 seconds](/which-part.png)

If you have TRCC, its themes are listed under **From TRCC**. Clicking one adds a copy to your looks.

## The picture

- **Drag** it to move it, **scroll** to zoom, and **double-click** to centre it.
- **Fill, Fit, Stretch** decide what happens when the shape doesn't match the screen.
- **Turn** and **Mirror** help if your cooler is mounted another way.
- **Colour** has brightness, contrast, saturation and warmth.
- **Motion** has the speed, and what happens at the end: **Restart**, **Go back** (forwards, then backwards) or **Blend** (fade into the start).
- **Pictures per second:** fewer means less work for the PC.

To use only part of an animation, drag the two ends of the strip under the picture. **Use all** brings the rest back.

## Words, clock and readings

Under **Add** on the right:

| Button | Shows |
|---|---|
| **Text** | Your own words |
| **Clock**, **Date** | The time and date, in several styles |
| **CPU** | Processor load |
| **Memory** | Memory in use |
| **Graphics** | Temperature or load of the graphics card. The load is that of the 3D engine, as in Task Manager. |

**Ready-made** adds a finished arrangement: **Big clock**, **Clock and date** or **Stats**.

Click a text to change its font, size, colour, opacity and edge. Drag it to move it, and drag its corner to resize it. You can use up to 8 live texts in one look.

There's no CPU temperature. Windows only gives that to programs with their own kernel driver, and that's too much for a small screen.

## Send it

**Show on cooler** prepares the look and shows it. If you change it afterwards, the button says **Update cooler**. You can then close Open TRscreen, because the [player](/player) carries on by itself.

## Keys

| Key | Does |
|---|---|
| `Ctrl+O` | Add a file |
| `Ctrl+Enter` | Show on cooler |
| `Ctrl+Z`, `Ctrl+Y` | Undo, redo |
| `Ctrl+D` | Duplicate the selected text |
| `Space` | Play or pause the preview |
| Arrow keys | Move the selected text, with `Shift` in bigger steps |
| `Delete` | Delete the selected text |

## Where looks are kept

In `%LOCALAPPDATA%\TRscreen\Looks`, one folder each. A deleted look can come back for 30 days: delete the file called `deleted` in its folder and restart Open TRscreen.

## From a script

This adds a file and shows it without opening a window:

```powershell
& "$env:ProgramFiles\TRscreen\trscreen.exe" --send "C:\Pictures\rain.gif"
```
