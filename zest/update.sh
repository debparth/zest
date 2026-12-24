#!/bin/bash
# Get the newest Zest from GitHub and install it for this user. Your settings stay. An open Zest continues; start it again.
#   update.sh            install the newest release, if it is newer
#   update.sh v1.34.0-zest.5   install this release, also a trial
#   update.sh --back     go back to the version before the last update, and skip the bad one
#   update.sh --timer    look for a new release each day (systemd user timer); --no-timer stops that
set -euo pipefail
REPO=debparth/zest; A=$HOME/.local/lib/zest; U=$HOME/.config/systemd/user
say() { echo "$1"; notify-send -a Zest -i zest Zest "$1" 2> /dev/null || true; }
main() {
  case "${1:-}" in
  --back)
    [ -d "$A.old" ] || { echo "There is no older version."; exit 1; }
    bad=$(cat "$A/release" 2> /dev/null || true); rm -rf "$A.bad"; mv "$A" "$A.bad"; mv "$A.old" "$A"; mv "$A.bad" "$A.old"
    echo "$bad" > "$A/skip"; say "Back to $(cat "$A/release" 2> /dev/null || echo "your own build")."; exit ;;
  --timer)
    [ -x "$A/update.sh" ] || install -Dm755 "$(readlink -f "$0")" "$A/update.sh"; mkdir -p "$U"
    printf '[Unit]\nDescription=Update Zest\n[Service]\nType=oneshot\nExecStart=%s\n' "$A/update.sh" > "$U/zest-update.service"
    # Persistent: after the computer was off, it runs at the next start.
    printf '[Unit]\nDescription=Update Zest each day\n[Timer]\nOnCalendar=daily\nPersistent=true\nRandomizedDelaySec=10m\n[Install]\nWantedBy=timers.target\n' > "$U/zest-update.timer"
    systemctl --user daemon-reload; systemctl --user enable --now zest-update.timer; exit ;;
  --no-timer) systemctl --user disable --now zest-update.timer; exit ;;
  esac
  local which=latest; [ $# = 0 ] || which=tags/$1
  local json tag url sum have; json=$(curl -fsS --retry 5 --retry-delay 10 --retry-all-errors "https://api.github.com/repos/$REPO/releases/$which")
  tag=$(jq -r .tag_name <<< "$json"); have=$(cat "$A/release" 2> /dev/null || true)
  read -r url sum < <(jq -r '.assets[] | select(.name == "zest-linux-x86_64.tar.gz") | "\(.browser_download_url) \(.digest)"' <<< "$json")
  [[ $url == https://github.com/$REPO/* && $sum == sha256:* ]] || { echo "Release $tag has no package."; exit 1; }
  if [ $# = 0 ]; then
    [ "$tag" != "$have" ] || { echo "$tag is installed already."; exit; }
    [ "$tag" != "$(cat "$A/skip" 2> /dev/null)" ] || { echo "$tag is skipped, because you went back from it."; exit; }
    # A trial version can be newer than the last release.
    [ -z "$have" ] || [ "$(printf '%s\n' "$have" "$tag" | sort -V | tail -1)" = "$tag" ] || { echo "$have is newer than $tag."; exit; }
  fi
  T=$(mktemp -d "$HOME/.cache/zest-update.XXXX"); trap 'rm -rf "$T"' EXIT
  curl -fsSL --retry 5 -o "$T/p.tar.gz" "$url"
  echo "${sum#sha256:}  $T/p.tar.gz" | sha256sum -c --quiet
  tar -C "$T" -xzf "$T/p.tar.gz"
  "$T/zest/zest" --help > /dev/null || { say "The new version $tag does not start here. Nothing changed."; exit 1; }
  if [ -d "$A" ]; then rm -rf "$A.old"; cp -a "$A" "$A.old"; fi
  "$T/zest/install.sh" > /dev/null
  say "Zest is now $tag. Start it again to use it. To go back: $A/update.sh --back"
}
main "$@"
