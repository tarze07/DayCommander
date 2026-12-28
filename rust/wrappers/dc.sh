# DayCommander (Rust) for bash / zsh: after F10 the shell stays in the directory of the
# active panel, like mc. Load it from ~/.bashrc or ~/.zshrc:
#   . /path/to/dc.sh
# then run "dcr" (not "dc", which is the desk calculator on Linux and macOS).
dcr() {
    local file dir
    file=$(mktemp "${TMPDIR:-/tmp}/daycommander-pwd.XXXXXX") || return
    "${DAYCOMMANDER_EXE:-daycommander-rs}" --printwd "$file" "$@"
    dir=$(cat "$file" 2>/dev/null)
    rm -f "$file"
    if [ -n "$dir" ] && [ -d "$dir" ] && [ "$dir" != "$PWD" ]; then
        cd -- "$dir" || return
    fi
}
