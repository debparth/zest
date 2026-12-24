//! One search field for files, symbols, commands and text.

use std::{
    cmp::Reverse,
    ops::Range,
    path::Path,
    sync::{
        Arc,
        atomic::{self, AtomicBool},
    },
    time::Duration,
};

use command_palette::{humanize_action_name, normalize_action_query};
use command_palette_hooks::CommandPaletteFilter;
use editor::{Bias, Editor};
use file_icons::FileIcons;
use fuzzy_nucleo::{MaxResults, StringMatchCandidate, StringMatchOptions};
use gpui::{
    Action, App, Context, DismissEvent, Div, Entity, FocusHandle, Task, TaskExt, WeakEntity, Window,
};
use language::{Buffer, Point, SymbolKind};
use picker::{ErasedEditor, Picker, PickerDelegate};
use project::{
    Candidates, PathMatchCandidateSet, Project, ProjectPath, Symbol,
    lsp_store::SymbolLocation,
    search::{SearchQuery, SearchResult},
};
use ui::{
    HighlightedLabel, KeyBinding, ListItem, ListItemSpacing, card_field, card_radius, prelude::*,
};
use util::{ResultExt, paths::PathWithPosition};
use workspace::Workspace;
use zed_actions::search_everywhere::Toggle;

/// Results of one kind while a single tab is shown.
const TAB_LIMIT: usize = 100;
const FILES_IN_ALL: usize = 8;
const SYMBOLS_IN_ALL: usize = 6;
const COMMANDS_IN_ALL: usize = 6;
const RECENT_FILES: usize = 10;
/// The text search stops after this number of matches.
const TEXT_LIMIT: usize = 1000;
/// Shorter text would match almost every line.
const MIN_TEXT_QUERY: usize = 2;
const TEXT_DELAY: Duration = Duration::from_millis(300);
/// The longest part of a line that a text match shows, in bytes.
const EXCERPT_LEN: usize = 160;

pub(crate) fn register(
    workspace: &mut Workspace,
    _window: Option<&mut Window>,
    _: &mut Context<Workspace>,
) {
    workspace.register_action(|workspace, _: &Toggle, window, cx| toggle(workspace, window, cx));
}

fn toggle(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if workspace
        .active_modal::<Picker<SearchEverywhere>>(cx)
        .is_some()
    {
        workspace.hide_modal(window, cx);
        return;
    }
    if workspace.has_active_modal(window, cx) && !workspace.hide_modal(window, cx) {
        return;
    }
    let Some(previous_focus) = window.focused(cx) else {
        return;
    };
    let project = workspace.project().clone();
    let recent = workspace
        .recent_navigation_history(Some(RECENT_FILES), cx)
        .into_iter()
        .map(|(path, _)| path)
        .collect();
    let handle = cx.weak_entity();
    workspace.toggle_modal(window, cx, move |window, cx| {
        let filter = CommandPaletteFilter::try_global(cx);
        let mut commands = window
            .available_actions(cx)
            .into_iter()
            .filter(|action| filter.is_none_or(|filter| !filter.is_hidden(&**action)))
            .map(|action| {
                (
                    SharedString::from(humanize_action_name(action.name())),
                    action,
                )
            })
            .collect::<Vec<_>>();
        commands.sort_by(|(a, _), (b, _)| a.cmp(b));
        let command_names = commands
            .iter()
            .enumerate()
            .map(|(ix, (name, _))| StringMatchCandidate::from_shared(ix, name.clone()))
            .collect::<Vec<_>>();
        let delegate = SearchEverywhere {
            workspace: handle,
            project,
            previous_focus,
            tab: Tab::All,
            query: String::new(),
            recent,
            commands,
            command_names: command_names.into(),
            symbol_pool: Arc::default(),
            files: Vec::new(),
            symbols: Vec::new(),
            command_matches: Vec::new(),
            text: Vec::new(),
            items: Vec::new(),
            selected: 0,
            cancel_flag: Arc::default(),
            slow_search: None,
            searching: false,
        };
        Picker::uniform_list(delegate, window, cx)
            .initial_width(rems(39.))
            .show_scrollbar(true)
    });
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Tab {
    All,
    Files,
    Symbols,
    Commands,
    Text,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::All,
        Self::Files,
        Self::Symbols,
        Self::Commands,
        Self::Text,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Files => "Files",
            Self::Symbols => "Symbols",
            Self::Commands => "Commands",
            Self::Text => "Text",
        }
    }

    fn next(self) -> Self {
        let ix = Self::ALL.iter().position(|tab| *tab == self).unwrap_or(0);
        Self::ALL[(ix + 1) % Self::ALL.len()]
    }

    fn shows(self, kind: Self) -> bool {
        self == Self::All || self == kind
    }
}

