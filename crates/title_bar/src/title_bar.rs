mod application_menu;
pub mod collab;
mod onboarding_banner;
mod plan_chip;
mod update_version;

use crate::application_menu::{ApplicationMenu, show_menus};
use crate::plan_chip::PlanChip;
use agent_settings::{AgentSettings, WindowLayout};
use arrayvec::ArrayVec;
use git_ui_core::worktree_picker::WorktreePicker;
use path::PathStyle;
pub use platform_title_bar::{
    self, DraggedWindowTab, MergeAllWindows, MoveTabToNewWindow, PlatformTitleBar,
    ShowNextWindowTab, ShowPreviousWindowTab,
};
use platform_title_bar::{SystemWindowTabs, TitleBarSettings};
use project::{
    WorktreePaths, delta_checkout_short_name, linked_worktree_short_name, repo_identity_path,
};

#[cfg(not(target_os = "macos"))]
use crate::application_menu::{
    ActivateDirection, ActivateMenuLeft, ActivateMenuRight, OpenApplicationMenu,
};

use auto_update::AutoUpdateStatus;
use call::ActiveCall;
use client::{Client, UserStore, zed_urls};
use command_palette_hooks::CommandPaletteFilter;

use gpui::{
    Action, Anchor, Animation, AnimationExt, AnyElement, AnyView, App, Bounds, ClickEvent, Context,
    CursorStyle, Element, Entity, Focusable, FontWeight, Hsla, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Pixels, Render, StatefulInteractiveElement, Styled, Subscription,
    TaskExt, WeakEntity, Window, actions, canvas, div, pulsating_between,
};
use onboarding_banner::OnboardingBanner;
use project::{
    Project, git_store::GitStoreEvent, project_settings::ProjectSettings,
    trusted_worktrees::TrustedWorktrees,
};
use remote::RemoteConnectionOptions;
use settings::{Settings as _, SettingsStore};

use std::any::TypeId;
use std::cell::Cell;
use std::path::Path;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;
use theme::ActiveTheme;
use ui::{
    Avatar, ButtonLike, ContextMenu, ContextMenuEntry, IconButton, IconWithIndicator, Indicator,
    PopoverMenu, PopoverMenuHandle, TintColor, Tooltip, prelude::*, rems_from_px,
    utils::platform_title_bar_height,
};
use update_version::UpdateVersion;
use util::ResultExt;
use workspace::{
    AccessibleMode, FloatingLayout, MultiWorkspace, TITLE_ROW_HEIGHT, TitleRow,
    ToggleWorktreeSecurity, Workspace,
    item::ItemBufferKind,
    notifications::{NotifyResultExt, NotifyTaskExt as _},
};

use zed_actions::OpenRemote;

pub use onboarding_banner::restore_banner;

const MAX_PROJECT_NAME_LENGTH: usize = 40;

/// The space that stays free in the title bar, to move the window with.
const TITLE_FREE_SPACE: Pixels = px(80.);
/// A tool button with the gap beside it.
const TITLE_TOOL_WIDTH: Pixels = px(32.);
/// Narrower windows show the run target without the file name, then as an icon only.
const RUN_TARGET_DETAIL_MIN_WIDTH: Pixels = px(1000.);
const RUN_TARGET_LABEL_MIN_WIDTH: Pixels = px(760.);

/// The title bar tools that move into the "More" menu when the window is narrow.
#[derive(Copy, Clone, PartialEq, Eq, Debug, Default)]
enum TitleOverflow {
    #[default]
    None,
    /// Git Graph and Project Search.
    Some,
    /// Extensions as well.
    All,
}

impl TitleOverflow {
    /// The space that this overflow gains: the buttons it removes, less the menu's own.
    fn gained(self) -> Pixels {
        match self {
            Self::None => px(0.),
            Self::Some => TITLE_TOOL_WIDTH,
            Self::All => TITLE_TOOL_WIDTH * 2.,
        }
    }

    /// The overflow to use when `free` is what stays free with every button shown.
    fn for_free_space(free: Pixels) -> Self {
        [Self::None, Self::Some]
            .into_iter()
            .find(|overflow| free + overflow.gained() >= TITLE_FREE_SPACE)
            .unwrap_or(Self::All)
    }
}
const MAX_BRANCH_NAME_LENGTH: usize = 40;
const MAX_SHORT_SHA_LENGTH: usize = 8;

actions!(
    collab,
    [
        /// A debug action to simulate an update being available to test the update banner UI.
        SimulateUpdateAvailable
    ]
);

actions!(
    workspace,
    [
        /// Switches to the classic, editor-focused panel layout.
        UseClassicLayout,
        /// Switches to the agentic panel layout.
        UseAgenticLayout,
    ]
);

pub fn init(cx: &mut App) {
    platform_title_bar::PlatformTitleBar::init(cx);

    update_layout_action_filter(cx);

    cx.observe_global::<SettingsStore>(update_layout_action_filter)
        .detach();

    cx.observe_new(|workspace: &mut Workspace, window, cx| {
        let Some(window) = window else {
            return;
        };
        let window_tabs = cx.new(|_| SystemWindowTabs::new());
        workspace.set_window_tabs_item(AnyView::from(window_tabs), cx);
        apply_title_bar_visibility(workspace, window, cx);

        cx.observe_global_in::<SettingsStore>(window, apply_title_bar_visibility)
            .detach();
        cx.observe_window_bounds(window, apply_title_bar_visibility)
            .detach();

        workspace.register_action(|_workspace, _: &UseClassicLayout, _window, cx| {
            set_window_layout(WindowLayout::Editor(None), cx);
        });

        workspace.register_action(|_workspace, _: &UseAgenticLayout, _window, cx| {
            set_window_layout(WindowLayout::Agent(None), cx);
        });

        workspace.register_action(|workspace, _: &SimulateUpdateAvailable, _window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    titlebar.toggle_update_simulation(cx);
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, action: &OpenApplicationMenu, window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| menu.open_menu(action, window, cx));
                    }
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, _: &ActivateMenuRight, window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| {
                            menu.navigate_menus_in_direction(ActivateDirection::Right, window, cx)
                        });
                    }
                });
            }
        });

        #[cfg(not(target_os = "macos"))]
        workspace.register_action(|workspace, _: &ActivateMenuLeft, window, cx| {
            if let Some(titlebar) = workspace
                .titlebar_item()
                .and_then(|item| item.downcast::<TitleBar>().ok())
            {
                titlebar.update(cx, |titlebar, cx| {
                    if let Some(ref menu) = titlebar.application_menu {
                        menu.update(cx, |menu, cx| {
                            menu.navigate_menus_in_direction(ActivateDirection::Left, window, cx)
                        });
                    }
                });
            }
        });
    })
    .detach();
}

fn apply_title_bar_visibility(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let visible = TitleBarSettings::is_title_bar_visible(window, cx);

    if !visible {
        workspace.clear_titlebar_item(window, cx);
    } else if workspace.titlebar_item().is_none() {
        let multi_workspace = workspace.multi_workspace().cloned();
        let item = cx.new(|cx| TitleBar::new("title-bar", workspace, multi_workspace, window, cx));
        workspace.set_titlebar_item(AnyView::from(item), window, cx);
    }

    #[cfg(target_os = "macos")]
    window.set_native_titlebar_visibility(visible);
}

/// Hides or shows the panel layout actions in the command palette based on
/// whether AI is currently disabled.
fn update_layout_action_filter(cx: &mut App) {
    let disable_ai = project::DisableAiSettings::get_global(cx).disable_ai;
    let layout_actions = [
        TypeId::of::<UseClassicLayout>(),
        TypeId::of::<UseAgenticLayout>(),
    ];
    CommandPaletteFilter::update_global(cx, |filter, _| {
        if disable_ai {
            filter.hide_action_types(&layout_actions);
        } else {
            filter.show_action_types(layout_actions.iter());
        }
    });
}

fn set_window_layout(layout: WindowLayout, cx: &App) {
    let fs = <dyn fs::Fs>::global(cx);
    drop(AgentSettings::set_layout(layout, fs, cx));
}

pub struct TitleBar {
    platform_titlebar: Entity<PlatformTitleBar>,
    project: Entity<Project>,
    user_store: Entity<UserStore>,
    client: Arc<Client>,
    workspace: WeakEntity<Workspace>,
    multi_workspace: Option<WeakEntity<MultiWorkspace>>,
    application_menu: Option<Entity<ApplicationMenu>>,
    _subscriptions: Vec<Subscription>,
    banner: Option<Entity<OnboardingBanner>>,
    update_version: Entity<UpdateVersion>,
    screen_share_popover_handle: PopoverMenuHandle<ContextMenu>,
    _diagnostics_subscription: Option<gpui::Subscription>,
    /// Window x of the title row's free part: (left_end, right_start), measured at paint.
    title_row_measure: Rc<Cell<(Pixels, Pixels)>>,
    /// The widths of the left and the right group in the title bar mode, measured at paint.
    title_group_widths: Rc<Cell<(Pixels, Pixels)>>,
    title_overflow: TitleOverflow,
}

