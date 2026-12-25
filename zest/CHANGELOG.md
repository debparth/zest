# Change log

Rounds 1 to 6 were committed together, split by area. From round 7 on, each batch has its own commits. All dates: 2026-12-23.

## README, releases and defaults (2026-12-24)
- README: a video, the three layouts, and answers to common questions.
- A tag such as `v1.33.0-zest.202612241441` builds and publishes that older version. The title of a release has both versions. `.github/workflows/zest-release.yml`
- The first builds on GitHub stopped because the disk was full. The test programs are smaller now, the workflow removes more unused software, and errors show on the page of the run. `zest/update/test.sh`, `.github/workflows/zest-build.yml`
- New installations do not opt in to data collection for edit predictions. Settings that exist do not change. `zest/settings.json`
- Zed's files in `.github` are removed: the issue forms sent users of Zest to the support of Zed. `zest/update/merge.sh` keeps them out.

## The free AI is off (2026-12-24)
- An update with conflicts stops with an issue, and we solve it. An update without conflicts is automatic, as before. Switch: `ZEST_AI` in `.github/workflows/zest-update.yml`. Reason: `FORK.md`, "How an update works".

## Zed 1.34.0 and a review before each build (2026-12-24)
- Zed 1.34.0 is in. Conflicts and decisions: `UPDATES.md`. Build 29 is installed and was compared with build 28 on screen.
- Code of the free AI models is not compiled, built or published before a review. It waits in a branch, with an issue. Before, it was built as a trial package first. `.github/workflows/zest-update.yml`, `zest/update/run.sh`, `zest/update/repair.sh`
- The AI gets strict rules (`zest/update/ai-rules.md`), the numbers of the Zed changes behind each conflict, and the review of its work (`zest/update/revise.sh`). `FORK.md`, "Review", has the steps.

## Automatic updates (2026-12-24)
- Weekly merge of the newest Zed release on GitHub Actions. Free AI models (OpenCode, open source, no key) propose solutions for conflicts. Without conflicts, `main` moves and a package is published. `.github/workflows/zest-*.yml`, `zest/update/`
- Why this way: other forks that merge without an agent stop at the first conflict; patch lists get old with each version. Free: GitHub runs public repositories without cost.
- `FORK.md` (what, where, why, how to solve), `UPDATES.md` (each update with its decisions), `update.sh` (updates the installed Zest, with a way back).

## Round 14 (build 28)
- Run selector: a click opens a menu, not the full list. It has the last six tasks ("Run Again"), Choose a Task, Edit tasks.json, Start Debugger, Edit debug.json. The arrow at the run button of the left bar opens the same menu. A right click on that button opens the full list, as before. `workspace/src/run_menu.rs`, `workspace/src/activity_bar.rs`, `title_bar/src/title_bar.rs`, `project/src/task_inventory.rs` (`recent_tasks`)
- Toolchain picker: each row has the icon of its language; the active toolchain has a check mark (floating layout only). `toolchain_selector/src/toolchain_selector.rs`
- Text: "Zest", not "Zed", in all places that mean this app: settings, first start, welcome, extensions, agent panel ("Zest Agent"), error messages, command line help, comments in the default settings and key maps.
- Text that stays "Zed" on purpose: services and products of Zed Industries (account, plans, Zed AI, Zed Predictions, status page, repository), the base key map "Zed", the icon theme, font names, the version line "Zest (Zed x.y.z)", identifiers that are stored or sent to servers.
- Fixed: F10 did not open the application menu, because the key map used the old menu name. `assets/keymaps/default-linux.json`, `assets/keymaps/default-windows.json`
- `build.sh`: `MIN_FREE` sets the free disk space (GB) at which the build stops; default 10.
- Checks: 5613 tests passed, 1 failed, 18 ignored (all crates with changed code that have tests). The failure is `sandbox: network_events_report_denied_hosts`; it also fails with the code of round 13. Three test files expected the old texts and now expect "Zest". Real use: a task was started from the menu and started again from "Run Again"; F10 opened the menu. Run menu and toolchain list also seen in One Light. Colour test: 19 of 19 pictures clean and classic layout 0 pixels changed (build 27; build 28 adds only 5 command texts).

