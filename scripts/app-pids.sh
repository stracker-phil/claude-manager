# Sourced by scripts that start or stop Claude Manager. `app_pids path/to/claude-manager` lists the app process ids of
# the release or the debug build, whichever the path names, wherever it runs from: a process started by the
# bundle's binary path, with any flags or arguments (a first `open <folder>` becomes the app), except the CLI
# client subcommands in `clients`, which ask the running app and never become it.
app_pids() {
  local bundle='Claude Manager'
  [[ "$1" == *"Claude Manager (Debug).app/"* ]] && bundle='Claude Manager \(Debug\)'
  local clients='status|quit|sources|types|files|item|file|session|environment|launch|commands|command|eval|dev'
  pgrep -lf "^/.*/${bundle}\.app/Contents/MacOS/claude-manager( |$)" \
    | grep -vE "/claude-manager( -[^ ]+)* (${clients})( |$)" | cut -d' ' -f1 | grep .
}
