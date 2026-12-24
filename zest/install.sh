#!/bin/bash
# Installs Zest (Zed with the Kuana look) for this user only.
# From a release package: the programs are beside this file. From the source: build.sh made them.
# Never touches the packaged Zed or ~/.config/zed.
set -eu
R=$(dirname "$(readlink -f "$0")"); T=$R/../../target/release-fast; [ ! -e "$R/cli" ] || T=$R
A=~/.local/lib/zest; C=~/.config/zest; I=~/.local/share/icons/hicolor
mkdir -p $A/bin $A/libexec ~/.local/bin ~/.local/share/applications $I/scalable/apps $C/themes
install -m755 "$T"/cli $A/bin/zed.new; mv $A/bin/zed.new $A/bin/zed
install -m755 "$T"/zest $A/libexec/zed-editor.new; mv $A/libexec/zed-editor.new $A/libexec/zed-editor
ln -sfn $A/bin/zed ~/.local/bin/zest
install -m644 "$R"/icon/zest.svg $I/scalable/apps/zest.svg
for s in 16 24 32 48 64 128 256 512; do
  mkdir -p $I/${s}x$s/apps; command -v rsvg-convert > /dev/null || break; rsvg-convert -w $s -h $s "$R"/icon/zest.svg -o $I/${s}x$s/apps/zest.png
done
# Settings: only when there are none, so a later run keeps the user's changes.
[ -e $C/settings.json ] || cp "$R/settings.json" $C/settings.json
[ -e $C/themes/kuana-ember.json ] || cp "$R/kuana-ember.json" $C/themes/
cat > ~/.local/share/applications/dev.zed.Zest.desktop <<D
[Desktop Entry]
Version=1.0
Type=Application
Name=Zest
GenericName=Code Editor
Comment=Edit code (Zed with the Kuana look)
TryExec=$HOME/.local/bin/zest
StartupNotify=true
Exec=$HOME/.local/bin/zest %F
Icon=zest
Categories=Utility;TextEditor;Development;IDE;
Keywords=zed;kuana;editor;code;
Actions=NewWorkspace;

[Desktop Action NewWorkspace]
Exec=$HOME/.local/bin/zest --new %F
Name=Open a new workspace
D
update-desktop-database ~/.local/share/applications 2>/dev/null || true
gtk-update-icon-cache -qtf $I 2>/dev/null || true
# update.sh compares this with the newest release. A build from the source has no release.
if [ -e "$R/release" ]; then cp "$R/release" $A/release; else rm -f $A/release; fi
[ ! -e "$R/update.sh" ] || install -m755 "$R/update.sh" $A/update.sh
echo installed
