# What Zest changes in Zed, and why

Read this file before you solve a merge conflict. It is for people and for the AI agent of the weekly update (off now).

- [UPDATES.md](UPDATES.md): each update to a new Zed version, with every conflict and how it was solved.
- [CHANGELOG.md](CHANGELOG.md): what changed in each round of work on Zest.

**When you change a Zed file for Zest, add it to "Map" in the same commit.** `zest/update/check-map.sh` finds the files that are missing.

## Rules

1. **Start from the new Zed code.** Then put the Zest change into it again. Do not bring back old Zed code.
2. **Classic must stay Zed.** `"ui_layout": "classic"` must look the same as the original. Each visual change is behind `FloatingLayout::get(cx)`, or `ui::card_radius(cx)` in crates below `workspace`.
3. **Zed deleted the code that Zest changed:** accept the deletion. If the code moved, make the Zest change at the new place.
4. **Zed built the same feature:** keep the version of Zed. Remove ours, and its lines in this file.
5. **Texts:** "Zest" where the text means this app. Take the new text of Zed and change only the name. "Zed" stays for services and products of Zed Industries (account, plans, Zed AI, Zed Predictions, repository), the base key map "Zed", the icon theme, font names, and all identifiers that are stored or sent to a server.
6. **New code goes into our own files.** In a Zed file, add only the call. This makes conflicts rare.
7. **Imports:** after a conflict, keep an import only if the file uses it.

## Helpers that Zest uses in Zed files

If a conflict has one of these names, it is a Zest change. Keep the call.

| Helper | Defined in | Use |
|---|---|---|
| `FloatingLayout`, `FloatingLayout::panel_buttons` | `crates/workspace/src/floating_layout.rs` | Is the card layout on? Where are the panel buttons? |
| `ui::card_radius(cx)` | `crates/ui/src/styles/card_layout.rs` | `Some(radius)` in the card layout, `None` in classic |
| `ui::card_field` | same | The frame of a text field |
| `ui::panel_rule_color` | same | Colour of the lines in panels. Zed has `cx.theme().colors().border` there |
| `ui::panel_header_background` | same | Background of a panel header. Zed has `tab_bar_background` there |
| `ui::small_dialog`, `ui::dialog_strip` | same | The card of a small dialog |
| `agent::NATIVE_AGENT_NAME` | `crates/agent/src/agent.rs` | "Zest Agent". Only for the screen; the stored id stays `ZED_AGENT_ID` |

A negative margin such as `.my_neg_1()` is only for classic: `.when(ui::card_radius(cx).is_none(), |this| this.my_neg_1())`. Without this, the buttons touch the edge of the card.

## Map

The first column has paths from the top of the repository. `*` is any text.

### Our own files (Zed does not have them, so no conflicts)

If Zed changes a function that these files call, the build fails here. Change our file to the new function.

| Files | What it is |
|---|---|
| `zest/*`, `README.md`, `.github/workflows/zest-*` | Our scripts, pictures, documents and workflows |
| `crates/workspace/src/floating_layout.rs`, `crates/workspace/src/activity_bar.rs`, `crates/workspace/src/item_panel.rs`, `crates/workspace/src/run_menu.rs` | Card layout, left bar, bottom panels made from a page, run menu |
| `crates/ui/src/styles/card_layout.rs`, `crates/ui/src/components/context_menu/menu_icons.rs` | Shared shapes and colours of the cards, icons in menus |
| `crates/file_finder/src/search_everywhere.rs` | Search Everywhere |
| `crates/git_ui/src/git_dialogs.rs`, `crates/git_ui/src/local_history.rs`, `crates/git_ui/src/local_history_store.rs` | Push and remotes dialogs, local history |
| `crates/tasks_ui/src/test_list.rs` | Test list |
| `crates/editor/src/color_picker.rs` | Colour picker |
| `crates/settings_ui/src/dialog.rs`, `crates/settings_ui/src/components/layout_cards.rs`, `crates/settings_ui/src/components/theme_cards.rs` | Settings as a dialog, cards to select a layout or a theme |
| `crates/onboarding/src/setup_steps.rs` | First start in steps |
| `assets/fonts/jetbrains-mono/*`, `assets/images/*` | Bundled code font, logo |