impl Render for TitleBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.multi_workspace.is_none() {
            if let Some(mw) = self
                .workspace
                .upgrade()
                .and_then(|ws| ws.read(cx).multi_workspace().cloned())
            {
                self.multi_workspace = Some(mw.clone());
                self.platform_titlebar.update(cx, |titlebar, _cx| {
                    titlebar.set_multi_workspace(mw);
                });
            }
        }

        let title_bar_settings = *TitleBarSettings::get_global(cx);
        let button_layout = title_bar_settings.button_layout;
        let is_git_enabled = ProjectSettings::get_global(cx).git.enabled.status;

        let show_menus = show_menus(cx);
        // In left bar mode the editor tabs draw in the middle of this row, so the
        // collaborators, banner and tools move to the right group.
        let left_bar = FloatingLayout::panel_buttons(cx) == settings::PanelButtonsLocation::LeftBar;
        let title_tools =
            FloatingLayout::panel_buttons(cx) == settings::PanelButtonsLocation::TitleBar;
        // Zen mode leaves only the menu and the window controls.
        let zen_mode = self
            .workspace
            .upgrade()
            .is_some_and(|workspace| workspace.read(cx).is_zen_mode(cx));

        let mut children = <ArrayVec<_, 6>>::new();

        let mut project_name = None;
        let mut repository = None;
        let mut linked_worktree_name = None;
        if let Some(worktree) = self.effective_active_worktree(cx) {
            let path_style = worktree.read(cx).path_style();
            repository = self.get_repository_for_worktree(&worktree, path_style, cx);
            let worktree_abs_path = worktree.read(cx).abs_path();
            project_name = worktree
                .read(cx)
                .root_name()
                .file_name()
                .map(SharedString::from);
            if let Some(repo) = &repository {
                let repo = repo.read(cx);
                let worktree_paths = self.project.read(cx).worktree_paths(cx);
                let delta_checkout =
                    delta_checkout_identity(&worktree_paths, &worktree_abs_path, path_style);
                let identity = match &delta_checkout {
                    Some((source_path, _)) => source_path,
                    None => repo_identity_path(&repo.common_dir_abs_path, path_style),
                };
                linked_worktree_name = delta_checkout
                    .as_ref()
                    .map(|(_, worktree_name)| worktree_name.clone())
                    .or_else(|| {
                        linked_worktree_short_name(
                            repo.linked_worktree_anchor_path(),
                            repo.work_directory_abs_path.as_ref(),
                            path_style,
                        )
                    })
                    .or_else(|| {
                        repo.is_linked_worktree()
                            .then_some(project_name.clone())
                            .flatten()
                    });

                let display_name =
                    if path_style.extension(identity) == Some(std::ffi::OsStr::new("git")) {
                        path_style.file_stem(identity)
                    } else {
                        path_style.file_name(identity)
                    };

                if let Some(repo_name) = display_name.and_then(|n| n.to_str()) {
                    let visible_worktrees_in_repo =
                        self.visible_worktrees_in_repository(repo, path_style, cx);
                    let name = if visible_worktrees_in_repo == 1 {
                        if let Ok(relative) = path_style
                            .strip_prefix(&worktree_abs_path, &*repo.work_directory_abs_path)
                        {
                            if relative.as_os_str().is_empty() {
                                repo_name.to_string()
                            } else {
                                format!(
                                    "{}{}{}",
                                    repo_name,
                                    path_style.primary_separator(),
                                    relative.display()
                                )
                            }
                        } else {
                            repo_name.to_string()
                        }
                    } else {
                        repo_name.to_string()
                    };
                    project_name = Some(SharedString::from(name));
                }
            }
        }

        let project_badge = FloatingLayout::get(cx)
            .and(project_name.as_ref())
            .and_then(|name| name.chars().next())
            .map(|letter| render_project_badge(letter, cx));
        let left_bar_or_floating = FloatingLayout::get(cx).is_some();
        let measure = self.title_row_measure.clone();
        let left_measure = left_bar.then(|| {
            let measure = measure.clone();
            canvas(
                move |bounds, _window, _cx| {
                    let (_, right_start) = measure.get();
                    measure.set((bounds.right() + px(12.), right_start));
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .into_any_element()
        });
        let right_measure = left_bar.then(|| {
            let workspace = self.workspace.clone();
            canvas(
                move |bounds, _window, cx| {
                    let (left_end, _) = measure.get();
                    let right_start = bounds.left() - px(8.);
                    measure.set((left_end, right_start));
                    let title_row = TitleRow {
                        left_end,
                        right_start,
                    };
                    cx.defer(move |cx| {
                        workspace
                            .update(cx, |workspace, cx| workspace.set_title_row(title_row, cx))
                            .log_err();
                    });
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
            .into_any_element()
        });

        // In title bar mode both groups keep their own width, so the free space between
        // them tells which tools have to move into the "More" menu.
        let widths = self.title_group_widths.clone();
        let left_width = title_tools.then(|| {
            let widths = widths.clone();
            measure_bounds(move |bounds, _| widths.set((bounds.size.width, widths.get().1)))
        });
        let right_width = title_tools.then(|| {
            let widths = widths.clone();
            measure_bounds(move |bounds, _| widths.set((widths.get().0, bounds.size.width)))
        });

        children.push(
            h_flex()
                .h_full()
                .gap_0p5()
                .when_some(left_width, |this, measure| {
                    this.relative().flex_none().child(measure)
                })
                .when(left_bar, |this| this.relative().flex_none())
                .when_some(left_measure, |this, measure| this.child(measure))
                .map(|title_bar| {
                    let mut render_project_items = title_bar_settings.show_branch_name
                        || title_bar_settings.show_project_items;
                    title_bar
                        .when_some(
                            self.application_menu.clone().filter(|_| !show_menus),
                            |title_bar, menu| {
                                // Hide the project/branch items to make room when the
                                // menu bar is expanded -- except in accessible mode,
                                // where the menu bar is always expanded but those
                                // controls must still remain reachable.
                                render_project_items &= !menu
                                    .update(cx, |menu, cx| menu.all_menus_shown(cx))
                                    || cx.accessible_mode();
                                title_bar.child(menu)
                            },
                        )
                        .children(self.render_restricted_mode(cx))
                        .when(render_project_items && !zen_mode, |title_bar| {
                            title_bar
                                .when(title_bar_settings.show_project_items, |title_bar| {
                                    title_bar
                                        .children(self.render_project_host(cx))
                                        .when_some(project_badge, |title_bar, badge| {
                                            title_bar.child(badge)
                                        })
                                        .child(
                                            div()
                                                .when(left_bar_or_floating, |this| {
                                                    this.font_weight(FontWeight::MEDIUM)
                                                })
                                                .child(self.render_project_name(
                                                    project_name,
                                                    window,
                                                    cx,
                                                )),
                                        )
                                })
                                .when_some(
                                    repository.filter(|_| is_git_enabled),
                                    |title_bar, repository| {
                                        title_bar.children(self.render_worktree_and_branch(
                                            repository,
                                            linked_worktree_name,
                                            cx,
                                        ))
                                    },
                                )
                        })
                })
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .into_any_element(),
        );

        let collaborators =
            (!zen_mode).then(|| self.render_collaborator_list(window, cx).into_any_element());
        let banner = (title_bar_settings.show_onboarding_banner && !zen_mode)
            .then(|| self.banner.clone())
            .flatten()
            .map(|banner| banner.into_any_element());
        let mut right_leading: Vec<AnyElement> = Vec::new();
        if left_bar || title_tools {
            right_leading.extend(collaborators);
            right_leading.extend(banner);
        } else {
            children.extend(collaborators);
            children.extend(banner);
        }
        let tools = self.render_title_tools(window, cx).filter(|_| !zen_mode);

        let status = self.client.status();
        let status = &*status.borrow();
        let user = self.user_store.read(cx).current_user();
        let is_signing_in = user.is_none()
            && matches!(
                status,
                client::Status::Authenticating
                    | client::Status::Authenticated
                    | client::Status::Connecting
            );
        let is_signed_out_or_auth_error = user.is_none()
            && matches!(
                status,
                client::Status::SignedOut | client::Status::AuthenticationError
            );

        children.push(
            h_flex()
                .pr_1()
                .gap_1()
                .when(left_bar, |this| this.relative().flex_none())
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .when_some(right_measure, |this, measure| this.child(measure))
                .when_some(right_width, |this, measure| {
                    this.relative().flex_none().child(measure)
                })
                .children(tools)
                .children(right_leading)
                .child(self.render_call_controls(window, cx))
                .when(!zen_mode, |this| {
                    this.children(self.render_connection_status(status, cx))
                        .child(self.update_version.clone())
                        .when(
                            user.is_none()
                                && is_signed_out_or_auth_error
                                && TitleBarSettings::get_global(cx).show_sign_in,
                            |this| this.child(self.render_sign_in_button(cx)),
                        )
                        .when(is_signing_in, |this| {
                            this.child(
                                Label::new("Signing in…")
                                    .size(LabelSize::Small)
                                    .color(Color::Muted)
                                    .with_animation(
                                        "signing-in",
                                        Animation::new(Duration::from_secs(2))
                                            .repeat()
                                            .with_easing(pulsating_between(0.4, 0.8)),
                                        |label, delta| label.alpha(delta),
                                    ),
                            )
                        })
                        .when(TitleBarSettings::get_global(cx).show_user_menu, |this| {
                            this.child(self.render_user_menu_button(cx))
                        })
                })
                .into_any_element(),
        );

        if title_tools {
            let title_bar = cx.weak_entity();
            let overflow = self.title_overflow;
            children.push(measure_bounds(move |row, cx| {
                let (left, right) = widths.get();
                let free = row.size.width - left - right - overflow.gained();
                let next = TitleOverflow::for_free_space(free);
                if next != overflow {
                    let title_bar = title_bar.clone();
                    cx.defer(move |cx| {
                        title_bar
                            .update(cx, |this, cx| {
                                this.title_overflow = next;
                                cx.notify();
                            })
                            .log_err();
                    });
                }
            }));
        }

        if show_menus {
            self.platform_titlebar.update(cx, |this, _| {
                this.set_button_layout(button_layout);
                this.set_children(
                    self.application_menu
                        .clone()
                        .map(|menu| menu.into_any_element()),
                );
            });

            let height = FloatingLayout::get(cx)
                .map_or_else(|| platform_title_bar_height(window), |_| TITLE_ROW_HEIGHT);
            let title_bar_color = self.platform_titlebar.update(cx, |platform_titlebar, cx| {
                platform_titlebar.title_bar_color(window, cx)
            });

            v_flex()
                .w_full()
                .child(self.platform_titlebar.clone().into_any_element())
                .child(
                    h_flex()
                        .bg(title_bar_color)
                        .h(height)
                        .pl_2()
                        .justify_between()
                        .w_full()
                        .children(children),
                )
                .into_any_element()
        } else {
            self.platform_titlebar.update(cx, |this, _| {
                this.set_button_layout(button_layout);
                this.set_children(children);
            });
            self.platform_titlebar.clone().into_any_element()
        }
    }
}

impl TitleBar {
    pub fn new(
        id: impl Into<ElementId>,
        workspace: &Workspace,
        multi_workspace: Option<WeakEntity<MultiWorkspace>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let project = workspace.project().clone();
        let git_store = project.read(cx).git_store().clone();
        let user_store = workspace.app_state().user_store.clone();
        let client = workspace.app_state().client.clone();
        let active_call = ActiveCall::global(cx);

        let platform_style = PlatformStyle::platform();
        let application_menu = match platform_style {
            PlatformStyle::Mac => {
                if option_env!("ZED_USE_CROSS_PLATFORM_MENU").is_some() {
                    Some(cx.new(|cx| ApplicationMenu::new(window, cx)))
                } else {
                    None
                }
            }
            PlatformStyle::Linux | PlatformStyle::Windows => {
                Some(cx.new(|cx| ApplicationMenu::new(window, cx)))
            }
        };

        let mut subscriptions = Vec::new();
        subscriptions.push(
            cx.observe(&workspace.weak_handle().upgrade().unwrap(), |_, _, cx| {
                cx.notify()
            }),
        );

        subscriptions.push(cx.observe(&active_call, |this, _, cx| this.active_call_changed(cx)));
        subscriptions.push(
            cx.subscribe(&git_store, move |_, _, event, cx| match event {
                GitStoreEvent::ActiveRepositoryChanged(_)
                | GitStoreEvent::RepositoryUpdated(_, _, true) => {
                    cx.notify();
                }
                _ => {}
            }),
        );
        subscriptions.push(cx.observe(&user_store, |_a, _, cx| cx.notify()));
        if let Some(workspace_entity) = workspace.weak_handle().upgrade() {
            subscriptions.push(cx.subscribe(
                &workspace_entity,
                |_, _, event: &workspace::Event, cx| {
                    if matches!(event, workspace::Event::WorktreeCreationChanged) {
                        cx.notify();
                    }
                },
            ));
        }
        subscriptions.push(cx.observe(workspace.left_dock(), |_, _, cx| cx.notify()));
        subscriptions.push(cx.observe(workspace.right_dock(), |_, _, cx| cx.notify()));
        subscriptions.push(cx.observe_button_layout_changed(window, |_, _, cx| cx.notify()));
        if let Some(trusted_worktrees) = TrustedWorktrees::try_get_global(cx) {
            subscriptions.push(cx.subscribe(&trusted_worktrees, |_, _, _, cx| {
                cx.notify();
            }));
        }

        let update_version = cx.new(|cx| UpdateVersion::new(cx));
        let platform_titlebar = cx.new(|cx| {
            let mut titlebar = PlatformTitleBar::new(id, cx).without_system_window_tabs();
            if let Some(mw) = multi_workspace.clone() {
                titlebar = titlebar.with_multi_workspace(mw);
            }
            titlebar
        });

        let banner = None;

        let mut this = Self {
            platform_titlebar,
            application_menu,
            workspace: workspace.weak_handle(),
            multi_workspace,
            project,
            user_store,
            client,
            _subscriptions: subscriptions,
            banner,
            update_version,
            screen_share_popover_handle: PopoverMenuHandle::default(),
            _diagnostics_subscription: None,
            title_row_measure: Rc::new(Cell::new((px(0.), px(0.)))),
            title_group_widths: Rc::new(Cell::new((px(0.), px(0.)))),
            title_overflow: TitleOverflow::default(),
        };

        this.observe_diagnostics(cx);

        this
    }

    fn worktree_count(&self, cx: &App) -> usize {
        self.project.read(cx).visible_worktrees(cx).count()
    }

    fn toggle_update_simulation(&mut self, cx: &mut Context<Self>) {
        self.update_version
            .update(cx, |banner, cx| banner.update_simulation(cx));
        cx.notify();
    }

    /// Returns the worktree to display in the title bar.
    /// - Prefer the worktree owning the project's active repository
    /// - Fall back to the first visible worktree
    pub fn effective_active_worktree(&self, cx: &App) -> Option<Entity<project::Worktree>> {
        let project = self.project.read(cx);

        if let Some(repo) = project.active_repository(cx) {
            let repo = repo.read(cx);
            let repo_path = &repo.work_directory_abs_path;

            for worktree in project.visible_worktrees(cx) {
                let worktree_path = worktree.read(cx).abs_path();
                if worktree_path == *repo_path || worktree_path.starts_with(repo_path.as_ref()) {
                    return Some(worktree);
                }
            }
        }

        project.visible_worktrees(cx).next()
    }

    fn get_repository_for_worktree(
        &self,
        worktree: &Entity<project::Worktree>,
        path_style: PathStyle,
        cx: &App,
    ) -> Option<Entity<project::git_store::Repository>> {
        let project = self.project.read(cx);
        let git_store = project.git_store().read(cx);
        let worktree_path = worktree.read(cx).abs_path();

        git_store
            .repositories()
            .values()
            .filter(|repo| {
                let repo_path = &repo.read(cx).work_directory_abs_path;
                worktree_path == *repo_path
                    || path_style.starts_with(&worktree_path, repo_path.as_ref())
            })
            .max_by_key(|repo| repo.read(cx).work_directory_abs_path.as_os_str().len())
            .cloned()
    }

    fn visible_worktrees_in_repository(
        &self,
        repository: &project::git_store::Repository,
        path_style: PathStyle,
        cx: &App,
    ) -> usize {
        let repo_path = &repository.work_directory_abs_path;
        self.project
            .read(cx)
            .visible_worktrees(cx)
            .filter(|worktree| {
                let worktree_path = worktree.read(cx).abs_path();
                worktree_path == *repo_path
                    || path_style.starts_with(&worktree_path, repo_path.as_ref())
            })
            .count()
    }

    fn render_remote_project_connection(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let workspace = self.workspace.clone();

        let options = self.project.read(cx).remote_connection_options(cx)?;
        let host: SharedString = options.display_name().into();

        let (tooltip_title, icon) = match options {
            RemoteConnectionOptions::Ssh(_) => ("Remote Project", IconName::Server),
            RemoteConnectionOptions::Wsl(_) => ("Remote Project", IconName::Linux),
            RemoteConnectionOptions::Docker(_dev_container_connection) => {
                ("Dev Container", IconName::Box)
            }
            #[cfg(any(test, feature = "test-support"))]
            RemoteConnectionOptions::Mock(_) => ("Mock Remote Project", IconName::Server),
        };

        let (indicator_color, meta) = match self.project.read(cx).remote_connection_state(cx)? {
            remote::ConnectionState::Connecting => (Color::Info, format!("Connecting to: {host}")),
            remote::ConnectionState::Connected => (Color::Success, format!("Connected to: {host}")),
            remote::ConnectionState::HeartbeatMissed => (
                Color::Warning,
                format!("Connection attempt to {host} missed. Retrying..."),
            ),
            remote::ConnectionState::Reconnecting => (
                Color::Warning,
                format!("Lost connection to {host}. Reconnecting..."),
            ),
            remote::ConnectionState::Disconnected => {
                (Color::Error, format!("Disconnected from {host}"))
            }
        };

        let icon_color = match self.project.read(cx).remote_connection_state(cx)? {
            remote::ConnectionState::Connecting => Color::Info,
            remote::ConnectionState::Connected => Color::Default,
            remote::ConnectionState::HeartbeatMissed => Color::Warning,
            remote::ConnectionState::Reconnecting => Color::Warning,
            remote::ConnectionState::Disconnected => Color::Error,
        };

        let meta = SharedString::from(meta);

        Some(
            PopoverMenu::new("remote-project-menu")
                .menu(move |window, cx| {
                    let workspace_entity = workspace.upgrade()?;
                    let fs = workspace_entity.read(cx).project().read(cx).fs().clone();
                    Some(recent_projects::RemoteServerProjects::popover(
                        fs,
                        workspace.clone(),
                        None,
                        window,
                        cx,
                    ))
                })
                .trigger_with_tooltip(
                    ButtonLike::new("remote_project")
                        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                        .child(
                            h_flex()
                                .gap_2()
                                .max_w_32()
                                .child(
                                    IconWithIndicator::new(
                                        Icon::new(icon).size(IconSize::Small).color(icon_color),
                                        Some(Indicator::dot().color(indicator_color)),
                                    )
                                    .indicator_border_color(Some(
                                        cx.theme().colors().title_bar_background,
                                    ))
                                    .into_any_element(),
                                )
                                .child(Label::new(host).size(LabelSize::Small).truncate()),
                        ),
                    move |_window, cx| {
                        Tooltip::with_meta(
                            tooltip_title,
                            Some(&OpenRemote::default()),
                            meta.clone(),
                            cx,
                        )
                    },
                )
                .anchor(gpui::Anchor::TopLeft)
                .into_any_element(),
        )
    }

    pub fn render_restricted_mode(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let has_restricted_worktrees =
            TrustedWorktrees::has_restricted_worktrees(&self.project.read(cx).worktree_store(), cx);
        if !has_restricted_worktrees {
            return None;
        }

        let button = Button::new("restricted_mode_trigger", "Restricted Mode")
            .style(ButtonStyle::Tinted(TintColor::Warning))
            .label_size(LabelSize::Small)
            .color(Color::Warning)
            .start_icon(
                Icon::new(IconName::Warning)
                    .size(IconSize::Small)
                    .color(Color::Warning),
            )
            .tooltip(|_, cx| {
                Tooltip::with_meta(
                    "You're in Restricted Mode",
                    Some(&ToggleWorktreeSecurity),
                    "Mark this project as trusted and unlock all features",
                    cx,
                )
            })
            .on_click({
                cx.listener(move |this, _, window, cx| {
                    this.workspace
                        .update(cx, |workspace, cx| {
                            workspace.show_worktree_trust_security_modal(true, window, cx)
                        })
                        .log_err();
                })
            });

        if ui::utils::MACOS_SDK_26_OR_LATER {
            // Make up for Tahoe's traffic light buttons having less spacing around them
            Some(div().child(button).ml_0p5().into_any_element())
        } else {
            Some(button.into_any_element())
        }
    }

    pub fn render_project_host(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.project.read(cx).is_via_remote_server() {
            return self.render_remote_project_connection(cx);
        }

        if self.project.read(cx).is_disconnected(cx) {
            return Some(
                Button::new("disconnected", "Disconnected")
                    .disabled(true)
                    .color(Color::Disabled)
                    .label_size(LabelSize::Small)
                    .into_any_element(),
            );
        }

        let host = self.project.read(cx).host()?;
        let host_user = self.user_store.read(cx).get_cached_user(host.user_id)?;
        let participant_index = self
            .user_store
            .read(cx)
            .participant_indices()
            .get(&host_user.legacy_id)?;

        Some(
            Button::new("project_owner_trigger", host_user.username.clone())
                .color(Color::Player(participant_index.0))
                .label_size(LabelSize::Small)
                .tab_index(0isize)
                .tooltip(move |_, cx| {
                    let tooltip_title = format!(
                        "{} is sharing this project. Click to follow.",
                        host_user.username
                    );

                    Tooltip::with_meta(tooltip_title, None, "Click to Follow", cx)
                })
                .on_click({
                    let host_peer_id = host.peer_id;
                    cx.listener(move |this, _, window, cx| {
                        this.workspace
                            .update(cx, |workspace, cx| {
                                workspace.follow(host_peer_id, window, cx);
                            })
                            .log_err();
                    })
                })
                .into_any_element(),
        )
    }

    fn render_project_name(
        &self,
        name: Option<SharedString>,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let workspace = self.workspace.clone();

        let is_project_selected = name.is_some();

        let display_name = if let Some(ref name) = name {
            util::truncate_and_trailoff(name, MAX_PROJECT_NAME_LENGTH)
        } else {
            "Open Recent Project".to_string()
        };

        let is_sidebar_open = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).sidebar_open())
            .unwrap_or(false)
            && PlatformTitleBar::is_multi_workspace_enabled(cx);

        let is_threads_list_view_active = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).is_threads_list_view_active(cx))
            .unwrap_or(false);

        if is_sidebar_open && is_threads_list_view_active {
            return self
                .render_recent_projects_popover(display_name, is_project_selected, cx)
                .into_any_element();
        }

        let focus_handle = workspace
            .upgrade()
            .map(|w| w.read(cx).focus_handle(cx))
            .unwrap_or_else(|| cx.focus_handle());

        let window_project_groups: Vec<_> = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).project_group_keys())
            .unwrap_or_default();

        PopoverMenu::new("recent-projects-menu")
            .menu(move |window, cx| {
                Some(recent_projects::RecentProjects::popover(
                    workspace.clone(),
                    window_project_groups.clone(),
                    None,
                    focus_handle.clone(),
                    window,
                    cx,
                ))
            })
            .trigger_with_tooltip(
                Button::new("project_name_trigger", display_name)
                    .label_size(LabelSize::Small)
                    .tab_index(0isize)
                    .when(self.worktree_count(cx) > 1, |this| {
                        this.end_icon(
                            Icon::new(IconName::ChevronDown)
                                .size(IconSize::XSmall)
                                .color(Color::Muted),
                        )
                    })
                    .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                    .when(!is_project_selected, |s| s.color(Color::Muted)),
                move |_window, cx| {
                    Tooltip::for_action("Recent Projects", &zed_actions::OpenRecent::default(), cx)
                },
            )
            .anchor(gpui::Anchor::TopLeft)
            .into_any_element()
    }

    fn render_recent_projects_popover(
        &self,
        display_name: String,
        is_project_selected: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let workspace = self.workspace.clone();

        let focus_handle = workspace
            .upgrade()
            .map(|w| w.read(cx).focus_handle(cx))
            .unwrap_or_else(|| cx.focus_handle());

        let window_project_groups: Vec<_> = self
            .multi_workspace
            .as_ref()
            .and_then(|mw| mw.upgrade())
            .map(|mw| mw.read(cx).project_group_keys())
            .unwrap_or_default();

        PopoverMenu::new("sidebar-title-recent-projects-menu")
            .menu(move |window, cx| {
                Some(recent_projects::RecentProjects::popover(
                    workspace.clone(),
                    window_project_groups.clone(),
                    None,
                    focus_handle.clone(),
                    window,
                    cx,
                ))
            })
            .trigger_with_tooltip(
                Button::new("project_name_trigger", display_name)
                    .label_size(LabelSize::Small)
                    .tab_index(0isize)
                    .when(self.worktree_count(cx) > 1, |this| {
                        this.end_icon(
                            Icon::new(IconName::ChevronDown)
                                .size(IconSize::XSmall)
                                .color(Color::Muted),
                        )
                    })
                    .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                    .when(!is_project_selected, |s| s.color(Color::Muted)),
                move |_window, cx| {
                    Tooltip::for_action("Recent Projects", &zed_actions::OpenRecent::default(), cx)
                },
            )
            .anchor(gpui::Anchor::TopLeft)
    }

    fn render_worktree_and_branch(
        &self,
        repository: Entity<project::git_store::Repository>,
        linked_worktree_name: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let workspace = self.workspace.upgrade()?;

        let (branch_name, icon_info, is_detached_head) = {
            let repo = repository.read(cx);

            let is_detached_head = repo.branch.is_none();

            let branch_name = repo
                .branch
                .as_ref()
                .map(|branch| branch.name())
                .map(|name| util::truncate_and_trailoff(name, MAX_BRANCH_NAME_LENGTH))
                .or_else(|| {
                    repo.head_commit.as_ref().map(|commit| {
                        commit
                            .sha
                            .chars()
                            .take(MAX_SHORT_SHA_LENGTH)
                            .collect::<String>()
                    })
                });

            let status = repo.status_summary();
            let tracked = status.index + status.worktree;
            let icon_info = if status.conflict > 0 {
                (IconName::Warning, Color::VersionControlConflict)
            } else if tracked.modified > 0 {
                (IconName::SquareDot, Color::VersionControlModified)
            } else if tracked.added > 0 || status.untracked > 0 {
                (IconName::SquarePlus, Color::VersionControlAdded)
            } else if tracked.deleted > 0 {
                (IconName::SquareMinus, Color::VersionControlDeleted)
            } else {
                (IconName::GitBranch, Color::Muted)
            };

            (branch_name, icon_info, is_detached_head)
        };

        let ahead = repository
            .read(cx)
            .branch
            .as_ref()
            .and_then(|branch| branch.upstream.as_ref()?.tracking.status())
            .map(|status| status.ahead);
        let settings = TitleBarSettings::get_global(cx);
        let effective_repository = Some(repository);

        let worktree_label: SharedString = linked_worktree_name.unwrap_or_else(|| "main".into());

        let (creation_in_progress, is_switch) = self
            .workspace
            .upgrade()
            .map(|ws| {
                let creation = ws.read(cx).active_worktree_creation();
                (creation.label.clone(), creation.is_switch)
            })
            .unwrap_or((None, false));
        let is_creating = creation_in_progress.is_some();

        let display_label: SharedString = if let Some(ref name) = creation_in_progress {
            if is_switch {
                format!("Loading {}…", name).into()
            } else {
                format!("Creating {}…", name).into()
            }
        } else {
            worktree_label.clone()
        };

        let worktree_button = settings.show_worktree_name.then(|| {
            let project = self.project.clone();
            let workspace_handle = workspace.downgrade();
            PopoverMenu::new("worktree-picker-menu")
                .menu(move |window, cx| {
                    // When opened from the title bar, focus is on the trigger
                    // button (not a dock), so `focused_dock` is `None`. That's
                    // fine — there's no prior dock focus to restore.
                    Some(cx.new(|cx| {
                        WorktreePicker::new(project.clone(), workspace_handle.clone(), window, cx)
                    }))
                })
                .trigger_with_tooltip(
                    Button::new("worktree_picker_trigger", display_label)
                        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                        .label_size(LabelSize::Small)
                        .color(Color::Muted)
                        .tab_index(0isize)
                        .loading(is_creating)
                        .start_icon(
                            Icon::new(IconName::GitWorktree)
                                .size(IconSize::XSmall)
                                .color(Color::Muted),
                        ),
                    move |_window, cx| {
                        Tooltip::with_meta(
                            "Worktree",
                            Some(&zed_actions::git::Worktree),
                            format!("Currently In Use: {}", worktree_label),
                            cx,
                        )
                    },
                )
                .anchor(gpui::Anchor::TopLeft)
        });

        let branch_picker = branch_name.and_then(|branch_name| {
            settings.show_branch_name.then(|| {
                let branch_tooltip_label = branch_name.clone();
                let (branch_icon, branch_icon_color) = if settings.show_branch_status_icon {
                    icon_info
                } else {
                    (IconName::GitBranch, Color::Muted)
                };

                let trigger = if is_detached_head {
                    Button::new("project_branch_trigger", "Create Branch")
                        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                        .label_size(LabelSize::Small)
                        .tab_index(0isize)
                        .start_icon(
                            Icon::new(IconName::GitBranchPlus)
                                .size(IconSize::XSmall)
                                .color(Color::Muted),
                        )
                } else {
                    Button::new("project_branch_trigger", branch_name)
                        .selected_style(ButtonStyle::Tinted(TintColor::Accent))
                        .label_size(LabelSize::Small)
                        .color(Color::Muted)
                        .tab_index(0isize)
                        .start_icon(
                            Icon::new(branch_icon)
                                .size(IconSize::XSmall)
                                .color(branch_icon_color),
                        )
                };

                PopoverMenu::new("branch-menu")
                    .menu(move |window, cx| {
                        git_ui_core::build_branch_picker(
                            workspace.downgrade(),
                            effective_repository.clone(),
                            window,
                            cx,
                        )
                    })
                    .trigger_with_tooltip(trigger, move |_window, cx| {
                        let meta = if is_detached_head {
                            format!("Detached HEAD: {}", branch_tooltip_label)
                        } else {
                            format!("Currently Checked Out: {}", branch_tooltip_label)
                        };
                        Tooltip::with_meta(
                            "Branch & Stash",
                            Some(&zed_actions::git::Branch),
                            meta,
                            cx,
                        )
                    })
                    .anchor(gpui::Anchor::TopLeft)
            })
        });

        if worktree_button.is_none() && branch_picker.is_none() {
            return None;
        }

        let show_separator = worktree_button.is_some() && branch_picker.is_some();
        // Floating layout: the number of commits to push.
        let ahead_label = FloatingLayout::get(cx)
            .and(ahead)
            .filter(|ahead| *ahead > 0)
            .map(|ahead| {
                h_flex()
                    .ml_1()
                    .gap_0p5()
                    .child(
                        Icon::new(IconName::ArrowUp)
                            .size(IconSize::XSmall)
                            .color(Color::Muted),
                    )
                    .child(
                        Label::new(ahead.to_string())
                            .size(LabelSize::Small)
                            .color(Color::Muted),
                    )
            });

        Some(
            h_flex()
                .gap_px()
                .children(worktree_button)
                .when(show_separator, |this| {
                    this.child(
                        Label::new("/")
                            .size(LabelSize::Small)
                            .color(Color::Muted)
                            .alpha(0.25),
                    )
                })
                .children(branch_picker)
                .children(ahead_label)
                .into_any_element(),
        )
    }

    /// The run, debug, panel and utility buttons at the start of the right group,
    /// shown only when the panel buttons live in the title bar.
    fn render_title_tools(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let floating = FloatingLayout::get(cx)?;
        if FloatingLayout::panel_buttons(cx) != settings::PanelButtonsLocation::TitleBar {
            return None;
        }
        let workspace = self.workspace.upgrade()?;
        let (left_open, right_open, has_right_panels, panel_buttons) = {
            let workspace = workspace.read(cx);
            let right_dock = workspace.right_dock().read(cx);
            (
                workspace.left_dock().read(cx).is_open(),
                right_dock.is_open(),
                right_dock.has_panel_buttons(window, cx),
                workspace.title_bar_panel_buttons(),
            )
        };
        let overflow = self.title_overflow;
        panel_buttons.update(cx, |buttons, cx| {
            buttons.set_left_out(
                match overflow {
                    TitleOverflow::None => &[],
                    TitleOverflow::Some | TitleOverflow::All => &["GitGraphPanel"],
                },
                cx,
            )
        });
        let window_width = window.viewport_size().width;
        let line = floating.outline_color(cx);
        let idle = ui::idle_tool_color(cx);
        // The name of the tab, when the tab is a file.
        let current_file = workspace.read(cx).active_item(cx).map(|item| {
            (item.buffer_kind(cx) == ItemBufferKind::Singleton && item.project_path(cx).is_some())
                .then(|| item.tab_content_text(0, cx))
        });

        // After a task has run, the selector names it and the run button repeats it.
        let last_task = self
            .project
            .read(cx)
            .task_store()
            .read(cx)
            .task_inventory()
            .and_then(|inventory| inventory.read(cx).last_scheduled_task(None))
            .map(|(_, task)| task.resolved_label);
        let has_last_task = last_task.is_some();
        let run_target = match last_task {
            Some(label) => Some((IconName::Terminal, label, None)),
            None => current_file.map(|name| {
                (
                    IconName::FileCode,
                    "Current File".to_string(),
                    name.map(|name| format!("· {}", util::truncate_and_trailoff(&name, 24))),
                )
            }),
        };
        let run_target = run_target.map(|(icon, label, detail)| {
            let workspace = self.workspace.clone();
            PopoverMenu::new("title-run-menu")
                .menu(move |window, cx| workspace::run_menu(&workspace, window, cx))
                .anchor(Anchor::TopLeft)
                .trigger(RunTarget {
                    icon,
                    label: (window_width >= RUN_TARGET_LABEL_MIN_WIDTH)
                        .then(|| util::truncate_and_trailoff(&label, 32).into()),
                    detail: detail
                        .filter(|_| window_width >= RUN_TARGET_DETAIL_MIN_WIDTH)
                        .map(Into::into),
                    open: false,
                    on_click: None,
                })
        });

        let mut row = h_flex()
            .flex_none()
            .gap_0p5()
            .children(run_target)
            .child(title_tool_button(
                "title-run",
                IconName::PlayFilled,
                Color::Success,
                if has_last_task {
                    "Run Again"
                } else {
                    "Run Task"
                },
                Box::new(zed_actions::Rerun {
                    reevaluate_context: true,
                    ..Default::default()
                }),
                false,
            ));
        if let Some(debug) = cx.build_action("debugger::Start", None).log_err() {
            row = row.child(title_tool_button(
                "title-debug",
                IconName::Debug,
                idle,
                "Debug",
                debug,
                false,
            ));
        }
        row = row
            .child(title_tool_divider(line))
            .child(title_tool_button(
                "title-left-dock",
                if left_open {
                    IconName::ThreadsSidebarLeftOpen
                } else {
                    IconName::ThreadsSidebarLeftClosed
                },
                idle,
                "Toggle Left Dock",
                Box::new(workspace::ToggleLeftDock),
                left_open,
            ))
            .children(has_right_panels.then(|| {
                title_tool_button(
                    "title-right-dock",
                    if right_open {
                        IconName::ThreadsSidebarRightOpen
                    } else {
                        IconName::ThreadsSidebarRightClosed
                    },
                    idle,
                    "Toggle Right Dock",
                    Box::new(workspace::ToggleRightDock),
                    right_open,
                )
            }))
            .child(panel_buttons);
        row = row
            .child(title_tool_divider(line))
            .children((overflow == TitleOverflow::None).then(|| {
                title_tool_button(
                    "title-search",
                    IconName::MagnifyingGlass,
                    idle,
                    "Project Search",
                    Box::new(workspace::DeploySearch::default()),
                    false,
                )
            }))
            .children((overflow != TitleOverflow::All).then(|| {
                title_tool_button(
                    "title-extensions",
                    IconName::Blocks,
                    idle,
                    "Extensions",
                    Box::new(zed_actions::Extensions::default()),
                    false,
                )
            }))
            .child(title_tool_button(
                "title-settings",
                IconName::Settings,
                idle,
                "Settings",
                Box::new(zed_actions::OpenSettings),
                false,
            ))
            .children((overflow != TitleOverflow::None).then(|| render_more_menu(overflow)))
            .child(title_tool_divider(line));
        Some(row.into_any_element())
    }

    fn active_call_changed(&mut self, cx: &mut Context<Self>) {
        self.observe_diagnostics(cx);
        cx.notify();
    }

    fn observe_diagnostics(&mut self, cx: &mut Context<Self>) {
        let diagnostics = ActiveCall::global(cx)
            .read(cx)
            .room()
            .and_then(|room| room.read(cx).diagnostics().cloned());

        if let Some(diagnostics) = diagnostics {
            self._diagnostics_subscription = Some(cx.observe(&diagnostics, |_, _, cx| cx.notify()));
        } else {
            self._diagnostics_subscription = None;
        }
    }

    fn share_project(&mut self, cx: &mut Context<Self>) {
        let active_call = ActiveCall::global(cx);
        let project = self.project.clone();
        active_call
            .update(cx, |call, cx| call.share_project(project, cx))
            .detach_and_log_err(cx);
    }

    fn unshare_project(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        let active_call = ActiveCall::global(cx);
        let project = self.project.clone();
        active_call
            .update(cx, |call, cx| call.unshare_project(project, cx))
            .log_err();
    }

    fn render_connection_status(
        &self,
        status: &client::Status,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match status {
            client::Status::ConnectionError
            | client::Status::ConnectionLost
            | client::Status::Reauthenticating
            | client::Status::Reconnecting
            | client::Status::ReconnectionError { .. } => Some(
                div()
                    .id("disconnected")
                    .child(Icon::new(IconName::Disconnected).size(IconSize::Small))
                    .tooltip(Tooltip::text("Disconnected"))
                    .into_any_element(),
            ),
            client::Status::UpgradeRequired => {
                let auto_updater = auto_update::AutoUpdater::get(cx);
                let label = match auto_updater.map(|auto_update| auto_update.read(cx).status()) {
                    Some(AutoUpdateStatus::Updated { .. }) => "Please restart Zest to Collaborate",
                    Some(AutoUpdateStatus::Installing { .. })
                    | Some(AutoUpdateStatus::Downloading { .. })
                    | Some(AutoUpdateStatus::Checking) => "Updating...",
                    Some(AutoUpdateStatus::Idle)
                    | Some(AutoUpdateStatus::Errored { .. })
                    | None => "Please update Zest to Collaborate",
                };

                Some(
                    Button::new("connection-status", label)
                        .label_size(LabelSize::Small)
                        .on_click(|_, window, cx| {
                            if let Some(auto_updater) = auto_update::AutoUpdater::get(cx)
                                && auto_updater.read(cx).status().is_updated()
                            {
                                workspace::reload(cx);
                                return;
                            }
                            auto_update::check(&Default::default(), window, cx);
                        })
                        .into_any_element(),
                )
            }
            _ => None,
        }
    }

    pub fn render_sign_in_button(&mut self, _: &mut Context<Self>) -> Button {
        let client = self.client.clone();
        let workspace = self.workspace.clone();
        Button::new("sign_in", "Sign In")
            .label_size(LabelSize::Small)
            .tab_index(0isize)
            .on_click(move |_, window, cx| {
                let client = client.clone();
                let workspace = workspace.clone();
                window
                    .spawn(cx, async move |mut cx| {
                        client
                            .sign_in_with_optional_connect(true, cx)
                            .await
                            .notify_workspace_async_err(workspace, &mut cx);
                    })
                    .detach();
            })
    }

    pub fn render_user_menu_button(&mut self, cx: &mut Context<Self>) -> impl Element {
        let show_update_button = self.update_version.read(cx).show_update_in_menu_bar();

        let user_store = self.user_store.clone();
        let workspace = self.workspace.clone();
        let user = user_store.read(cx).current_user();

        let user_avatar = user.as_ref().map(|u| u.avatar_uri.clone());
        let username = user.as_ref().map(|u| u.username.clone());

        let is_signed_in = user.is_some();

        let current_organization = user_store.read(cx).current_organization();
        let business_organization = current_organization
            .as_ref()
            .filter(|organization| !organization.is_personal);
        let organizations: Vec<_> = user_store
            .read(cx)
            .organizations()
            .iter()
            .map(|organization| {
                let plan = user_store.read(cx).plan_for_organization(&organization.id);
                (organization.clone(), plan)
            })
            .collect();

        let show_user_picture = TitleBarSettings::get_global(cx).show_user_picture;

        let trigger = if is_signed_in && show_user_picture {
            let avatar = user_avatar.map(|avatar| Avatar::new(avatar)).map(|avatar| {
                if show_update_button {
                    avatar.indicator(
                        div()
                            .absolute()
                            .bottom_0()
                            .right_0()
                            .child(Indicator::dot().color(Color::Accent)),
                    )
                } else {
                    avatar
                }
            });

            ButtonLike::new("user-menu")
                .aria_label("User menu")
                .tab_index(0isize)
                .child(
                    h_flex()
                        .when_some(business_organization, |this, organization| {
                            this.gap_2()
                                .child(Label::new(&organization.name).size(LabelSize::Small))
                        })
                        .children(avatar),
                )
        } else {
            ButtonLike::new("user-menu")
                .aria_label("User menu")
                .tab_index(0isize)
                .child(Icon::new(IconName::ChevronDown).size(IconSize::Small))
        };

        PopoverMenu::new("user-menu")
            .trigger(trigger)
            .menu(move |window, cx| {
                let username = username.clone();
                let current_organization = current_organization.clone();
                let organizations = organizations.clone();
                let user_store = user_store.clone();
                let workspace = workspace.clone();

                let ai_enabled = !project::DisableAiSettings::get_global(cx).disable_ai;
                let current_layout = AgentSettings::get_layout(cx);
                let is_editor = matches!(current_layout, WindowLayout::Editor(_));
                let is_agent = matches!(current_layout, WindowLayout::Agent(_));
                let is_custom = matches!(current_layout, WindowLayout::Custom(_));

                ContextMenu::build(window, cx, |menu, _, _cx| {
                    menu.when(is_signed_in, |this| {
                        let username = username.clone();
                        this.custom_entry(
                            move |_window, _cx| {
                                let username = username.clone().unwrap_or_default();

                                h_flex()
                                    .w_full()
                                    .justify_between()
                                    .child(Label::new(username))
                                    .into_any_element()
                            },
                            move |_, cx| {
                                cx.open_url(&zed_urls::account_url(cx));
                            },
                        )
                        .separator()
                    })
                    .when(show_update_button, |this| {
                        this.custom_entry(
                            move |_window, _cx| {
                                h_flex()
                                    .w_full()
                                    .gap_1()
                                    .justify_between()
                                    .child(
                                        Label::new("Restart to update Zest").color(Color::Accent),
                                    )
                                    .child(
                                        Icon::new(IconName::Download)
                                            .size(IconSize::Small)
                                            .color(Color::Accent),
                                    )
                                    .into_any_element()
                            },
                            move |_, cx| {
                                workspace::reload(cx);
                            },
                        )
                        .separator()
                    })
                    .when(is_signed_in, |this| {
                        let mut this = this.header("Organization");

                        for (organization, plan) in &organizations {
                            let organization = organization.clone();
                            let plan = *plan;

                            let is_current =
                                current_organization
                                    .as_ref()
                                    .is_some_and(|current_organization| {
                                        current_organization.id == organization.id
                                    });

                            this = this.custom_entry(
                                {
                                    let organization = organization.clone();
                                    move |_window, _cx| {
                                        h_flex()
                                            .w_full()
                                            .gap_4()
                                            .justify_between()
                                            .child(
                                                h_flex()
                                                    .gap_1()
                                                    .child(Label::new(&organization.name))
                                                    .when(is_current, |this| {
                                                        this.child(
                                                            Icon::new(IconName::Check)
                                                                .color(Color::Accent),
                                                        )
                                                    }),
                                            )
                                            .children(plan.map(|plan| PlanChip::new(plan)))
                                            .into_any_element()
                                    }
                                },
                                {
                                    let user_store = user_store.clone();
                                    let workspace = workspace.clone();
                                    move |window, cx| {
                                        let task = user_store.update(cx, |user_store, cx| {
                                            user_store
                                                .set_current_organization(organization.clone(), cx)
                                        });
                                        task.detach_and_notify_err(workspace.clone(), window, cx);
                                    }
                                },
                            );
                        }

                        this.separator()
                    })
                    .action("Settings", zed_actions::OpenSettings.boxed_clone())
                    .action("Keymap", Box::new(zed_actions::OpenKeymap))
                    .action(
                        "Themes…",
                        zed_actions::theme_selector::Toggle::default().boxed_clone(),
                    )
                    .action(
                        "Icon Themes…",
                        zed_actions::icon_theme_selector::Toggle::default().boxed_clone(),
                    )
                    .action(
                        "Extensions",
                        zed_actions::Extensions::default().boxed_clone(),
                    )
                    .when(ai_enabled, |menu| {
                        menu.separator()
                            .submenu("Panel Layout", move |menu, _window, _cx| {
                                menu.toggleable_entry(
                                    "Classic",
                                    is_editor,
                                    IconPosition::Start,
                                    Some(UseClassicLayout.boxed_clone()),
                                    move |window, cx| {
                                        window.dispatch_action(UseClassicLayout.boxed_clone(), cx);
                                    },
                                )
                                .toggleable_entry(
                                    "Agentic",
                                    is_agent,
                                    IconPosition::Start,
                                    Some(UseAgenticLayout.boxed_clone()),
                                    move |window, cx| {
                                        window.dispatch_action(UseAgenticLayout.boxed_clone(), cx);
                                    },
                                )
                                .when(is_custom, |menu| {
                                    menu.item(
                                        ContextMenuEntry::new("Custom")
                                            .toggleable(IconPosition::Start, true)
                                            .disabled(true),
                                    )
                                })
                            })
                    })
                    .when(is_signed_in, |this| {
                        this.separator()
                            .action("Sign Out", client::SignOut.boxed_clone())
                    })
                })
                .into()
            })
            .anchor(Anchor::TopRight)
    }
}

