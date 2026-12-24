# Functions for resolve.sh and repair.sh. They need "opencode" (or OPENCODE=path), bubblewrap, curl and jq.

# agent <model> <task> <file it may edit>...
# The sandbox is the protection, not the settings of the agent: the folder is read-only except these files,
# .git is hidden (on GitHub it can hold a token), the home folder and the environment are empty.
agent() {
  local model=$1 task=$2 home f r binds=() git bin; shift 2
  home=$(mktemp -d)
  for f in "$@"; do binds+=(--bind "$PWD/$f" "$PWD/$f"); done
  cat > "$home/opencode.json" <<J
{"\$schema":"https://opencode.ai/config.json","share":"disabled","autoupdate":false,"snapshot":false,
 "permission":{"*":"deny","read":"allow","grep":"allow","glob":"allow","list":"allow","edit":"allow"}}
J
  git=(--tmpfs "$PWD/.git"); [ -d .git ] || git=(--ro-bind /dev/null "$PWD/.git")
  bin=$(readlink -f "${OPENCODE:-$(command -v opencode)}")
  timeout "${AGENT_TIMEOUT:-600}" bwrap --die-with-parent --unshare-pid --unshare-ipc --clearenv \
    --ro-bind /usr /usr --symlink usr/bin /bin --symlink usr/lib /lib --symlink usr/lib64 /lib64 --proc /proc --dev /dev --tmpfs /tmp \
    --ro-bind /etc/resolv.conf /etc/resolv.conf --ro-bind /etc/ssl /etc/ssl --ro-bind-try /etc/ca-certificates /etc/ca-certificates \
    --ro-bind-try /etc/nsswitch.conf /etc/nsswitch.conf --ro-bind-try /etc/hosts /etc/hosts \
    --bind "$home" /home/agent --setenv HOME /home/agent --setenv PATH /usr/bin --setenv OPENCODE_CONFIG /home/agent/opencode.json \
    --ro-bind "$bin" /opt/opencode --ro-bind "$PWD" "$PWD" "${git[@]}" "${binds[@]}" --chdir "$PWD" \
    /opt/opencode run -m "$model" "$task" < /dev/null
  r=$?; rm -rf "$home"; return $r
}

# The models to try, best first: models.txt without the ones that are not free any more, then all other free ones.
free_models() {
  local free; free=$(curl -fsS -m 30 --retry 3 https://opencode.ai/zen/v1/models | jq -r '.data[]
    | select(.cost.text.input.price == 0 and .cost.text.output.price == 0 and .capabilities.tools.supported and .open_weights)
    | "opencode/" + .id') || { echo "Cannot get the list of free models." >&2; return 1; }
  { grep -v '^#' zest/update/models.txt | grep -xF "$free" || true; echo "$free"; } | awk 'NF && !seen[$0]++'
}