## Round 13 (build 26)
Each mock-up screen was compared with the real build. These are the differences that were fixed (floating layout only).
- Menus: all application menus, the Git menus, the split menu and the dock menu have icons. Commands that delete work are red (Trash, Force Push). "Quit Zest", not "Quit Zed". `ui/src/components/context_menu/menu_icons.rs`, `workspace/src/status_bar.rs`, `zed/src/zed/app_menus.rs`
- Dialogs: dark surface for all of them. Titles for branches, stashes, worktrees and remote projects; the list has its own frame. `ui/src/traits/styled_ext.rs`, `ui/src/styles/card_layout.rs` (`small_dialog`), `picker/src/render.rs`, `git_ui/src/branch_picker.rs`
- Threads sidebar: a rounded card with a gap, as the other cards. `workspace/src/multi_workspace.rs`, `sidebar/src/sidebar.rs`
- Tabs: icons for Extensions, Keymap Editor, Bookmarks, references, Welcome and Onboarding. The Git side tab shows the number of changes. `workspace/src/dock.rs`, `editor/src/items.rs`
- Run selector: shows a file name only when a file is open, not for pages such as Bookmarks. `title_bar/src/title_bar.rs`
- Key map page: outlined and accent buttons, key names centred in the row. `keymap_editor/src/keymap_editor.rs`
- No problems: green check above the text. `diagnostics/src/diagnostics.rs`
- First start: the text says "Zest". `onboarding/src/basics_page.rs`
- Checks: 2547 tests passed, 0 failed, 2 ignored (17 crates; `onboarding` has no tests). All changed screens seen in pictures, the main ones also in One Light. Colour test: 19 of 19 pictures clean (build 25; build 26 adds only 11 menu icons). Classic layout: 0 pixels changed.

## Round 12 (build 23)
- Search Everywhere: one dialog for files, symbols, commands and text. Opens with Shift, Shift or from the Go menu. The Tab key goes to the next tab. `orbit.py:12` opens a file at a line. `file_finder/src/search_everywhere.rs`
- Local history: Zest keeps a copy of a file when it is saved or changes on disk, also without Git. Panel, compare, restore. In the editor menu and the View menu. Setting `local_history` (Settings > Local History). `git_ui/src/local_history.rs`, `git_ui/src/local_history_store.rs`
- Test list: a bottom panel with all tests of the project, the result of each test, "Run All", run or debug one test. `tasks_ui/src/test_list.rs`
- Colour picker: a click on a colour square in a style sheet opens it. `editor/src/color_picker.rs`
- Push dialog: list of changed files, "Force push" checkbox. `git_ui/src/git_dialogs.rs`
- Open URL and SSH server dialogs: title and the shared framed field. `zed/src/zed/open_url_modal.rs`, `recent_projects/src/remote_servers.rs`
- A test that cannot start has a warning sign and the reason, not "failed". `node --test` in the scripts of `package.json` is found as a test runner. `languages/src/package_json.rs`
- Checks: 2749 tests passed, 0 failed, 3 ignored (17 crates, last run of each). Real use in a small project with Python and JavaScript tests: Run All gave the correct result for each test. Colour test: 19 of 19 pictures clean, and the new dialogs. New parts also seen in One Light. Classic layout: 0 pixels changed. Not seen in pictures: password prompt (needs a server) and contacts (needs an account).

