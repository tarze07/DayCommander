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
    @{ Name = "DayCommander-rs-$tag-win-x64"; Exe = $RsExe; As = "DayCommander-rs.exe"; Expect = "DayCommander (Rust) $Version" }
)

New-Item -ItemType Directory -Force $OutDir | Out-Null
$staging = Join-Path ([IO.Path]::GetTempPath()) ("dc-package-" + [guid]::NewGuid())
New-Item -ItemType Directory $staging | Out-Null

foreach ($p in $packages) {
    $dir = Join-Path $staging $p.Name
    New-Item -ItemType Directory $dir | Out-Null
    Copy-Item $p.Exe (Join-Path $dir $p.As)
    Copy-Item README.md $dir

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