#[derive(Clone)]
enum Item {
    File {
        path: ProjectPath,
        name: SharedString,
        name_positions: Vec<usize>,
        folder: SharedString,
        folder_positions: Vec<usize>,
        /// The place that the query asks for, as in `orbit.py:12`.
        position: Option<Point>,
    },
    Symbol {
        symbol: Symbol,
        positions: Vec<usize>,
    },
    Command {
        ix: usize,
        name: SharedString,
        positions: Vec<usize>,
    },
    /// How many times the text occurs in the project.
    TextSummary {
        matches: usize,
        files: usize,
        capped: bool,
    },
    TextMatch {
        buffer: Entity<Buffer>,
        range: Range<Point>,
        file_name: SharedString,
        line: SharedString,
        highlight: Range<usize>,
    },
}

impl Item {
    /// The text that the user sees first on the row.
    fn name(&self) -> &str {
        match self {
            Self::File { name, .. } | Self::Command { name, .. } => name,
            Self::Symbol { symbol, .. } => &symbol.name,
            Self::TextSummary { .. } => "",
            Self::TextMatch { line, .. } => line,
        }
    }

    fn is_same(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::File { path: a, .. }, Self::File { path: b, .. }) => a == b,
            (Self::Symbol { symbol: a, .. }, Self::Symbol { symbol: b, .. }) => {
                a.name == b.name && a.path == b.path && a.range == b.range
            }
            (Self::Command { ix: a, .. }, Self::Command { ix: b, .. }) => a == b,
            (Self::TextSummary { .. }, Self::TextSummary { .. }) => true,
            (
                Self::TextMatch {
                    buffer: a,
                    range: a_range,
                    ..
                },
                Self::TextMatch {
                    buffer: b,
                    range: b_range,
                    ..
                },
            ) => a == b && a_range == b_range,
            _ => false,
        }
    }
}

struct SearchEverywhere {
    workspace: WeakEntity<Workspace>,
    project: Entity<Project>,
    previous_focus: FocusHandle,
    tab: Tab,
    query: String,
    recent: Vec<ProjectPath>,
    commands: Vec<(SharedString, Box<dyn Action>)>,
    command_names: Arc<[StringMatchCandidate]>,
    /// The last answer of the language servers, with whether each symbol is in the project.
    symbol_pool: Arc<Vec<(Symbol, bool)>>,
    files: Vec<Item>,
    symbols: Vec<Item>,
    command_matches: Vec<Item>,
    text: Vec<Item>,
    items: Vec<Item>,
    selected: usize,
    cancel_flag: Arc<AtomicBool>,
    slow_search: Option<Task<()>>,
    searching: bool,
}

