//! The icons of common commands in menus. Only the floating layout uses them.

use super::{ContextMenuEntry, ContextMenuItem};
use crate::{IconName, IconPosition};

/// The icon of a menu command that has none of its own, found by its label so that the
/// same command looks the same in every menu.
pub(super) fn command_icon(label: &str) -> Option<IconName> {
    let label = label.trim_end_matches(['…', '.']);
    Some(match label {
        "New File" => IconName::FileAdd,
        "New Folder" | "Add Folders to Project" => IconName::FolderAdd,
        "New Terminal" | "New Center Terminal" | "Open in Terminal" => IconName::Terminal,
        "Reveal in Finder" | "Reveal in File Explorer" | "Reveal in File Manager" => {
            IconName::FolderOpen
        }
        "Reveal In Project Panel" => IconName::FileTree,
        "Open in Default App" => IconName::ArrowUpRight,
        "Open Markdown Preview" | "Open SVG Preview" | "Quick Look" => IconName::Eye,
        "Find in Folder" | "Search Inside" => IconName::FolderSearch,
        "Cut" => IconName::Scissors,
        "Copy" | "Copy and Trim" | "Duplicate" => IconName::Copy,
        "Paste" => IconName::Notepad,
        "Undo" => IconName::Undo,
        "Redo" => IconName::RotateCw,
        "Select All" => IconName::SelectAll,
        "Clear" => IconName::Eraser,
        "Download" => IconName::Download,
        "Copy Path"
        | "Copy Paths"
        | "Copy Relative Path"
        | "Copy Relative Paths"
        | "Open File Permalink"
        | "Copy File Permalink"
        | "Copy Permalink to Line" => IconName::Link,
        "Restore File" | "Discard Changes" => IconName::RotateCcw,
        "Stage File" | "Stage Folder" => IconName::Plus,
        "Unstage File" | "Unstage Folder" => IconName::Dash,
        "Add to .gitignore"
        | "Add to .git/info/exclude"
        | "Add Files to .gitignore"
        | "Add Files to .git/info/exclude" => IconName::EyeOff,
        "View History" | "View File History" | "View File Histories" | "Local History" => {
            IconName::HistoryRerun
        }
        "Compare Marked Files" | "Open Diff" | "Open Diffs" | "View Diff" => IconName::Diff,
        "Open File" | "View File" | "View Files" => IconName::File,
        "Rename" | "Rename Symbol" => IconName::Pencil,
        "Trash" | "Delete" => IconName::Trash,
        "Remove from Project" | "Close" | "Close Terminal Tab" => IconName::Close,
        "Expand All" => IconName::ExpandVertical,
        "Collapse All" => IconName::ListCollapse,
        "Pin Tab" => IconName::Pin,
        "Unpin Tab" => IconName::Unpin,
        "Make Tab Read-Only" => IconName::Lock,
        "Make Tab Editable" => IconName::LockOff,
        "Go to Definition" => IconName::Code,
        "Find All References" => IconName::MagnifyingGlass,
        "Show Code Actions" => IconName::BoltOutlined,
        "Add to Agent Thread" => IconName::Sparkle,
        "Settings" => IconName::Settings,
        "Keymap" => IconName::Keyboard,
        "Themes" => IconName::Palette,
        "Icon Themes" => IconName::Image,
        "Extensions" => IconName::Blocks,
        "Panel Layout" => IconName::ThreadsSidebarRightOpen,
        "Sign Out" | "Quit Zest" => IconName::Exit,
        // The application menus.
        "New" => IconName::FileAdd,
        "New Window" | "Move to New Window" => IconName::ThisWindow,
        "Open" | "Open Folder" => IconName::FolderOpen,
        "Open Recent" => IconName::HistoryRerun,
        "Open Remote" => IconName::Server,
        "Add Folder to Project" => IconName::FolderAdd,
        "Save" | "Save As" | "Save All" => IconName::Download,
        "Close Editor" | "Close Project" | "Close Window" => IconName::Close,
        "Find" | "Find in Project" | "Search Project" | "Search Everywhere" => {
            IconName::MagnifyingGlass
        }
        "Toggle Line Comment" => IconName::Slash,
        "Expand Selection" => IconName::ExpandVertical,
        "Shrink Selection" => IconName::FoldVertical,
        "Add Cursor Above" | "Move Line Up" => IconName::ArrowUp,
        "Add Cursor Below" | "Move Line Down" => IconName::ArrowDown,
        "Duplicate Selection" => IconName::Copy,
        "Select Next Occurrence" | "Select Previous Occurrence" | "Select All Occurrences" => {
            IconName::SelectAll
        }
        "Select Next Sibling" | "Select Previous Sibling" => IconName::CursorIBeam,
        "Zoom In" => IconName::Plus,
        "Zoom Out" => IconName::Dash,
        "Reset Zoom" | "Reset All Zoom" => IconName::RotateCcw,
        "Toggle Left Dock" => IconName::ThreadsSidebarLeftOpen,
        "Toggle Right Dock" => IconName::ThreadsSidebarRightOpen,
        "Toggle Bottom Dock" => IconName::PanelBottom,
        "Toggle All Docks" => IconName::Screen,
        "Toggle Zen Mode" => IconName::Maximize,
        "Tests" => IconName::TodoComplete,
        "Show Incoming Calls" => IconName::ArrowDownRight,
        "Show Outgoing Calls" => IconName::ArrowUpRight,
        "Command Palette" => IconName::Command,
        "Project Panel" => IconName::FileTree,
        "Outline Panel" => IconName::ListTree,
        "Collab Panel" => IconName::UserGroup,
        "Terminal Panel" => IconName::Terminal,
        "Git Panel" => IconName::GitBranch,
        "Agent Panel" => IconName::Sparkle,
        "Debugger Panel" | "Start Debugger" | "Edit debug.json" => IconName::Debug,
        "Diagnostics" | "Next Problem" | "Previous Problem" => IconName::Warning,
        "Back" => IconName::ArrowLeft,
        "Forward" => IconName::ArrowRight,
        "Go to File" => IconName::File,
        "Go to Symbol in Project"
        | "Go to Declaration"
        | "Go to Type Definition"
        | "Search Symbols" => IconName::Code,
        "Go to Symbol in Editor" => IconName::ListTree,
        "Go to Line/Column" => IconName::Hash,
        "Spawn Task" | "Choose a Task" => IconName::PlayFilled,
        "Edit tasks.json" => IconName::Json,
        "Continue" => IconName::DebugContinue,
        "Step Over" => IconName::DebugStepOver,
        "Step Into" => IconName::DebugStepInto,
        "Step Out" => IconName::DebugStepOut,
        "Toggle Breakpoint" | "Edit Breakpoint" => IconName::DebugBreakpoint,
        "Clear All Breakpoints" => IconName::DebugDisabledBreakpoint,
        "Minimize" => IconName::Minimize,
        "Zoom" => IconName::Maximize,
        "Open Settings" => IconName::Settings,
        "Open Keymap" => IconName::Keyboard,
        "Open Settings File"
        | "Open Project Settings"
        | "Open Project Settings File"
        | "Open Default Settings"
        | "Open Keymap File"
        | "Open Default Key Bindings" => IconName::Json,
        "Select Theme" => IconName::Palette,
        "Select Icon Theme" => IconName::Image,
        "About Zest" => IconName::Info,
        "Check for Updates" => IconName::ArrowCircle,
        "Install CLI" => IconName::Terminal,
        "View Release Notes Locally" | "View Dependency Licenses" => IconName::FileTextOutlined,
        "View Telemetry" => IconName::SignalHigh,
        "Documentation" => IconName::Book,
        "Show Welcome" => IconName::Star,
        "File Bug Report" | "Request Feature" => IconName::Chat,
        "Email Us" => IconName::Envelope,
        "Zed Repository" => IconName::Github,
        "Zed Twitter" | "Join the Team" => IconName::ArrowUpRight,
        // The git menus.
        "Stage All" => IconName::Plus,
        "Unstage All" => IconName::Dash,
        "Restore All Changes" | "Discard Tracked Changes" => IconName::RotateCcw,
        "Stash All" | "Stash Tracked" | "Stash Staged" | "View Stash" => IconName::Archive,
        "Stash Pop" => IconName::BoxOpen,
        "Trash Untracked Files" => IconName::Trash,
        "Fetch" | "Fetch From" => IconName::ArrowCircle,
        "Pull" | "Pull (Rebase)" => IconName::ArrowDown,
        "Push" | "Push To" | "Force Push" => IconName::ArrowUp,
        "Remotes" => IconName::Cloud,
        "Unstaged Changes" | "Staged Changes" => IconName::Diff,
        // The tab bar and the panel buttons.
        "Split Right" => IconName::Split,
        "Split Left" | "Dock Left" => IconName::ThreadsSidebarLeftOpen,
        "Split Up" => IconName::ArrowUp,
        "Split Down" => IconName::ArrowDown,
        "Dock Right" => IconName::ThreadsSidebarRightOpen,
        "Dock Bottom" => IconName::PanelBottom,
        "Flex Width" => IconName::ArrowRightLeft,
        "Fixed Width" => IconName::Lock,
        "Hide Button" => IconName::EyeOff,
        _ => return None,
    })
}