### Files with a fixed rule

`zest/update/merge.sh` does these without questions.

| Files | Rule | Why |
|---|---|---|
| `README.md` | Ours | It is the page of Zest |
| `README-ZED.md` | Copy of Zed's README | Credit, and the original text |
| `Cargo.lock` | Zed's, then cargo adds our lines | Generated file |
| `assets/icons/*` | Ours | One icon family (Material Symbols). New icons of Zed come in as they are |
| `crates/zed/resources/app-icon*.png` | Ours | Icon of Zest |
| `.github/*` | All of Zed's files are removed (workflows, issue forms, sponsor button) | They send users of Zest to the support of Zed; GitHub's robot may not change workflows |

### App shell

| Files | Zest change | Why, and how to solve a conflict |
|---|---|---|
| `crates/workspace/src/dock.rs`, `crates/workspace/src/pane.rs`, `crates/workspace/src/pane_group.rs`, `crates/workspace/src/workspace.rs`, `crates/workspace/src/multi_workspace.rs` | Docks and panes are cards with gaps, tabs join their card, dock tabs, badges, Zen mode, zoom | The core of the look, and the largest risk. Zed's behaviour first, then the drawing of Zest |
| `crates/workspace/src/item.rs`, `crates/workspace/src/modal_layer.rs`, `crates/workspace/src/notifications.rs`, `crates/workspace/src/status_bar.rs`, `crates/workspace/src/toolbar.rs`, `crates/workspace/src/welcome.rs`, `crates/workspace/src/workspace_settings.rs`, `crates/workspace/src/workspace.rs` | Dimmed background, shorter status bar, path with arrows, cards on the welcome page, reading of our settings | Keep our `if`/`when` branches for the card layout |
| `crates/title_bar/src/*`, `crates/platform_title_bar/src/*` | Panel buttons, run selector and "More" menu in the title bar | `panel_buttons: title_bar`. Zed's own items stay |
| `crates/sidebar/src/*` | Threads sidebar is a card | Same look as the other panels |
| `crates/zed/src/zed.rs`, `crates/zed/src/main.rs`, `crates/zed/src/zed/app_menus.rs`, `crates/zed/src/zed/open_url_modal.rs`, `crates/zed_actions/src/lib.rs` | Registers our parts, menu entries, actions, names | Keep our registrations; take all new ones of Zed |
| `crates/zed/Cargo.toml`, `crates/paths/src/paths.rs`, `crates/release_channel/src/lib.rs` | Binary `zest`, folder `~/.config/zest`, app id `dev.zed.Zest` | Zest and Zed must work next to each other. **Never lose this**: Zest would use the settings of Zed |

### Settings and keys

| Files | Zest change | Why, and how to solve a conflict |
|---|---|---|
| `assets/settings/default.json` | Our settings with defaults, "Zest" in comments | Take new settings of Zed, keep `ui_layout`, `ui_card_gap`, `ui_card_radius`, `panel_buttons`, `ui_compact_left_bar`, `ui_edge_light`, `local_history` |
| `assets/settings/*`, `assets/keymaps/initial.json`, `assets/keymaps/linux/atom.json`, `assets/keymaps/linux/cursor.json`, `assets/keymaps/linux/emacs.json` | Only the name in comments | Take Zed's text, change the name |
| `assets/keymaps/linux/vscode.json`, `assets/keymaps/macos/vscode.json` | `ctrl-k z` / `cmd-k z` = `workspace::ToggleZenMode` | Zen mode as in VS Code. Zed has `ToggleCenteredLayout` there; ours does that in classic. Take all other changes and deletions of Zed |
| `assets/keymaps/default-*.json` | `shift shift` = Search Everywhere; F10 opens the menu | Keep both |
| `crates/settings_content/src/workspace.rs`, `crates/settings/src/vscode_import.rs` | Our settings as data types | Each new field must be in both files |
| `crates/settings_content/src/*` | Only the name in texts | Take Zed's text, change the name |
| `crates/settings_ui/src/*` | Settings as a dialog, page "Window & Layout", theme cards | Large change. New pages and settings of Zed must stay |

