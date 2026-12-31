#!/bin/sh
# TPM runs this file directly. A standalone install uses run-shell.
set -efu

dir=$(CDPATH='' cd -- "$(dirname -- "$0")" && pwd)
key=$(tmux show-option -gqv @twigmux-key)
previous=$(tmux show-option -gqv @twigmux-active-key)
bindings=$(tmux list-keys -T prefix)
binding_for() {
    printf '%s\n' "$bindings" | awk -v key="$1" '
        $2 == "-T" && $4 == key {print}
        $2 == "-r" && $3 == "-T" && $5 == key {print}
    '
}
if [ -n "$key" ]; then set -- "$key"; else set -- a A; fi
for candidate do
    binding=$(binding_for "$candidate")
    case "$binding" in
        ""|*"display-menu -T twigmux "*) break ;;
        *) candidate= ;;
    esac
done
if [ -n "$previous" ] && [ "$previous" != "$candidate" ]; then
    case $(binding_for "$previous") in
        *"display-menu -T twigmux "*) tmux unbind-key -T prefix "$previous" ;;
    esac
    tmux set-option -gu @twigmux-active-key
fi
if [ -z "$candidate" ]; then
    tmux display-message "twigmux: key in use. Set @twigmux-key to a free key and reload."
    exit 0
fi

helper="$dir/worktrees"
if [ ! -x "$helper" ]; then
    # A plugin manager runs the source checkout. Build once, and after updates.
    helper="$dir/target/release/twigmux"
    set +f
    for source in "$dir"/src/*.rs "$dir/Cargo.toml" "$dir/Cargo.lock" "$dir/twigmux.tmux"; do
        if [ ! -x "$helper" ] || [ "$source" -nt "$helper" ]; then
            tmux display-message "Building twigmux…"
            "$dir/install" --build || { tmux display-message "twigmux build failed. Run ./install --build for details."; exit 1; }
            break
        fi
    done
fi
tmux set-environment -g TWIGMUX_BIN "$helper"
if [ "$candidate" != "${key:-a}" ]; then
    tmux display-message "twigmux: prefix + a is in use. Open the menu with prefix + $candidate."
fi

# Delay path expansion until tmux parses the selected command. This also
# keeps quotes and punctuation in checkout paths out of the command text.
# Leave the user's prefix, layout, and regular tmux shortcuts alone.
split() {
    printf '%s' "if-shell -F '#{e|>=:#{pane_width},140}' {
        split-window -h -c '##{pane_current_path}' 'exec \"\$TWIGMUX_BIN\" $1'
    } {
        split-window -v -c '##{pane_current_path}' 'exec \"\$TWIGMUX_BIN\" $1'
    }"
}

popup() {
    printf '%s' "display-popup -E -w 82% -h $2 -T ' $3 ' -d '##{pane_current_path}' 'exec \"\$TWIGMUX_BIN\" $1'"
}

tmux bind-key -T prefix -N twigmux "$candidate" display-menu -T twigmux \
    "Codex" c "$(split codex)" \
    "Claude Code" a "$(split claude)" \
    "Devin" D "$(split devin)" \
    "" \
    "Open project" p "$(popup projects 70% Projects)" \
    "Switch worktree" w "$(popup switch 65% 'Git worktrees')" \
    "New worktree" n "$(popup create 12 'New Git worktree')"
tmux set-option -g @twigmux-active-key "$candidate"
