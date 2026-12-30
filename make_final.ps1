# Makes the crew's final build on this PC, as GitHub does (.github/workflows/final.yml), and publishes it there: for as long as GitHub gives
# the project no machine to build on. It never uses the files of this folder, only what everybody sent: a clean copy of the branch main.
#   .\make_final.ps1            if something new was sent since the last final build
#   .\make_final.ps1 -Again     in any case
param([switch]$Again)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$env:Path = "$env:USERPROFILE\github-tools\git\cmd;$env:USERPROFILE\github-tools\gh\bin;$env:USERPROFILE\.cargo\bin;$env:Path"
if (-not (Get-Command x86_64-w64-mingw32-clang -ErrorAction SilentlyContinue)) {
    $linker = Get-ChildItem "$env:LOCALAPPDATA\Microsoft\WinGet\Packages\MartinStorsjo.LLVM-MinGW*\*\bin\x86_64-w64-mingw32-clang.exe" -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $linker) { throw 'LLVM-MinGW is missing. CLAUDE.md says which one and where from.' }
    $env:Path = "$($linker.DirectoryName);$env:Path"
}
$home_ = Join-Path $env:USERPROFILE 'rebirth-final'
$copy = Join-Path $home_ 'src'
$env:CARGO_TARGET_DIR = Join-Path $home_ 't'
Set-Location -LiteralPath $PSScriptRoot
$from = git remote get-url origin
$name = $from -replace '^https://github\.com/', '' -replace '\.git$', ''
if (Test-Path -LiteralPath "$copy\.git") {
    git -C $copy fetch -q origin main
    git -C $copy reset -q --hard origin/main
} else {
    New-Item -ItemType Directory -Force $home_ | Out-Null
    git clone -q $from $copy
}
if ($LASTEXITCODE -ne 0) { throw 'the source could not be fetched' }
$commit = git -C $copy rev-parse HEAD
# (The list is just empty before the first one. Asking for the last one would be an error then.)
$last = gh api "repos/$name/releases?per_page=1" --jq '.[0].target_commitish'
if (-not $Again -and $last -eq $commit) { "the final build is up to date"; exit 0 }
function Invoke-Step([string]$what, [scriptblock]$step) {
    $clock = [Diagnostics.Stopwatch]::StartNew()
    & $step
    if ($LASTEXITCODE -ne 0) { throw "$what went wrong: there is no new final build" }
    "{0}: {1:n0} s" -f $what, $clock.Elapsed.TotalSeconds
}
Set-Location -LiteralPath $copy
Invoke-Step 'looking for what must not be there' { python -B tools\share_check.py | Select-Object -Last 3 }
Set-Location -LiteralPath "$copy\rebirth"
$log = Join-Path $home_ 'log.txt'
Invoke-Step 'building' { cmd /c "cargo build --release --locked -p server -p world -p ingame -p dcuo-rp-dev > `"$log`" 2>&1" }
Invoke-Step 'baking the world' { cmd /c "`"$env:CARGO_TARGET_DIR\release\dcuo-world.exe`" bake server\world >> `"$log`" 2>&1" }
Invoke-Step 'testing' { cmd /c "cargo test --release --locked -p server -p world -p dcuo-net -p recorder -p together -p dcuo-rp-dev >> `"$log`" 2>&1" }
# The layer in the game is no program and no library of ours to others: its tests only run when it is named like this.
Invoke-Step 'testing the layer' { cmd /c "cargo test --release --locked -p ingame --lib >> `"$log`" 2>&1" }
$good = (Select-String -LiteralPath $log -Pattern '(\d+) passed; 0 failed' | ForEach-Object { [int]$_.Matches[0].Groups[1].Value } | Measure-Object -Sum).Sum
"$good tests passed"
$out = Join-Path $home_ 'final'
"$out", "$home_\final.zip", "$home_\final.zip.sha256" | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Remove-Item -LiteralPath $_ -Recurse -Force -Confirm:$false }
& "$copy\pack_rp.ps1" -Built "$env:CARGO_TARGET_DIR\release" -Programs $out
Get-ChildItem -LiteralPath $out -Force | Compress-Archive -DestinationPath "$home_\final.zip"
"$((Get-FileHash -LiteralPath "$home_\final.zip").Hash.ToLower())  final.zip" | Set-Content -LiteralPath "$home_\final.zip.sha256" -Encoding ascii
$says = Join-Path $home_ 'says.txt'
git -C $copy log -1 --format=%B | Where-Object { $_ -notmatch '^Co-Authored-By' } | Set-Content -LiteralPath $says -Encoding utf8
$tag = 'build-' + [DateTime]::UtcNow.ToString('yyyyMMdd-HHmm')
gh release create $tag "$home_\final.zip" "$home_\final.zip.sha256" --repo $name --target $commit --title "Final build $tag" --notes-file $says --latest
if ($LASTEXITCODE -ne 0) { throw 'it could not be published' }
"published: $tag"
Set-Location -LiteralPath $PSScriptRoot
exit 0