### Shared parts of the interface

| Files | Zest change | Why, and how to solve a conflict |
|---|---|---|
| `crates/ui/src/*` | Pill buttons, chips, tabs with joints, 26 px rows, check boxes, menus with icons, tooltips | One look in all panels. Keep the branches for `card_radius` |
| `crates/ui_input/src/*`, `crates/ui_prompt/src/*`, `crates/which_key/src/*`, `crates/notifications/src/*` | Field frame, confirm window, toast background | Same look |
| `crates/theme/src/*`, `crates/theme_settings/src/*`, `crates/theme_selector/src/*` | Borders are hairlines, colour dots in the theme list | Theme borders were invisible or wrong in cards (round 10) |
| `crates/icons/src/icons.rs` | Icons `Cloud`, `FileAdd`, `Function`, `PanelBottom`, `Palette` | Used by our parts. Each needs a file in `assets/icons` |
| `crates/picker/src/*` | Title row, framed search field, footer, `title()` | All pickers look the same |

### Panels and tools

| Files | Zest change | Why, and how to solve a conflict |
|---|---|---|
| `crates/editor/src/*`, `crates/editor/src/element/*`, `crates/editor/src/display_map/*` | Change marks beside line numbers, error chips, click on a colour opens the colour picker, "Local History" in the menu | `inlay_at` / `inlay_at_offset` are more general than Zed's `inlay_hint_at_offset`; the colour picker needs them |
| `crates/git/src/*`, `crates/git_ui/src/*`, `crates/git_ui_core/src/*`, `crates/git_ui/Cargo.toml`, `crates/fs/src/fake_git_repo.rs` | Git panel look, bottom Git graph, push dialog, titles, local history, remotes | Behaviour of Git comes from Zed. Our dialogs only call it |
| `crates/diagnostics/src/*` | Problems as a bottom panel, count on its button | One place for problems (round 8) |
| `crates/debugger_ui/src/*` | Title row "Debug", pill buttons, card colours | Same look as the other bottom panels. `title` is ours |
| `crates/search/src/*`, `crates/go_to_line/src/*`, `crates/outline_panel/src/*`, `crates/project_panel/src/*`, `crates/terminal_view/src/*`, `crates/markdown/src/*`, `crates/keymap_editor/src/*`, `crates/extensions_ui/src/*`, `crates/collab_ui/src/*`, `crates/recent_projects/src/*`, `crates/toolchain_selector/*` | Fields, buttons, headers and cards | Only drawing. Take Zed's behaviour |
| `crates/file_finder/src/file_finder.rs`, `crates/file_finder/Cargo.toml` | Registers Search Everywhere | Keep the two lines and the packages |
| `crates/tasks_ui/*`, `crates/project/*`, `crates/languages/src/package_json.rs`, `crates/editor/src/runnables.rs` | Test list, last tasks (`recent_tasks`), `node --test` is a test | Used by the test list and the run menu |
| `crates/onboarding/*`, `crates/ai_onboarding/src/*` | First start in five steps, simple welcome card | Keep new choices of Zed |
| `crates/agent_ui/src/*`, `crates/agent/src/*` | Field frame, message box, "Zest Agent" | `ZED_AGENT_ID` must stay the stored id |

### Only the name

These files have only "Zest" in place of "Zed" in texts. Take Zed's version, then rule 5.

`crates/acp_thread/src/*`, `crates/agent_skills/*`, `crates/auto_update/src/*`, `crates/cli/src/*`, `crates/copilot_ui/src/*`, `crates/dev_container/src/*`, `crates/edit_prediction_ui/src/*`, `crates/extension_host/src/*`, `crates/http_proxy/src/*`, `crates/inspector_ui/src/*`, `crates/install_cli/src/*`, `crates/language_models/src/*`, `crates/language_tools/src/*`, `crates/managed_resources/src/*`, `crates/oauth_callback_server/src/*`, `crates/sandbox/src/*`, `crates/sandbox_linux/src/*`, `crates/util/src/*`, `crates/zed/src/*`, `docs/src/*`, `.gitattributes`

