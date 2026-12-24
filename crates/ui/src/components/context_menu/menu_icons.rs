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
        "Sign Out" => IconName::Exit,
        _ => return None,
    })
}

/// Whether the command deletes something that the user made.
pub(super) fn is_destructive(label: &str) -> bool {
    matches!(label, "Trash" | "Delete")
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
            ContextMenuItem::Entry(entry) if entry.toggle.is_some() => continue,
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