## Round 11 (build 20)
- Card edges are plain straight lines. The bright part in the middle of an edge was a copy of the Kuana edge effect, stronger than in Kuana, and `ui_edge_light: false` did not switch it off. The setting now controls all of the edge light, at the strength of Kuana. `workspace/src/floating_layout.rs`
- Dialogs: no square background over a round corner. Settings (bottom left), open URL, SSH server, password prompt, contacts, clone. `settings_ui/src/settings_ui.rs`, `ui/src/styles/card_layout.rs` (`dialog_strip`)
- Push: a dialog lists the commits before the push. Force push shows how many commits it removes from the remote. Without an upstream, or when the push remote is a different one, the push starts directly as before. `git_ui/src/git_dialogs.rs` (`PushModal`)
- New command `git: manage remotes`, also in the push menu: list and add remotes. Passwords in addresses are hidden. `git_ui/src/git_dialogs.rs` (`RemotesModal`)
- Clone, rename branch, create tag, stash message: title and shared field frame. `git_ui/src/git_ui.rs`, `git_ui/src/git_panel.rs`
- Project search: each file row shows its number of matches. `search/src/project_search.rs` (`MatchCounts`), `editor/src/element/header.rs`
- Toolchain picker: title row, for example "Select Virtual Environment". `toolchain_selector`, `picker/src/render.rs`
- Not built from the mock-ups: force push checkbox and file list in the push dialog, colour picker, search everywhere, local history, test list.
- Checks: 2558 tests passed, 0 failed, 3 ignored (16 crates). A real push to a local test remote worked. Edge brightness is the same along the whole line (before: 62 to 134). Colour test: 19 of 19 pictures clean. Classic layout: 0 pixels changed. The new dialogs that need a server (SSH, password prompt, contacts) and open URL are checked in code only, not in pictures.

## Round 10 (build 19)
Audit in 8 themes, plus a test theme in which every colour is different and wrong lines are red, pink or orange. A script counts these colours in each picture.
- Card corners: no pale square and no cut shadow at the round corners. The cards have no shadow now. `workspace/src/floating_layout.rs`, `workspace/src/dock.rs`
- Lines: all theme borders are hairlines in the floating layout. Before, about 200 places used the theme colour, which was invisible in Kuana Ember and wrong in light themes. `theme_settings/src/settings.rs` (`hairline_borders`), `theme/src/theme.rs` (`HAIRLINE_OPACITY`)
- Checkboxes and switches that are off have a stronger outline. `ui/src/components/toggle.rs` (`control_outline_color`)
- Zoomed panel: takes the place of all cards; no strip of the hidden editor, no old tabs, no joint. `workspace/src/workspace.rs`, `workspace/src/dock.rs`
- Maximised split pane: no square frame and shadow behind the card. `workspace/src/pane_group.rs`
- Diff views: the buttons do not touch the top edge of the card. `git_ui/src/*_diff.rs`, `git_ui/src/solo_diff_view.rs`, `agent_ui/src/agent_diff.rs`
- Project search: the search field is not cut off. `workspace/src/toolbar.rs`, `search/src/project_search.rs`
- Agent panel: one background and one simple welcome card. `agent_ui/src/agent_panel.rs`, `ai_onboarding/src/agent_panel_onboarding_card.rs`
- Debug panel: title "Debug", as the other bottom panels. `debugger_ui/src/debugger_panel.rs`
- `ui_edge_light` is off by default. `assets/settings/default.json`
- Checks: 2152 tests passed, 0 failed, 1 ignored (17 crates); after the last toolbar line, workspace, git_ui, search and zed ran again: 812 passed, 0 failed. Colour test: no wrong colour in 19 of 19 pictures. Classic layout: 0 pixels changed. Card corners compared with build 16 at 7x zoom, both modes.