impl SearchEverywhere {
    fn set_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        if self.tab == tab {
            return;
        }
        self.tab = tab;
        self.selected = 0;
        for results in [
            &mut self.files,
            &mut self.symbols,
            &mut self.command_matches,
            &mut self.text,
        ] {
            results.clear();
        }
        self.items.clear();
        cx.defer_in(window, |picker, window, cx| {
            picker.refresh(window, cx);
            picker.focus(window, cx);
        });
        cx.notify();
    }

    /// Joins the results of all kinds, and keeps the entry that the user selected.
    fn rebuild(&mut self, cx: &mut Context<Picker<Self>>) {
        let selected = (self.selected > 0)
            .then(|| self.items.get(self.selected).cloned())
            .flatten();
        let mut groups = [&self.files, &self.symbols, &self.command_matches];
        groups.sort_by_key(|group| {
            !group
                .first()
                .is_some_and(|item| contains_query(item.name(), &self.query))
        });
        self.items = groups
            .into_iter()
            .chain([&self.text])
            .flatten()
            .cloned()
            .collect();
        self.selected = selected
            .and_then(|selected| self.items.iter().position(|item| item.is_same(&selected)))
            .unwrap_or(0);
        cx.notify();
    }

    fn recent_files(&self, cx: &App) -> Vec<Item> {
        let project = self.project.read(cx);
        self.recent
            .iter()
            .filter(|path| project.entry_for_path(path, cx).is_some())
            .map(|path| {
                let (name, folder) = split_path(path.path.as_unix_str());
                Item::File {
                    path: path.clone(),
                    name: name.to_string().into(),
                    name_positions: Vec::new(),
                    folder: folder.to_string().into(),
                    folder_positions: Vec::new(),
                    position: None,
                }
            })
            .collect()
    }

    fn find_files(&self, query: &str, cx: &mut Context<Picker<Self>>) -> Task<Vec<Item>> {
        if !self.tab.shows(Tab::Files) {
            return Task::ready(Vec::new());
        }
        let query = PathWithPosition::parse_str(query);
        let path_query = query.path.to_string_lossy().into_owned();
        if path_query.is_empty() {
            return Task::ready(self.recent_files(cx));
        }
        let position = query.row.map(|row| {
            Point::new(
                row.saturating_sub(1),
                query.column.unwrap_or(1).saturating_sub(1),
            )
        });
        let worktrees = self
            .project
            .read(cx)
            .visible_worktrees(cx)
            .collect::<Vec<_>>();
        let include_root_name = worktrees.len() > 1;
        let candidate_sets = worktrees
            .into_iter()
            .map(|worktree| {
                let worktree = worktree.read(cx);
                PathMatchCandidateSet {
                    snapshot: worktree.snapshot(),
                    include_ignored: worktree.root_entry().is_some_and(|entry| entry.is_ignored),
                    include_root_name,
                    candidates: Candidates::Files,
                }
            })
            .collect::<Vec<_>>();
        let limit = self.limit(FILES_IN_ALL);
        let cancel_flag = self.cancel_flag.clone();
        let executor = cx.background_executor().clone();
        cx.background_spawn(async move {
            let matches = fuzzy_nucleo::match_path_sets(
                candidate_sets.as_slice(),
                &path_query,
                &None,
                fuzzy_nucleo::PathMatchOptions {
                    max_results: MaxResults::limit::<TAB_LIMIT>(),
                    cancel_flag: Some(&cancel_flag),
                    ..Default::default()
                },
                executor,
            )
            .await;
            matches
                .into_iter()
                .take(limit)
                .map(|path_match| {
                    let full_path = path_match.path_prefix.join(&path_match.path);
                    let (name, folder) = split_path(full_path.as_unix_str());
                    let name_start = full_path.as_unix_str().len() - name.len();
                    Item::File {
                        name_positions: path_match
                            .positions
                            .iter()
                            .filter_map(|position| position.checked_sub(name_start))
                            .collect(),
                        folder_positions: path_match
                            .positions
                            .iter()
                            .copied()
                            .filter(|position| *position < folder.len())
                            .collect(),
                        name: name.to_string().into(),
                        folder: folder.to_string().into(),
                        path: ProjectPath {
                            worktree_id: project::WorktreeId::from_usize(path_match.worktree_id),
                            path: path_match.path,
                        },
                        position,
                    }
                })
                .collect()
        })
    }

    fn find_commands(&self, query: &str, cx: &mut Context<Picker<Self>>) -> Task<Vec<Item>> {
        let in_all = self.tab == Tab::All;
        if !self.tab.shows(Tab::Commands) || (in_all && query.is_empty()) {
            return Task::ready(Vec::new());
        }
        let query = normalize_action_query(query);
        let names = self.command_names.clone();
        let cancel_flag = self.cancel_flag.clone();
        let executor = cx.background_executor().clone();
        cx.background_spawn(async move {
            let matches = fuzzy_nucleo::match_strings_async(
                &names,
                &query,
                StringMatchOptions {
                    cancel_flag: Some(&cancel_flag),
                    ..Default::default()
                },
                executor,
            )
            .await;
            matches
                .into_iter()
                // Together with files and symbols, only commands that have each word of the
                // query: loose matches would hide the rest.
                .filter(|string_match| !in_all || contains_words(&string_match.string, &query))
                .take(if in_all { COMMANDS_IN_ALL } else { usize::MAX })
                .map(|string_match| Item::Command {
                    ix: string_match.candidate_id,
                    name: string_match.string,
                    positions: string_match.positions,
                })
                .collect()
        })
    }

    /// Filters the known symbols, so that the list does not go empty while the language
    /// servers answer.
    fn filter_symbols(&self, query: &str, cx: &mut Context<Picker<Self>>) -> Task<Vec<Item>> {
        if query.is_empty() || self.symbol_pool.is_empty() || !self.tab.shows(Tab::Symbols) {
            return Task::ready(Vec::new());
        }
        // Some servers accept a path: only its last part is in the symbol's name.
        let query = query
            .rsplit_once("::")
            .map_or(query, |(_, name)| name)
            .to_string();
        let pool = self.symbol_pool.clone();
        let only_project = self.tab == Tab::All;
        let limit = self.limit(SYMBOLS_IN_ALL);
        let cancel_flag = self.cancel_flag.clone();
        let executor = cx.background_executor().clone();
        cx.background_spawn(async move {
            let candidates = pool
                .iter()
                .enumerate()
                .filter(|(_, (_, in_project))| *in_project || !only_project)
                .map(|(ix, (symbol, _))| StringMatchCandidate::new(ix, symbol.name.clone()))
                .collect::<Vec<_>>();
            let mut matches = fuzzy_nucleo::match_strings_async(
                &candidates,
                &query,
                StringMatchOptions {
                    cancel_flag: Some(&cancel_flag),
                    ..Default::default()
                },
                executor,
            )
            .await;
            matches.sort_by_key(|string_match| Reverse(pool[string_match.candidate_id].1));
            matches
                .into_iter()
                .take(limit)
                .map(|string_match| Item::Symbol {
                    symbol: pool[string_match.candidate_id].0.clone(),
                    positions: string_match.positions,
                })
                .collect()
        })
    }

    fn limit(&self, in_all: usize) -> usize {
        if self.tab == Tab::All {
            in_all
        } else {
            TAB_LIMIT
        }
    }

    /// Asks the language servers for symbols, and then searches the text of the project.
    fn start_slow_search(&mut self, query: &str, cx: &mut Context<Picker<Self>>) {
        self.slow_search = None;
        self.searching = false;
        if query.is_empty() {
            return;
        }
        let symbols = self.tab.shows(Tab::Symbols).then(|| {
            self.project
                .update(cx, |project, cx| project.symbols(query, cx))
        });
        let text_query = (self.tab.shows(Tab::Text) && query.chars().count() >= MIN_TEXT_QUERY)
            .then(|| {
                SearchQuery::text(
                    query,
                    false,
                    false,
                    false,
                    Default::default(),
                    Default::default(),
                    false,
                    None,
                )
                .log_err()
            })
            .flatten();
        if symbols.is_none() && text_query.is_none() {
            return;
        }
        self.searching = true;
        let query = query.to_string();
        self.slow_search = Some(cx.spawn(async move |picker, cx| {
            let find_symbols = {
                let picker = picker.clone();
                let mut cx = cx.clone();
                async move {
                    let Some(symbols) = symbols else {
                        return;
                    };
                    let Some(symbols) = symbols.await.log_err() else {
                        return;
                    };
                    let Ok(filtered) = picker.update(&mut cx, |picker, cx| {
                        let this = &mut picker.delegate;
                        let project = this.project.read(cx);
                        this.symbol_pool = Arc::new(
                            symbols
                                .into_iter()
                                .map(|symbol| {
                                    let in_project = match &symbol.path {
                                        SymbolLocation::InProject(path) => project
                                            .entry_for_path(path, cx)
                                            .is_some_and(|entry| !entry.is_ignored),
                                        SymbolLocation::OutsideProject { .. } => false,
                                    };
                                    (symbol, in_project)
                                })
                                .collect(),
                        );
                        this.filter_symbols(&query, cx)
                    }) else {
                        return;
                    };
                    let filtered = filtered.await;
                    picker
                        .update(&mut cx, |picker, cx| {
                            picker.delegate.symbols = filtered;
                            picker.delegate.rebuild(cx);
                        })
                        .ok();
                }
            };
            let find_text = {
                let picker = picker.clone();
                let mut cx = cx.clone();
                async move {
                    let Some(text_query) = text_query else {
                        return;
                    };
                    cx.background_executor().timer(TEXT_DELAY).await;
                    Self::find_text(picker, text_query, &mut cx).await;
                }
            };
            futures::join!(find_symbols, find_text);
            picker
                .update(cx, |picker, cx| {
                    picker.delegate.searching = false;
                    cx.notify();
                })
                .ok();
        }));
    }

    async fn find_text(
        picker: WeakEntity<Picker<Self>>,
        query: SearchQuery,
        cx: &mut gpui::AsyncApp,
    ) {
        let Ok((in_all, results)) = picker.update(cx, |picker, cx| {
            let this = &mut picker.delegate;
            let results = this
                .project
                .update(cx, |project, cx| project.search(query, cx));
            (this.tab == Tab::All, results)
        }) else {
            return;
        };
        let mut lines = Vec::new();
        let mut matches = 0;
        let mut files = 0;
        let mut capped = false;
        while let Ok(result) = results.rx.recv().await {
            match result {
                SearchResult::Buffer { buffer, ranges } => {
                    if ranges.is_empty() {
                        continue;
                    }
                    matches += ranges.len();
                    files += 1;
                    if !in_all && lines.len() < TAB_LIMIT {
                        let room = TAB_LIMIT - lines.len();
                        cx.update(|cx| {
                            for range in ranges.iter().take(room) {
                                lines.push(text_match(&buffer, range, cx));
                            }
                        });
                    }
                }
                SearchResult::LimitReached => capped = true,
                SearchResult::WaitingForScan | SearchResult::Searching => {}
            }
            if matches >= TEXT_LIMIT {
                capped = true;
            }
            if capped || (!in_all && lines.len() >= TAB_LIMIT) {
                break;
            }
        }
        // Stops a search that is still running.
        drop(results);
        picker
            .update(cx, |picker, cx| {
                picker.delegate.text = if !in_all {
                    lines
                } else if matches > 0 {
                    vec![Item::TextSummary {
                        matches,
                        files,
                        capped,
                    }]
                } else {
                    Vec::new()
                };
                picker.delegate.rebuild(cx);
            })
            .ok();
    }

    fn open_file(
        &self,
        path: ProjectPath,
        position: Option<Point>,
        secondary: bool,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) {
        let Some(open) = self
            .workspace
            .update(cx, |workspace, cx| {
                let pane = secondary.then(|| workspace.adjacent_pane(window, cx).downgrade());
                workspace.open_path_preview(path, pane, true, true, true, window, cx)
            })
            .ok()
        else {
            return;
        };
        cx.spawn_in(window, async move |_, cx| {
            let item = open.await?;
            if let Some(position) = position
                && let Some(editor) = item.downcast::<Editor>()
            {
                editor.update_in(cx, |editor, window, cx| {
                    editor.go_to_singleton_buffer_point(position, window, cx);
                })?;
            }
            anyhow::Ok(())
        })
        .detach_and_log_err(cx);
    }

    fn open_buffer(
        workspace: &WeakEntity<Workspace>,
        buffer: Entity<Buffer>,
        range: Range<Point>,
        secondary: bool,
        window: &mut Window,
        cx: &mut App,
    ) -> anyhow::Result<()> {
        workspace.update(cx, |workspace, cx| {
            let pane = secondary.then(|| workspace.adjacent_pane(window, cx));
            let editor = workspace
                .open_project_item::<Editor>(pane, buffer, true, true, true, true, window, cx);
            editor.update(cx, |editor, cx| {
                editor.go_to_singleton_buffer_range(range, window, cx);
            });
        })
    }

    fn run(&self, action: Box<dyn Action>, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        window.focus(&self.previous_focus, cx);
        cx.emit(DismissEvent);
        window.dispatch_action(action, cx);
    }

    fn render_tab(&self, tab: Tab, cx: &mut Context<Picker<Self>>) -> impl IntoElement + use<> {
        let selected = self.tab == tab;
        let colors = cx.theme().colors();
        let (accent, hover) = (colors.text_accent, colors.ghost_element_hover);
        h_flex()
            .id(tab.label())
            .h(px(24.))
            .px(px(6.))
            .rounded(px(6.))
            .cursor_pointer()
            .map(|this| {
                if selected {
                    this.bg(accent.opacity(0.22))
                } else {
                    this.hover(move |style| style.bg(hover))
                }
            })
            .child(
                Label::new(tab.label())
                    .size(LabelSize::Small)
                    .weight(gpui::FontWeight::MEDIUM)
                    .color(if selected {
                        Color::Accent
                    } else {
                        Color::Default
                    }),
            )
            .on_mouse_down(gpui::MouseButton::Left, |_, window, _| {
                window.prevent_default();
            })
            .on_click(cx.listener(move |picker, _, window, cx| {
                picker.delegate.set_tab(tab, window, cx);
            }))
    }
}