/// Whether the command deletes something that the user made.
pub(super) fn is_destructive(label: &str) -> bool {
    matches!(
        label,
        "Trash" | "Delete" | "Trash Untracked Files" | "Force Push"
    )
}

/// Whether the entry already has something in the place of the icon.
pub(super) fn has_start_slot(entry: &ContextMenuEntry) -> bool {
    let has_icon =
        entry.icon.is_some() || entry.custom_icon_path.is_some() || entry.custom_icon_svg.is_some();
    match entry.toggle {
        Some((position, _)) => position == IconPosition::Start,
        None => has_icon && entry.icon_position == IconPosition::Start,
    }
}

/// Whether a menu gets an icon column: when at least half of its commands have an icon.
/// With fewer, the column would be mostly empty.
pub(super) fn has_icon_column(items: &[ContextMenuItem]) -> bool {
    let (mut commands, mut icons) = (0, 0);
    for item in items {
        let has_icon = match item {
            // A check at the start is in the place of the icon.
            ContextMenuItem::Entry(entry)
                if entry.toggle.is_some()
                    && (has_start_slot(entry) || command_icon(&entry.label).is_none()) =>
            {
                continue;
            }
            ContextMenuItem::Entry(entry) => {
                has_start_slot(entry) || command_icon(&entry.label).is_some()
            }
            ContextMenuItem::Submenu(submenu) => {
                submenu.icon.is_some() || command_icon(&submenu.label).is_some()
            }
            _ => continue,
        };
        commands += 1;
        icons += usize::from(has_icon);
    }
    icons > 0 && icons * 2 >= commands
}
