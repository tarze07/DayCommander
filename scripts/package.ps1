# Packs both Windows builds into ZIP files, checks that each ZIP opens with Windows' own
# Expand-Archive and that the exe inside reports the right version, then writes SHA256SUMS.txt.
# Used by the release workflow and by CI (build.yml), so a broken package fails before a release.
param(
    [Parameter(Mandatory)] [string] $Version,      # e.g. 0.3.0
    [string] $CsExe = "publish/DayCommander.exe",
    [string] $RsExe = "rust/target/release/daycommander-rs.exe",
    [string] $OutDir = "dist"
)
$ErrorActionPreference = "Stop"
$tag = "v$Version"

$packages = @(
    @{ Name = "DayCommander-$tag-win-x64";    Exe = $CsExe; As = "DayCommander.exe";    Expect = "DayCommander $Version" },
    @{ Name = "DayCommander-rs-$tag-win-x64"; Exe = $RsExe; As = "DayCommander-rs.exe"; Expect = "DayCommander (Rust) $Version";
       Extra = @("rust/wrappers/dc.cmd", "rust/wrappers/dc.ps1") }
)

# dc.cmd and dc.ps1 run the exe and then change the shell's directory to the active panel's.
# Check both, with a directory name that needs UTF-8 (cmd.exe reads the file in code page 65001).
function Test-Wrappers([string] $dir, [string] $exeName) {
    $target = Join-Path (Resolve-Path .) ("wrapper-test\Za" + [char]0x17C + [char]0xF3 + [char]0x142 + [char]0x107 + " dir")
    New-Item -ItemType Directory -Force $target | Out-Null
    $out = Join-Path (Resolve-Path .) "wrapper-test\cwd.txt"
    $env:DC_TEST_DIR = $target
    $env:DC_TEST_OUT = $out
    try {
        # cmd.exe: dc.cmd quits "in" the directory, then the exe writes where cmd now is.
        $bat = Join-Path $dir "test-dc.cmd"
        Set-Content -Encoding ascii $bat @(
            '@echo off',
            'cd /d %SystemRoot%',
            'call "%~dp0dc.cmd" --exit-in "%DC_TEST_DIR%"',
            ('"%~dp0' + $exeName + '" --exit-in . --printwd "%DC_TEST_OUT%"')
        )
        Remove-Item $out -ErrorAction Ignore
        cmd /d /c $bat
        $got = [IO.File]::ReadAllText($out)
        if ($got -ne $target) { throw "dc.cmd: expected the directory '$target', got '$got'" }
        Remove-Item $bat

        # Windows PowerShell 5.1 and PowerShell 7.
        foreach ($shell in @("powershell", "pwsh")) {
            Remove-Item $out -ErrorAction Ignore
            $command = "Set-Location `$env:SystemRoot; & '$dir\dc.ps1' --exit-in `$env:DC_TEST_DIR; " +
                "[IO.File]::WriteAllText(`$env:DC_TEST_OUT, (Get-Location).Path)"
            & $shell -NoProfile -ExecutionPolicy Bypass -Command $command
            $got = [IO.File]::ReadAllText($out)
            if ($got -ne $target) { throw "dc.ps1 in ${shell}: expected the directory '$target', got '$got'" }
        }
        Write-Host "OK  dc.cmd and dc.ps1 change the directory"
    } finally {
        Remove-Item -Recurse -Force (Join-Path (Resolve-Path .) "wrapper-test") -ErrorAction Ignore
    }
}

