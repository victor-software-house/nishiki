# Native BusyBox ash startup for the nishiki browser Linux 7.x sandbox.
# Semantic 16-color ANSI escapes follow the active Ghostty theme palette live.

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

_nk_prompt() {
  _rc=$?
  if [ "$_rc" -eq 0 ]; then
    printf '\001\033[1;32m\002➜\001\033[0m\002 '
  else
    printf '\001\033[1;31m\002➜\001\033[0m\002 \001\033[31m\002[%d]\001\033[0m\002 ' "$_rc"
  fi
  printf '\001\033[1;36m\002%s\001\033[0m\002 ' "$(_nk_dir)"
}

PS1='$(_nk_prompt)'
export PS1

if [ -z "${_NK_GREETED:-}" ]; then
  _NK_GREETED=1
  export _NK_GREETED
  printf '\033[90mnishiki · Linux %s on WebAssembly · try \033[0m\033[1;36mnishiki --help\033[0m\n\n' "$(uname -r)"
  nishiki /work/README.md
  printf '\n'
fi
