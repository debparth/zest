# Updates from Zed

One part for each new Zed version: the conflicts, who solved them, and what was kept. `zest/update/run.sh` writes it, and the reviewer corrects it. [FORK.md](FORK.md) has the rules and the reason for each Zest change.

When you correct a solution of the AI, add a line here, and a rule in FORK.md if it can happen again.

## 2026-12-24: Zed 1.33.0 → 1.34.0

Solved and reviewed by Claude Code. The free AI models solved nothing: their limit was used up. Compile check: no errors, no warnings. Tests of all crates that Zest changes: 6935 passed, 0 failed, 20 skipped.

| Zed change | Where it met Zest | What we kept |
|---|---|---|
| [#68032](https://github.com/zed-industries/zed/pull/68032) Remove the Inline Assistant | `assets/keymaps/linux/vscode.json`, `assets/keymaps/macos/vscode.json` | The InlineAssist keys are gone. `ctrl-k z` / `cmd-k z` stays Zen mode |
| #68032 | `crates/diagnostics/src/toolbar_controls.rs` | The InlineAssist button is gone. `in_panel` stays: no search button in the bottom panel |
| [#56000](https://github.com/zed-industries/zed/pull/56000) Debugger: session menu and controls in a narrow pane | `crates/debugger_ui/src/debugger_panel.rs` | Zed's `min_h` and `flex_wrap`; our line colour and the title "Debug" |
| [#68230](https://github.com/zed-industries/zed/pull/68230) Shared parts for registries | `crates/agent_ui/src/agent_registry_ui.rs` | Exactly Zed's file. **No conflict showed this:** the search field moved to `ui/registry.rs` and lost the Zest frame. Put back there |
| [#68193](https://github.com/zed-industries/zed/pull/68193) Owned GPUI tasks | `crates/file_finder/src/search_everywhere.rs` (our file, 6 compile errors) | The fuzzy search takes owned values now. No change of behaviour |

What you see in the app (build 29, compared with build 28 in 9 screens, both layouts):
- The Inline Assist button is gone from the editor toolbar. Zed removed the function; Zest did not.
- Some bold text is a little heavier or wider, for example the page title in Settings. Zest did not change it. Probable cause: Zed's newer font libraries (`skrifa` 0.50, `harfrust` 0.16).
- No other difference, no crash.

Zed set the tag `v1.34.0` on 2026-12-23, but on this date its release page was not there yet.