# Started straight from cmd.exe or PowerShell (no dc script), the exe types "cd <dir>" into
# the console after F10, so the shell goes there. Each shell runs in a console of its own;
# after the cd the shell runs the exe once more to write down where it is, then exits.
function Test-ShellFollows([string] $dir, [string] $exeName) {
    $root = Join-Path (Resolve-Path .) "follow-test"
    $target = Join-Path $root ("Za" + [char]0x17C + [char]0xF3 + [char]0x142 + [char]0x107 + " it's & 100%")
    New-Item -ItemType Directory -Force $target | Out-Null
    $out = Join-Path $root "cwd.txt"
    $exe = Join-Path $dir $exeName
    try {
        $cases = @(
            @{ Shell = "cmd"; Args = @("/d", "/k", "`"`"$exe`" --exit-in `"$target`"`"");
               After = " & `"$exe`" --exit-in . --printwd `"$out`" & exit" },
            @{ Shell = "powershell"; Args = @("-NoProfile", "-NoExit", "-Command", "& '$exe' --exit-in '$($target.Replace("'", "''"))'");
               After = "; & '$exe' --exit-in . --printwd '$out'; exit" },
            @{ Shell = "pwsh"; Args = @("-NoProfile", "-NoExit", "-Command", "& '$exe' --exit-in '$($target.Replace("'", "''"))'");
               After = "; & '$exe' --exit-in . --printwd '$out'; exit" }
        )
        foreach ($case in $cases) {
            Remove-Item $out -ErrorAction Ignore
            $env:DAYCOMMANDER_TEST_AFTER_CD = $case.After
            $proc = Start-Process $case.Shell -ArgumentList $case.Args -WorkingDirectory $env:SystemRoot -WindowStyle Hidden -PassThru
            if (-not $proc.WaitForExit(60000)) {
                Stop-Process -Id $proc.Id -Force
                throw "$($case.Shell): the shell did not get the typed cd (still running after 60 s)"
            }
            if (-not (Test-Path $out)) { throw "$($case.Shell): the command after the cd did not run" }
            $got = [IO.File]::ReadAllText($out)
            if ($got -ne $target) { throw "$($case.Shell): expected the directory '$target', got '$got'" }
        }
        Write-Host "OK  cmd, powershell and pwsh follow the panel after F10 (no dc script)"
    } finally {
        Remove-Item Env:DAYCOMMANDER_TEST_AFTER_CD -ErrorAction Ignore
        Remove-Item -Recurse -Force $root -ErrorAction Ignore
    }
}

New-Item -ItemType Directory -Force $OutDir | Out-Null
$staging = Join-Path ([IO.Path]::GetTempPath()) ("dc-package-" + [guid]::NewGuid())
New-Item -ItemType Directory $staging | Out-Null

foreach ($p in $packages) {
    $dir = Join-Path $staging $p.Name
    New-Item -ItemType Directory $dir | Out-Null
    Copy-Item $p.Exe (Join-Path $dir $p.As)
    Copy-Item README.md $dir
    foreach ($extra in @($p.Extra | Where-Object { $_ })) { Copy-Item $extra $dir }

    # 7-Zip writes a plain ZIP (deflate, "/" in paths) that Explorer and every unzip tool open.
    $zip = Join-Path (Resolve-Path $OutDir) "$($p.Name).zip"
    Remove-Item $zip -ErrorAction Ignore
    Push-Location $staging
    try {
        7z a -tzip -mx=9 $zip $p.Name | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "7z could not create $zip" }
    } finally { Pop-Location }
    7z t $zip | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "7z test failed for $zip" }

    # Open it the way Windows does and run the exe from inside.
    $check = Join-Path $staging "check-$($p.Name)"
    Expand-Archive -Path $zip -DestinationPath $check
    $exe = Join-Path (Join-Path $check $p.Name) $p.As
    $out = (& $exe --version | Out-String).Trim()
    if ($out -ne $p.Expect) { throw "$($p.Name).zip: expected '$($p.Expect)', got '$out'" }
    if ($p.Extra) {
        Test-Wrappers (Join-Path $check $p.Name) $p.As
        Test-ShellFollows (Join-Path $check $p.Name) $p.As
    }
    $size = [math]::Round((Get-Item $zip).Length / 1MB, 1)
    Write-Host "OK  $($p.Name).zip  ($size MB)  $out"
}

Push-Location $OutDir
try {
    Get-FileHash *.zip -Algorithm SHA256 |
        ForEach-Object { "{0}  {1}" -f $_.Hash.ToLower(), (Split-Path $_.Path -Leaf) } |
        Set-Content SHA256SUMS.txt
    Get-Content SHA256SUMS.txt
} finally { Pop-Location }
Remove-Item -Recurse -Force $staging