impl PickerDelegate for SearchEverywhere {
    type ListItem = ListItem;

    fn name() -> &'static str {
        "search everywhere"
    }

    fn placeholder_text(&self, _window: &mut Window, _cx: &mut App) -> Arc<str> {
        "Search files, symbols, commands…".into()
    }

    fn no_matches_text(&self, _window: &mut Window, _cx: &mut App) -> Option<SharedString> {
        Some(
            if self.searching {
                "Searching…"
            } else if self.query.is_empty() {
                match self.tab {
                    Tab::All | Tab::Files => "No recent files",
                    Tab::Symbols => "Type the name of a symbol",
                    Tab::Text => "Type the text to find in all files",
                    Tab::Commands => "No commands",
                }
            } else {
                "No matches"
            }
            .into(),
        )
    }

    fn match_count(&self) -> usize {
        self.items.len()
    }

    fn selected_index(&self) -> usize {
        self.selected
    }

    fn set_selected_index(
        &mut self,
        ix: usize,
        _window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) {
        self.selected = ix;
        cx.notify();
    }

    fn update_matches(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Task<()> {
        let query = query.trim().to_string();
        self.cancel_flag.store(true, atomic::Ordering::Release);
        self.cancel_flag = Arc::default();
        if self.query != query {
            self.query = query.clone();
            self.selected = 0;
            self.text.clear();
            if self.tab == Tab::Text {
                self.items.clear();
            }
        }
        self.start_slow_search(&query, cx);
        let files = self.find_files(&query, cx);
        let commands = self.find_commands(&query, cx);
        let symbols = self.filter_symbols(&query, cx);
        cx.spawn_in(window, async move |picker, cx| {
            let (files, commands, symbols) = futures::join!(files, commands, symbols);
            picker
                .update(cx, |picker, cx| {
                    let this = &mut picker.delegate;
                    this.files = files;
                    this.command_matches = commands;
                    this.symbols = symbols;
                    this.rebuild(cx);
                })
                .ok();
        })
    }

    /// The Tab key goes to the next tab.
    fn confirm_completion(
        &mut self,
        query: String,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Option<String> {
        self.set_tab(self.tab.next(), window, cx);
        Some(query)
    }

    fn confirm(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Picker<Self>>) {
        let Some(item) = self.items.get(self.selected).cloned() else {
            return;
        };
        match item {
            Item::File { path, position, .. } => {
                self.open_file(path, position, secondary, window, cx);
                cx.emit(DismissEvent);
            }
            Item::Symbol { symbol, .. } => {
                let buffer = self.project.update(cx, |project, cx| {
                    project.open_buffer_for_symbol(&symbol, cx)
                });
                let workspace = self.workspace.clone();
                cx.spawn_in(window, async move |_, cx| {
                    let buffer = buffer.await?;
                    cx.update(|window, cx| {
                        let snapshot = buffer.read(cx);
                        let start = snapshot.clip_point_utf16(symbol.range.start, Bias::Left);
                        let start = snapshot.point_utf16_to_point(start);
                        Self::open_buffer(&workspace, buffer, start..start, secondary, window, cx)
                    })?
                })
                .detach_and_log_err(cx);
                cx.emit(DismissEvent);
            }
            Item::Command { ix, .. } => {
                if let Some((_, action)) = self.commands.get(ix) {
                    self.run(action.boxed_clone(), window, cx);
                }
            }
            Item::TextSummary { .. } => {
                let search = workspace::DeploySearch {
                    query: Some(self.query.clone()),
                    ..Default::default()
                };
                self.run(Box::new(search), window, cx);
            }
            Item::TextMatch { buffer, range, .. } => {
                Self::open_buffer(&self.workspace, buffer, range, secondary, window, cx).log_err();
                cx.emit(DismissEvent);
            }
        }
    }

    fn dismissed(&mut self, _window: &mut Window, cx: &mut Context<Picker<Self>>) {
        cx.emit(DismissEvent);
    }

    fn render_editor(
        &self,
        editor: &Arc<dyn ErasedEditor>,
        window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Option<Div> {
        let floating = card_radius(cx).is_some();
        Some(
            v_flex()
                .child(
                    h_flex()
                        .px(px(8.))
                        .pt(px(6.))
                        .gap_1()
                        .children(Tab::ALL.map(|tab| self.render_tab(tab, cx))),
                )
                .child(
                    card_field(h_flex().h(px(32.)), true, false, cx)
                        .m(px(8.))
                        .px_2p5()
                        .gap_2()
                        .flex_none()
                        .overflow_hidden()
                        .when(floating, |this| this.text_size(px(14.)))
                        .child(
                            Icon::new(IconName::MagnifyingGlass)
                                .size(IconSize::Small)
                                .color(Color::Muted),
                        )
                        .child(div().flex_1().child(editor.render(window, cx))),
                )
                .when(!floating, |this| {
                    this.border_b_1()
                        .border_color(cx.theme().colors().border_variant)
                }),
        )
    }

    fn render_match(
        &self,
        ix: usize,
        selected: bool,
        _window: &mut Window,
        cx: &mut Context<Picker<Self>>,
    ) -> Option<Self::ListItem> {
        let item = self.items.get(ix)?;
        let muted_icon = |name| Icon::new(name).color(Color::Muted).size(IconSize::Small);
        let muted = |text: SharedString| {
            Label::new(text)
                .size(LabelSize::Small)
                .color(Color::Muted)
                .truncate()
        };
        let row = |icon: Icon, name: HighlightedLabel| {
            h_flex()
                .min_w_0()
                .gap_2()
                .child(icon)
                .child(name.single_line())
        };
        let (content, end) = match item {
            Item::File {
                name,
                name_positions,
                folder,
                folder_positions,
                position,
                ..
            } => {
                let icon = FileIcons::get_icon(Path::new(name.as_ref()), cx).map_or_else(
                    || muted_icon(IconName::File),
                    |path| {
                        Icon::from_path(path)
                            .color(Color::Muted)
                            .size(IconSize::Small)
                    },
                );
                let content = row(
                    icon,
                    HighlightedLabel::new(name.clone(), name_positions.clone()),
                );
                (
                    content.child(
                        HighlightedLabel::new(folder.clone(), folder_positions.clone())
                            .size(LabelSize::Small)
                            .color(Color::Muted)
                            .truncate(),
                    ),
                    position.map(|position| line_label(position.row)),
                )
            }
            Item::Symbol { symbol, positions } => {
                let content = row(
                    muted_icon(symbol_icon(symbol.kind)),
                    HighlightedLabel::new(symbol.name.clone(), positions.clone()),
                );
                let file = match &symbol.path {
                    SymbolLocation::InProject(path) => {
                        path.path.file_name().unwrap_or_default().to_string()
                    }
                    SymbolLocation::OutsideProject { abs_path, .. } => abs_path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned(),
                };
                (
                    content.child(muted(format!("{} · {file}", symbol_word(symbol)).into())),
                    Some(line_label(symbol.range.start.0.row)),
                )
            }
            Item::Command {
                ix,
                name,
                positions,
            } => {
                let content = row(
                    muted_icon(IconName::Command),
                    HighlightedLabel::new(name.clone(), positions.clone()),
                );
                let (_, action) = self.commands.get(*ix)?;
                (
                    content,
                    Some(
                        KeyBinding::for_action_in(&**action, &self.previous_focus, cx)
                            .into_any_element(),
                    ),
                )
            }
            Item::TextSummary {
                matches,
                files,
                capped,
            } => {
                let content = row(
                    muted_icon(IconName::ToolSearch),
                    HighlightedLabel::new(self.query.clone(), Vec::new()),
                );
                (
                    content.child(muted(summary_text(*matches, *files, *capped).into())),
                    None,
                )
            }
            Item::TextMatch {
                range,
                file_name,
                line,
                highlight,
                ..
            } => {
                let content = row(
                    muted_icon(IconName::ToolSearch),
                    HighlightedLabel::from_ranges(line.clone(), vec![highlight.clone()]),
                );
                (
                    content,
                    Some(
                        muted(format!("{file_name}:{}", range.start.row + 1).into())
                            .into_any_element(),
                    ),
                )
            }
        };
        Some(
            ListItem::new(ix)
                .inset(true)
                .spacing(ListItemSpacing::Sparse)
                .toggle_state(selected)
                .child(content)
                .end_slot::<AnyElement>(end),
        )
    }
}

fn line_label(row: u32) -> AnyElement {
    Label::new(format!(":{}", row + 1))
        .size(LabelSize::Small)
        .color(Color::Muted)
        .into_any_element()
}

fn symbol_icon(kind: SymbolKind) -> IconName {
    match kind {
        SymbolKind::Function | SymbolKind::Method | SymbolKind::Constructor => IconName::Function,
        _ => IconName::Code,
    }
}

/// The word of the language before the name ("def", "class"), or else the kind of the symbol.
fn symbol_word(symbol: &Symbol) -> String {
    let word = symbol
        .label
        .text
        .find(symbol.name.as_str())
        .map_or("", |start| symbol.label.text[..start].trim());
    if word.is_empty() {
        format!("{:?}", symbol.kind).to_lowercase()
    } else {
        word.to_string()
    }
}

fn summary_text(matches: usize, files: usize, capped: bool) -> String {
    format!(
        "{matches}{} {} in {files} {}",
        if capped { "+" } else { "" },
        if matches == 1 { "match" } else { "matches" },
        if files == 1 { "file" } else { "files" },
    )
}

fn split_path(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((folder, name)) => (name, folder),
        None => (path, ""),
    }
}

fn contains_query(name: &str, query: &str) -> bool {
    !query.is_empty() && name.to_lowercase().contains(&query.to_lowercase())
}

fn contains_words(name: &str, query: &str) -> bool {
    query
        .split_whitespace()
        .all(|word| contains_query(name, word))
}

fn text_match(buffer: &Entity<Buffer>, range: &Range<text::Anchor>, cx: &App) -> Item {
    let snapshot = buffer.read(cx).snapshot();
    let start = snapshot.offset_to_point(snapshot.summary_for_anchor(&range.start));
    let end = snapshot.offset_to_point(snapshot.summary_for_anchor(&range.end));
    let line_len = snapshot.line_len(start.row);
    let line = snapshot
        .text_for_range(Point::new(start.row, 0)..Point::new(start.row, line_len))
        .collect::<String>();
    let end_column = if end.row == start.row {
        end.column
    } else {
        line_len
    };
    let (line, highlight) = excerpt(&line, start.column as usize..end_column as usize);
    Item::TextMatch {
        file_name: snapshot
            .file()
            .map(|file| file.file_name(cx).to_string())
            .unwrap_or_default()
            .into(),
        buffer: buffer.clone(),
        range: start..end,
        line: line.into(),
        highlight,
    }
}

/// The part of the line around the match, without the indentation.
fn excerpt(line: &str, range: Range<usize>) -> (String, Range<usize>) {
    let indent = line.len() - line.trim_start().len();
    let mut start = indent.min(range.start);
    if range.end > start + EXCERPT_LEN {
        start = line.floor_char_boundary(range.start.saturating_sub(EXCERPT_LEN / 4).max(start));
    }
    let end = line.floor_char_boundary((start + EXCERPT_LEN).min(line.len()));
    let text = line[start..end].to_string();
    let highlight = range.start.min(end) - start..range.end.min(end) - start;
    (text, highlight)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_excerpt() {
        assert_eq!(
            excerpt("    mass: float", 4..8),
            ("mass: float".into(), 0..4)
        );
        // A match in the indentation.
        assert_eq!(excerpt("    x", 1..3), ("   x".into(), 0..2));
        let long = format!("{}mass{}", "é".repeat(300), "x".repeat(300));
        let (text, highlight) = excerpt(&long, 600..604);
        assert_eq!(&text[highlight], "mass");
        assert!(text.len() <= EXCERPT_LEN);
    }

    #[test]
    fn test_query_words() {
        assert!(contains_words("editor: go to line", "go line"));
        assert!(!contains_words("editor: go to line", "mass"));
        assert!(contains_query("Orbit.py", "orbit"));
        assert!(!contains_query("Orbit.py", ""));
    }

    #[test]
    fn test_summary_and_tabs() {
        assert_eq!(summary_text(8, 4, false), "8 matches in 4 files");
        assert_eq!(summary_text(1, 1, false), "1 match in 1 file");
        assert_eq!(summary_text(1000, 12, true), "1000+ matches in 12 files");
        assert_eq!(split_path("src/a/orbit.py"), ("orbit.py", "src/a"));
        assert_eq!(split_path("orbit.py"), ("orbit.py", ""));
        assert_eq!(Tab::Text.next(), Tab::All);
    }
}