/// An invisible child that fills its parent and reports the parent's bounds.
fn measure_bounds(report: impl FnOnce(Bounds<Pixels>, &mut App) + 'static) -> AnyElement {
    canvas(
        move |bounds, _window, cx| report(bounds, cx),
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
    .into_any_element()
}

/// The chip that names what the run button runs, and opens the run menu.
#[derive(IntoElement)]
struct RunTarget {
    icon: IconName,
    label: Option<SharedString>,
    detail: Option<SharedString>,
    open: bool,
    on_click: Option<Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>>,
}

impl Clickable for RunTarget {
    fn on_click(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }

    fn cursor_style(self, _: CursorStyle) -> Self {
        self
    }
}

impl Toggleable for RunTarget {
    fn toggle_state(mut self, open: bool) -> Self {
        self.open = open;
        self
    }
}

impl RenderOnce for RunTarget {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let idle = ui::idle_tool_color(cx);
        let colors = cx.theme().colors();
        h_flex()
            .id("title-run-target")
            .h(px(26.))
            .mr_1()
            .px(px(10.))
            .gap_1p5()
            .rounded(px(8.))
            .cursor_pointer()
            .map(|this| {
                if self.open {
                    this.bg(colors.element_selected)
                } else {
                    this.bg(colors.text_accent.opacity(0.1))
                        .hover(|style| style.bg(colors.element_selected))
                        .tooltip(Tooltip::text("Run Menu"))
                }
            })
            .child(Icon::new(self.icon).size(IconSize::Small))
            .children(
                self.label
                    .map(|label| Label::new(label).size(LabelSize::Small)),
            )
            .children(
                self.detail
                    .map(|detail| Label::new(detail).size(LabelSize::Small).color(idle)),
            )
            .child(
                Icon::new(IconName::ChevronDown)
                    .size(IconSize::XSmall)
                    .color(idle),
            )
            .when_some(self.on_click, |this, on_click| {
                this.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(move |event, window, cx| {
                        cx.stop_propagation();
                        on_click(event, window, cx)
                    })
            })
    }
}

