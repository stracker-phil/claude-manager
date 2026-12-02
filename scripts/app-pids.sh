# Sourced by scripts that start or stop Claude Manager. `app_pids path/to/claude-manager` lists the app process ids of
# the release or the debug build, whichever the path names, wherever it runs from: its binary without a
# subcommand (the CLI has one), with or without flags.
app_pids() {
  local bundle='Claude Manager'
  [[ "$1" == *"Claude Manager (Debug).app/"* ]] && bundle='Claude Manager \(Debug\)'
  pgrep -f "${bundle}\.app/Contents/MacOS/claude-manager( -[^ ]+)*$"
}
