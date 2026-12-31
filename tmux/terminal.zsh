# Start a separate tmux session for each ordinary Apple Terminal tab or window.
# Detaching leaves this shell available for "tmux attach".
if [[ -o interactive && -o login && -t 0 && -t 1 &&
      ${TERM_PROGRAM-} == Apple_Terminal && ${TERM-} != dumb &&
      -z ${TMUX-} && -z ${SSH_CONNECTION-} && -z ${SSH_TTY-} &&
      -z ${ZSH_EXECUTION_STRING-} ]] && (( $+commands[tmux] )); then
  command tmux new-session -c "$PWD"
fi
