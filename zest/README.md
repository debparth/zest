# Zest

Zed with a floating card layout in the style of the Kuana editor. It installs next to a packaged Zed and uses its own settings folder (`~/.config/zest`).

- `build.sh`: optimised build (needs 10 GB free disk). `check.sh <crate>...`: fast type check. `install.sh`: install or update for this user; keeps existing settings.
- Build output goes to `../target`, next to the repository.
- Settings: `ui_layout` = `classic` | `floating`; `panel_buttons` = `status_bar` | `left_bar` | `title_bar`. Default settings: `settings.json`. Theme: `kuana-ember.json`.
- `icon/`: app icon, its generator `make.py`, and the other candidates.
- `update.sh`: get the newest release from GitHub. `package.sh`: make the release package (used on GitHub).
- `update/`: the automatic update to new Zed versions. `run.sh <tag>` does merge, conflicts, compile check and log; `test.sh` runs the tests; `request`: write a Zed version in it and push, to start an update of that version.
- [FORK.md](FORK.md): each change in a Zed file, its reason, and the rules for conflicts. **Update its map when you change one more Zed file** (`update/check-map.sh`). [UPDATES.md](UPDATES.md): log of the updates.
- What changed in each round: [CHANGELOG.md](CHANGELOG.md).

Rule for the code: `classic` must look the same as the original Zed. Gate each visual change with `FloatingLayout::get(cx)`, or `ui::card_radius(cx)` in crates below `workspace`.
