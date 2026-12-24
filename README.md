<img src="zest/icon/zest.svg" width="96" alt="Zest icon: an orange slice">

# Zest

Zest is a code editor for Linux: [Zed](https://github.com/zed-industries/zed) 1.33.0 with a floating card layout, in the style of the [Kuana editor](https://github.com/berkayakin/kuana-editor).

It is a personal build. It is not a product of Zed Industries or of the Kuana project.

![Zest with the left bar and the Git panel, dark theme](zest/pictures/left-bar.png)

![Zest with the buttons in the title bar, light theme](zest/pictures/title-bar.png)

## What is different from Zed

- **Card layout:** panels, editor and terminal are separate rounded cards. The tabs join their card.
- **Panel buttons:** in a left bar, in the title bar, or in the status bar.
- **Run selector:** a menu with the last tasks, the task list and the debugger.
- **Search Everywhere:** files, symbols, commands and text in one dialog (Shift, Shift).
- **Local history:** Zest keeps copies of your files, also without Git.
- **Test list, colour picker, push dialog** and a list of Git remotes.
- **Classic layout:** one setting brings back the layout of Zed.

[zest/CHANGELOG.md](zest/CHANGELOG.md) has the full list.

## Build and install

There are no ready-made packages. You build Zest from the source, on Linux only.

You need [rustup](https://rustup.rs), `rsvg-convert` (librsvg) and about 10 GB of free disk space. A full build took 19 minutes on an 8-core laptop.

```sh
git clone https://github.com/debparth/zest.git zest/src
cd zest/src
script/linux          # installs the system packages that Zed needs (uses sudo)
zest/build.sh         # the build output goes to ../target
zest/install.sh       # installs for your user only
zest                  # starts the editor
```

`~/.local/bin` must be in your `PATH`. Zest does not change an installed Zed: it has its own settings folder, `~/.config/zest`.

To update, get the new source and run `zest/build.sh` and `zest/install.sh` again. Your settings stay.

## Settings

| Setting | Values |
|---|---|
| `ui_layout` | `floating`, `classic` |
| `panel_buttons` | `left_bar`, `title_bar`, `status_bar` |
| `ui_edge_light` | `true`, `false`: a soft light on the card edges |

You can also change them in the Settings window.

## Development

- `main` is the only branch. Its first commit is the source of Zed 1.33.0; all later commits are the changes for Zest.
- [zest/README.md](zest/README.md) has the scripts and the rule for changes to the interface.
- [README-ZED.md](README-ZED.md) is the original README of Zed.

## License

The same as Zed: mainly GPL-3.0-or-later, with some Apache-2.0 parts. See [LICENSE-GPL](LICENSE-GPL) and [LICENSE-APACHE](LICENSE-APACHE).
