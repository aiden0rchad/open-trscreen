# Contributing

Thanks for helping.

## Before opening an issue

Search existing issues and the [documentation](https://aiden0rchad.github.io/open-trscreen/). Look over screenshots and logs for private details before you attach them. Report security problems privately, as described in [SECURITY.md](SECURITY.md).

## Pull requests

Keep changes small, and say what you tested and on which cooler. "Not tested on a cooler" is fine if you say so. Run:

```sh
./verify.sh                    # the programs
windows/test-install.sh        # after changes to the installer
npm --prefix docs run build    # after changes to the documentation
```

The [development guide](https://aiden0rchad.github.io/open-trscreen/development) explains the setup. Please keep these rules:

- Open TRscreen never writes to the cooler's own memory.
- The player stays small: it decodes nothing, and does as little as possible while a game runs.
- It never touches a game, and brings no driver.
- The player trusts nothing in the file it reads, because it runs as administrator.