## Round 9 (build 16)
- Joints: the outline of a tab or left bar button now stops where the curve starts. Before, a straight line went past the curve. `ui/src/styles/card_layout.rs` (`tab_joint`, `side_joint`)
- Problems button: a yellow dot when there are errors and warnings at the same time. Before, only the red count showed. `diagnostics/src/diagnostics.rs`, `workspace/src/dock.rs` (`PanelBadge::dot`)
- Setting `ui_edge_light` (Settings > Window & Layout > Layout) switches the light at the pointer. `workspace/src/floating_layout.rs`
- Menus: icons for common commands, red Trash and Delete. `ui/src/components/context_menu/menu_icons.rs`
- "Replace Next" and "Replace All" are named buttons. `search/src/search_bar.rs` (`render_replace_button`)
- Go to Line is a card with a title and the shared field frame. `go_to_line/src/go_to_line.rs`
- Debug panel: pill buttons. `debugger_ui/src/debugger_panel.rs`
- Markdown preview: dark code cards, quote cards, tables without a grid. `markdown/src/markdown.rs` (`card_blocks`)
- Agent message box: framed card, accent frame with the focus. `agent_ui/src/conversation_view/thread_view.rs`
- Checks: 1503 tests passed, 0 failed, 1 ignored. Classic layout: no pixel changed (only a tooltip in the old reference picture is different). Joints checked at 7x to 10x zoom: dark, light, left bar, compact left bar, title bar.

## Round 8 (build 15)
- One problems indicator: the Problems button (triangle) carries the count, red for errors, yellow for warnings only. The tick and the counts left the status bar in the floating layout. `workspace/src/item_panel.rs` (`badge`), `workspace/src/dock.rs` (`PanelBadge`), `diagnostics/src/items.rs`
- First-start page: new "Layout" step (Cards or Classic, Left Bar or Title Bar), five steps now. `settings_ui/src/components/layout_cards.rs`, `onboarding`
- Setting `ui_compact_left_bar` (40 px in place of 52 px). `workspace/src/floating_layout.rs` (`LeftBarSize`)
- Title bar mode in narrow windows: buttons move into a "More" menu, the run selector gets shorter. `title_bar/src/title_bar.rs` (`TitleOverflow`)
- Wide side tabs show names. `workspace/src/dock.rs` (`dock_tab_row`)
- The right dock button in the title bar shows only if the right dock has panels. `dock.rs` (`has_panel_buttons`)
- Inline errors are rounded chips. `editor/src/element.rs`
- Confirm windows: 420 px card, warning icon, buttons in one row. `ui_prompt/src/ui_prompt.rs`

## Round 7 (build 14)
- Settings open as a dialog inside the editor in the floating layout. `settings_ui/src/dialog.rs`
- The editor is dimmed behind dialogs. `workspace/src/modal_layer.rs`
- A light on the card edges follows the pointer. `workspace/src/floating_layout.rs` (`pointer_light`)
- Zen mode: `workspace: toggle zen mode`, `ctrl-k z` with the VS Code keymap. Classic layout: this toggles the centered layout, as before. `workspace.rs` (`toggle_zen_mode`), `pane.rs`, `toolbar.rs`, `title_bar`, `editor`
- First-start page in four steps. `onboarding/src/setup_steps.rs`
- Fix: a click on a light theme card did nothing visible when the mode was fixed to dark. The mode now follows the card. `settings_ui/src/components/theme_cards.rs`
- rustfmt run on all changed files, in its own commit.

## Round 6 (build 13)
- One text field frame, one hairline colour, one selected-row style. `ui/src/styles/card_layout.rs`
- Problems and Git Graph as bottom panels. `workspace/src/item_panel.rs`, `diagnostics`, `git_ui/src/git_graph.rs`
- Theme cards in settings. `settings_ui/src/components/theme_cards.rs`
- Task window title row; small arrow at the play button; light on the card edges; colour dots in the theme list.

## Round 5 (build 11)
- Renamed to Zest, citrus slice icon.
- Curved joints between tabs, left bar buttons and cards; compact tabs; JetBrains Mono bundled; no dark strips in panels.

## Round 4 (build 9)
- Renamed to Andon. Picker title row and frame, key chips, debug button, play repeats the last task, file rows 26 px.

## Round 3 (build 7)
- Amber search fields and rows, pill buttons, extension cards, welcome page cards, graph colours. Fixed: change marks covered line numbers.

## Round 2
- Separate app "Zed Kuana". Commit button, checkbox, switch, dialog header, path with arrows, Git badge, settings window look, run selector.

## Round 1
- `ui_layout` and `panel_buttons` settings, floating cards, left bar mode and title bar mode, new icon family.