/// A 30 px icon button of the title bar tool row, drawn in the accent colour when `selected`.
fn title_tool_button(
    id: &'static str,
    icon: IconName,
    color: Color,
    label: &'static str,
    action: Box<dyn Action>,
    selected: bool,
) -> AnyElement {
    let click_action = action.boxed_clone();
    h_flex()
        .size(px(30.))
        .flex_none()
        .justify_center()
        .child(
            IconButton::new(id, icon)
                .icon_size(IconSize::Custom(rems_from_px(18_f32)))
                .icon_color(color)
                .toggle_state(selected)
                .selected_icon_color(Color::Accent)
                .aria_label(label)
                .tab_index(0isize)
                .tooltip(move |_window, cx| Tooltip::for_action(label, action.as_ref(), cx))
                .on_click(move |_, window, cx| {
                    window.dispatch_action(click_action.boxed_clone(), cx)
                }),
        )
        .into_any_element()
}

/// The menu with the tools that have no room in the title bar.
fn render_more_menu(overflow: TitleOverflow) -> impl IntoElement {
    PopoverMenu::new("title-more-menu")
        .menu(move |window, cx| {
            Some(ContextMenu::build(window, cx, |menu, _, cx| {
                let entry = |label: &'static str, icon, action: Box<dyn Action>| {
                    let for_click = action.boxed_clone();
                    ContextMenuEntry::new(label)
                        .icon(icon)
                        .icon_color(Color::Muted)
                        .action(action)
                        .handler(move |window, cx| {
                            window.dispatch_action(for_click.boxed_clone(), cx)
                        })
                };
                // Looked up by name: a failed lookup logs and adds no entry.
                let git_graph = cx.build_action("git_graph::Open", None).log_err();
                menu.when_some(git_graph, |menu, action| {
                    menu.item(entry("Git Graph", IconName::GitGraph, action))
                })
                .item(entry(
                    "Project Search",
                    IconName::MagnifyingGlass,
                    Box::new(workspace::DeploySearch::default()),
                ))
                .when(overflow == TitleOverflow::All, |menu| {
                    menu.item(entry(
                        "Extensions",
                        IconName::Blocks,
                        Box::new(zed_actions::Extensions::default()),
                    ))
                })
            }))
        })
        .anchor(Anchor::TopRight)
        .trigger_with_tooltip(
            IconButton::new("title-more", IconName::Ellipsis)
                .icon_size(IconSize::Custom(rems_from_px(18_f32)))
                .icon_color(Color::Muted)
                .aria_label("More Tools"),
            Tooltip::text("More Tools"),
        )
}

