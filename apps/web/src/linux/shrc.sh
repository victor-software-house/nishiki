# Startup of the shell in the browser Linux.
# The sixteen terminal colours follow the chosen theme.

export CLICOLOR=1
export COLORTERM=truecolor
export LS_COLORS='di=1;36:ln=1;35:ex=1;32:*.rs=33:*.ts=34:*.md=36:*.py=32:*.sql=35:*.sh=1;32'

alias ls='ls --color=auto'
alias ll='ls -la --color=auto'
alias la='ls -A --color=auto'
alias l='ls -CF --color=auto'
alias grep='grep --color=auto'

_nk_dir() {
  case "$PWD" in
    "$HOME") printf '~' ;;
    /) printf '/' ;;
    *) printf '%s' "${PWD##*/}" ;;
  esac
}

# The line editor reads \[ and \] itself, so the colours do not count towards the width of a line.
_nk_prompt() {
  _rc=$?
  if [ "$_rc" -eq 0 ]; then
    printf '%s' '\[\e[1;32m\]➜\[\e[0m\] '
  else
    printf '%s[%d]%s' '\[\e[1;31m\]➜ ' "$_rc" '\[\e[0m\] '
  fi
  printf '%s%s%s' '\[\e[1;36m\]' "$(_nk_dir)" '\[\e[0m\] '
}

PS1='$(_nk_prompt)'
export PS1

if [ -z "${_NK_GREETED:-}" ]; then
  _NK_GREETED=1
  export _NK_GREETED
  printf '\033[90mLinux %s on WebAssembly\033[0m\n\n' "$(uname -r)"
  nishiki /work/README.md
  printf '\n'
fi
