<div align="center">

<img src="zest/icon/zest.svg" width="112" alt="Zest icon: an orange slice">

# Zest

**The Zed editor, with floating cards.**

A code editor for Linux, built on [Zed](https://github.com/zed-industries/zed), with a look inspired by [Kuana](https://github.com/berkayakin/kuana-editor).

[What is new](#what-zest-adds) · [Install](#install) · [Questions](#questions) · [Credits](#credits)

<img src="zest/pictures/demo.gif" alt="Video of Zest: Search Everywhere, test list, local history, Zen mode, the three layouts and four themes">

</div>

Zest keeps the editor of Zed: its language servers, extensions, Git, debugger and agent panel. It changes the interface around it and adds some tools.

**Zed extensions and themes work in Zest.** Install them from the Extensions page, as in Zed.

## What Zest adds

### Three layouts

<table>
<tr>
<td width="33%"><img src="zest/pictures/left-bar.png" alt="Cards with the panel buttons in a left bar, dark theme"><br><b>Cards, left bar</b><br>The default. Panels, editor and terminal are separate rounded cards.</td>
<td width="33%"><img src="zest/pictures/title-bar.png" alt="Cards with the panel buttons in the title bar, light theme"><br><b>Cards, title bar</b><br>The same cards. The panel buttons are at the top, so the code gets more width.</td>
<td width="33%"><img src="zest/pictures/classic.png" alt="The classic layout, dark theme"><br><b>Classic</b><br>The layout of Zed, with the buttons in the status bar.</td>
</tr>
</table>

Change the layout in the [settings](#settings). No restart is necessary.

### More tools

<table>
<tr>
<td width="50%"><img src="zest/pictures/search-everywhere.png" alt="Search Everywhere dialog"><br><b>Search Everywhere</b><br>Files, symbols, commands and text in one dialog. Press Shift two times.</td>
<td width="50%"><img src="zest/pictures/local-history.png" alt="Local history panel with a comparison"><br><b>Local history</b><br>Zest keeps copies of your files, also without Git. Compare and restore them.</td>
</tr>
<tr>
<td><img src="zest/pictures/test-list.png" alt="Test list panel"><br><b>Test list</b><br>All tests of the project with their results. Run all, or run or debug one.</td>
<td><img src="zest/pictures/push.png" alt="Push dialog"><br><b>Push dialog</b><br>See the commits and the changed files before you push.</td>
</tr>
</table>

Also: a run menu with your last tasks, a colour picker for style sheets, and a list of Git remotes.

### Your themes work

The cards take their colours from the theme. Zest also brings its own dark theme, Kuana Ember.

<img src="zest/pictures/themes.png" alt="The card layout in eight themes, dark and light">

The [change log](zest/CHANGELOG.md) has the full list of changes.

## Install

For Linux on a 64-bit Intel or AMD computer, with glibc 2.39 or newer (Ubuntu 24.04, Fedora 40, Arch).

1. Get `zest-linux-x86_64.tar.gz` from the [newest release](https://github.com/debparth/zest/releases/latest).
2. Unpack it and run the installer. It installs for your user only:

```sh
tar -xzf zest-linux-x86_64.tar.gz
zest/install.sh
zest               # starts the editor
```

`~/.local/bin` must be in your `PATH`.

**Update:** your settings stay. The updater needs `curl` and `jq`.

```sh
~/.local/lib/zest/update.sh           # get the newest release
~/.local/lib/zest/update.sh --timer   # do this each day
~/.local/lib/zest/update.sh --back    # go back to the version before
```

<details>
<summary><b>Build from the source</b></summary>

You need [rustup](https://rustup.rs), `rsvg-convert` (librsvg), and about 10 GB of free disk space. A full build took 19 minutes on an 8-core laptop.

```sh
git clone https://github.com/debparth/zest.git zest/src
cd zest/src
script/linux         # system packages that Zed needs (uses sudo)
CI=1 zest/build.sh   # the output goes to ../target
zest/install.sh
```

</details>

## Settings

Change them in the Settings window, or in `~/.config/zest/settings.json`:

| Setting | Values | What it does |
|---|---|---|
| `ui_layout` | `floating`, `classic` | Cards, or the layout of Zed |
| `panel_buttons` | `left_bar`, `title_bar`, `status_bar` | Where the panel buttons are (`status_bar` for the classic layout) |
| `ui_edge_light` | `true`, `false` | A soft light on the card edges |

## Questions

**Do Zed extensions work?** Yes. Zest uses the same extension registry as Zed: languages, themes, icon themes and more.

**Can I have Zed and Zest on one computer?** Yes. Zest has its own program and its own settings folder, `~/.config/zest`. It does not change your Zed.

**Can I use my Zed settings?** Yes. The format is the same. Copy what you need from `~/.config/zed/settings.json` and `keymap.json`.

**Do I need an account or AI?** No. The agent panel is the one of Zed. To hide all AI features, set `"disable_ai": true`.

**Does Zest send usage data?** Telemetry is off in the settings that Zest installs. Extensions and language servers are downloaded from the internet, as in Zed.

**What is not tested?** The Zed account (Sign In), the paid AI of Zed, and remote projects over SSH. The code for them is the code of Zed.

**Is there a version for Windows or macOS?** No, only a package for Linux on 64-bit Intel and AMD computers.

**Is it made by Zed or Kuana?** No. If you have a problem with Zest, open an issue here, not there.

## Development

**New Zed versions come in automatically.** Each Thursday, a GitHub workflow merges the newest Zed release, runs the tests and publishes a package. If there are conflicts, it opens an issue, and a person solves them.

- [zest/FORK.md](zest/FORK.md): what Zest changes in Zed, where, why, and how to solve conflicts
- [zest/UPDATES.md](zest/UPDATES.md): each update, with every decision

The first commit on `main` is the source of Zed 1.33.0. [zest/README.md](zest/README.md) has the scripts and the rule for changes to the interface.

## Credits

Zest is possible because of the work of other people:

- **[Zed](https://github.com/zed-industries/zed)** by Zed Industries and its contributors. Almost all of the code is theirs. Their original README is [README-ZED.md](README-ZED.md).
- **[Kuana](https://github.com/berkayakin/kuana-editor)** by Berkay Akın. The card layout, the two button layouts and the colours of the Kuana Ember theme follow this editor.
- **[Material Symbols](https://fonts.google.com/icons)** by Google and **[Lucide](https://lucide.dev)**: icons ([licenses](assets/icons/LICENSES)).
- **[JetBrains Mono](https://www.jetbrains.com/lp/mono/)** by JetBrains: code font ([license](assets/fonts/jetbrains-mono/JetBrainsMono-OFL.txt)).

Zest is a personal project. It is not made or supported by Zed Industries or by the Kuana project.

## License

The same as Zed: mainly GPL-3.0-or-later, with some Apache-2.0 parts. See [LICENSE-GPL](LICENSE-GPL) and [LICENSE-APACHE](LICENSE-APACHE). Kuana is available under Apache-2.0 or MIT.
