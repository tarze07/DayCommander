# DayCommander (Rust) for PowerShell: after F10 the session stays in the directory
# of the active panel, like mc. Keep this file next to daycommander-rs.exe (or set
# $env:DAYCOMMANDER_EXE) and run it instead of the exe, e.g. with an alias in $PROFILE:
#   Set-Alias dc C:\Tools\DayCommander\dc.ps1
$exe = if ($env:DAYCOMMANDER_EXE) { $env:DAYCOMMANDER_EXE } else { Join-Path $PSScriptRoot 'daycommander-rs.exe' }
$file = Join-Path ([IO.Path]::GetTempPath()) ("daycommander-pwd-" + [guid]::NewGuid() + ".txt")
try {
    & $exe --printwd $file @args
    if (Test-Path -LiteralPath $file) {
        $dir = [IO.File]::ReadAllText($file, [Text.Encoding]::UTF8)
        if ($dir -and (Test-Path -LiteralPath $dir -PathType Container)) { Set-Location -LiteralPath $dir }
    }
} finally {
    Remove-Item -LiteralPath $file -ErrorAction SilentlyContinue
}