## Code that Zed moved

A merge does not show these: Zed moved the code to a file where we have no change, so our change is lost without a conflict. The agent cannot repair it. The reviewer puts it back.

| From version | Zed moved | Put back |
| --- | --- | --- |
| 1.34.0 | The search field of `crates/agent_ui/src/agent_registry_ui.rs` to `search_input` in `crates/agent_ui/src/ui/registry.rs` | `.map(\|this\| ui::card_field(this, focused, false, cx))` after `.rounded_md()`; `search_input` gets `window` for the focus. **Done** |

## How an update works

`.github/workflows/zest-update.yml` runs each Thursday. Zed usually releases on Wednesday.

1. `zest/update/merge.sh <tag>` merges the new Zed version.
2. **No conflict:** `zest/update/repair.sh` checks that the code compiles, the tests run, the package is built, `main` moves, and the package is published.
3. **Conflicts:** the work stops, and an issue names the files. The owner and Claude Code solve them: "By hand" below. `main` and the last package do not change.

**The free AI is off** (decision of the owner, 2026-12-24: its limit was used up on each try, and its code needs a full review). To turn it on: `ZEST_AI: "1"` in the workflow, or `ZEST_AI=1` before a script. Then 3 and 4 are:

3. **Conflicts:** `zest/update/resolve.sh` gives each file to a free AI model, with this document, [ai-rules.md](update/ai-rules.md) and the Zed commits that changed the file. The agent can edit only that file.
   The free models share one limit for each internet address. When it is reached, the script waits (2 hours at most) and starts again. If it stays closed, the issue says so: start the update again later.
4. **The AI changed code:** the work stops. The branch `update/<tag>` and an issue wait for the review. Nothing is compiled, built or published before it. The same when a merge without conflicts does not compile and the AI proposed a repair.
5. **Something failed:** an issue with the reason. `main` and the last package do not change.

**By hand:** `zest/update/merge.sh v1.35.0`, solve the conflicts, `git add`, `git commit`, then `zest/update/repair.sh`.

## Review

For code of the free AI (off now). Points 1, 3, 4 and 6 to 8 are also good for our own merges.

Never trust the code of the free AI models. They do not know why a Zest change is there. The reviewer is Claude Code with the owner of this repository. **The answer is "no" until each point below is proved.**

1. Read this file, [UPDATES.md](UPDATES.md) and [CHANGELOG.md](CHANGELOG.md). Load the skills `parth-guidelines` and `parth-review`.
2. `git fetch zest && git switch update/<tag>`, then `git show --remerge-diff <merge>`: only the lines that the AI decided.
3. For each conflict, open the Zed commit (its number is in the merge message). Say what Zed wanted, what Zest had and why, and what the result must be. Compare with what the AI did.
4. Look for what a compiler does not see: a lost Zest feature, old Zed code that came back, code that moved ("Code that Zed moved"), a comment that is not true now, a change that no conflict needs. Can the same be done with less?
5. **Not good:** write the points in a file (file and line, what is wrong, why, what to do) and give it back: `zest/update/revise.sh <review.md> <file>...`. Then start again at 2. After two rounds, or for one or two lines, correct it by hand.
6. **Good:** only now `zest/update/repair.sh` (compile), `zest/update/test.sh` (tests), `zest/build.sh`, and start the program. If `repair.sh` lets the AI propose code, review it too.
7. History: the merge stays one merge commit (never squash or rebase, the next update needs it). Each repair is its own commit with the number of the Zed change that made it necessary.
8. Add to [UPDATES.md](UPDATES.md): Zed change, conflict, what we kept, what the AI did wrong. Put a new rule here or in `ai-rules.md` if it can happen again. Then merge into `main`; the owner pushes it, and GitHub tests, builds and publishes the package.