fn title_tool_divider(color: Hsla) -> AnyElement {
    div()
        .w(px(1.))
        .h(px(16.))
        .mx(px(6.))
        .flex_none()
        .bg(color)
        .into_any_element()
}

/// The round badge with the project's first letter, shown before its name.
fn render_project_badge(letter: char, cx: &App) -> AnyElement {
    let colors = cx.theme().colors();
    h_flex()
        .size(px(18.))
        .flex_none()
        .justify_center()
        .rounded_full()
        .bg(gpui::linear_gradient(
            135.,
            gpui::linear_color_stop(
                colors.version_control_added.blend(colors.text.opacity(0.3)),
                0.,
            ),
            gpui::linear_color_stop(colors.version_control_added, 1.),
        ))
        .text_size(px(11.))
        .font_weight(FontWeight::BOLD)
        .text_color(colors.background)
        .child(letter.to_uppercase().to_string())
        .into_any_element()
}

fn delta_checkout_identity<'a>(
    worktree_paths: &'a WorktreePaths,
    folder_path: &Path,
    path_style: PathStyle,
) -> Option<(&'a Path, SharedString)> {
    let clone = worktree_paths.delta_clone(folder_path)?;
    let worktree_name = delta_checkout_short_name(clone, folder_path, path_style)?;
    let (source_path, _) = worktree_paths
        .ordered_pairs()
        .find(|(_, folder)| folder.as_path() == folder_path)?;
    Some((source_path, worktree_name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use fs::Fs as _;
    use gpui::{
        AnyWindowHandle, Empty, EntityId, SystemWindowTab, SystemWindowTabController,
        TestAppContext, VisualTestContext,
    };
    use platform_title_bar::SidebarWindowControls;
    use settings::{SidebarSide, TitleBarVisibility};

    #[test]
    fn test_title_overflow_grows_as_the_free_space_shrinks() {
        for (free, expected) in [
            (300., TitleOverflow::None),
            (80., TitleOverflow::None),
            (79., TitleOverflow::Some),
            (48., TitleOverflow::Some),
            (47., TitleOverflow::All),
            (-200., TitleOverflow::All),
        ] {
            assert_eq!(TitleOverflow::for_free_space(px(free)), expected, "{free}");
        }
    }

    #[gpui::test]
    async fn test_title_bar_visibility(cx: &mut TestAppContext) {
        let (workspace, cx) = init_test(TitleBarVisibility::Never, cx).await;
        assert_eq!(chrome(&workspace, cx), Chrome::HIDDEN);

        set_visibility(Some(TitleBarVisibility::Always), cx);
        assert_eq!(chrome(&workspace, cx), Chrome::SHOWN);
        let title_bar = title_bar_id(&workspace, cx);

        cx.update_global::<SettingsStore, _>(|store, cx| {
            store.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show_menus = Some(true);
            });
        });
        cx.run_until_parked();
        assert_eq!(title_bar_id(&workspace, cx), title_bar);

        toggle_fullscreen(&workspace, cx);
        assert_eq!(
            chrome(&workspace, cx),
            Chrome {
                title_bar: true,
                ..Chrome::HIDDEN
            }
        );

        set_visibility(Some(TitleBarVisibility::HideInFullScreen), cx);
        assert_eq!(chrome(&workspace, cx), Chrome::HIDDEN);

        toggle_fullscreen(&workspace, cx);
        assert_eq!(chrome(&workspace, cx), Chrome::SHOWN);

        toggle_fullscreen(&workspace, cx);
        assert_eq!(chrome(&workspace, cx), Chrome::HIDDEN);

        toggle_fullscreen(&workspace, cx);
        set_visibility(Some(TitleBarVisibility::Never), cx);
        assert_eq!(chrome(&workspace, cx), Chrome::HIDDEN);

        set_visibility(None, cx);
        assert_eq!(chrome(&workspace, cx), Chrome::SHOWN);
    }

    #[gpui::test]
    async fn test_window_tabs_stay_mounted_without_title_bar(cx: &mut TestAppContext) {
        let other_window = cx.add_window(|_, _| Empty);
        let (workspace, cx) = init_test(TitleBarVisibility::Never, cx).await;
        workspace.update_in(cx, |_, window, cx| {
            let workspace_window = window.window_handle();
            SystemWindowTabController::add_tab(
                cx,
                workspace_window.window_id(),
                Vec::from([
                    SystemWindowTab::new(SharedString::from("workspace"), workspace_window),
                    SystemWindowTab::new(
                        SharedString::from("other"),
                        AnyWindowHandle::from(other_window),
                    ),
                ]),
            );
            SystemWindowTabController::set_visible(cx, true);
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(chrome(&workspace, cx), Chrome::HIDDEN);
        assert!(window_tabs_mounted(cx));

        set_visibility(Some(TitleBarVisibility::HideInFullScreen), cx);
        assert_eq!(chrome(&workspace, cx), Chrome::SHOWN);
        assert!(window_tabs_mounted(cx));

        toggle_fullscreen(&workspace, cx);
        assert_eq!(chrome(&workspace, cx), Chrome::HIDDEN);
        assert!(window_tabs_mounted(cx));
    }

    #[derive(Debug, PartialEq)]
    struct Chrome {
        title_bar: bool,
        left_sidebar: SidebarWindowControls,
        right_sidebar: SidebarWindowControls,
    }

    impl Chrome {
        const SHOWN: Self = Self {
            title_bar: true,
            left_sidebar: SidebarWindowControls {
                traffic_lights: cfg!(target_os = "macos"),
                left: !cfg!(target_os = "macos"),
                right: false,
            },
            right_sidebar: SidebarWindowControls {
                traffic_lights: false,
                left: false,
                right: !cfg!(target_os = "macos"),
            },
        };
        const HIDDEN: Self = Self {
            title_bar: false,
            left_sidebar: NO_WINDOW_CONTROLS,
            right_sidebar: NO_WINDOW_CONTROLS,
        };
    }

    const NO_WINDOW_CONTROLS: SidebarWindowControls = SidebarWindowControls {
        traffic_lights: false,
        left: false,
        right: false,
    };

    #[gpui::test]
    async fn test_delta_checkout_identity(cx: &mut TestAppContext) {
        let (_workspace, cx) = init_test(TitleBarVisibility::Always, cx).await;
        let fs = fs::FakeFs::new(cx.executor());
        let source = Path::new(util::path!("/repo"));
        let clone = Path::new(util::path!("/store/clones/thread-alpha/repo.git"));
        let checkout = Path::new(util::path!("/store/worktrees/thread-alpha/repo"));
        let source_objects = source.join(".git").join("objects");
        for directory in [
            source_objects.clone(),
            clone.join("delta"),
            clone.join("objects").join("info"),
            checkout.to_path_buf(),
        ] {
            fs.create_dir(&directory).await.unwrap();
        }
        for (file, content) in [
            (
                source.join(".git").join("HEAD"),
                "ref: refs/heads/main\n".to_string(),
            ),
            (clone.join("HEAD"), "ref: refs/heads/feature\n".to_string()),
            (clone.join("delta").join("copy-baseline"), String::new()),
            (
                clone.join("objects").join("info").join("alternates"),
                format!("{}\n", source_objects.display()),
            ),
            (
                checkout.join(".git"),
                format!("gitdir: {}\n", clone.display()),
            ),
        ] {
            fs.insert_file(file, content.into_bytes()).await;
        }
        let project = Project::test(fs, [source, checkout], cx).await;
        project
            .update(cx, |project, cx| project.git_scans_complete(cx))
            .await;

        let identities = project.read_with(cx, |project, cx| {
            let worktree_paths = project.worktree_paths(cx);
            [source, checkout].map(|folder_path| {
                delta_checkout_identity(&worktree_paths, folder_path, PathStyle::local())
                    .map(|(source_path, worktree_name)| (source_path.to_path_buf(), worktree_name))
            })
        });
        assert_eq!(
            identities,
            [
                None,
                Some((source.to_path_buf(), SharedString::from("thread-alpha")))
            ]
        );
    }

    async fn init_test(
        visibility: TitleBarVisibility,
        cx: &mut TestAppContext,
    ) -> (Entity<Workspace>, &mut VisualTestContext) {
        cx.update(|cx| {
            let mut settings = SettingsStore::test(cx);
            settings.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show = Some(visibility);
            });
            cx.set_global(settings);
            cx.set_global(db::AppDatabase::test_new());
            theme_settings::init(theme::LoadThemes::JustBase, cx);
            command_palette_hooks::init(cx);
        });
        let project = Project::test(fs::FakeFs::new(cx.executor()), [], cx).await;
        cx.update(|cx| {
            let project = project.read(cx);
            call::init(project.client(), project.user_store(), cx);
            init(cx);
        });
        let (workspace, cx) =
            cx.add_window_view(|window, cx| Workspace::test_new(project, window, cx));
        cx.run_until_parked();
        (workspace, cx)
    }

    fn set_visibility(visibility: Option<TitleBarVisibility>, cx: &mut VisualTestContext) {
        cx.update_global::<SettingsStore, _>(|store, cx| {
            store.update_user_settings(cx, |settings| {
                settings.title_bar.get_or_insert_default().show = visibility;
            });
        });
        cx.run_until_parked();
    }

    fn toggle_fullscreen(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) {
        workspace.update_in(cx, |_, window, _| window.toggle_fullscreen());
        cx.run_until_parked();
    }

    fn chrome(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Chrome {
        workspace.update_in(cx, |workspace, window, cx| Chrome {
            title_bar: workspace.titlebar_item().is_some(),
            left_sidebar: SidebarWindowControls::new(SidebarSide::Left, window, cx),
            right_sidebar: SidebarWindowControls::new(SidebarSide::Right, window, cx),
        })
    }

    fn title_bar_id(workspace: &Entity<Workspace>, cx: &mut VisualTestContext) -> Option<EntityId> {
        workspace.read_with(cx, |workspace, _| {
            workspace.titlebar_item().map(|item| item.entity_id())
        })
    }

    fn window_tabs_mounted(cx: &mut VisualTestContext) -> bool {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.debug_bounds("system-window-tabs")
            .is_some_and(|bounds| bounds.size.height > px(0.))
    }
}
