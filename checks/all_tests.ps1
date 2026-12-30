# Runs every test of the project and says in a few lines how it went. The whole output is in all-tests.txt of the build folder.
$new = "$env:USERPROFILE\rebirth-build"
$env:CARGO_TARGET_DIR = $new
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location (Join-Path (Split-Path $PSScriptRoot) 'rebirth')
$clock = [Diagnostics.Stopwatch]::StartNew()
cargo test --release --locked -p server -p world -p dcuo-net -p recorder -p dcuo-rebirth -- --nocapture | Out-File "$new\all-tests.txt" -Encoding utf8
"exit $LASTEXITCODE after $([math]::Round($clock.Elapsed.TotalSeconds)) s"
$good = 0
$bad = 0
foreach ($line in Get-Content "$new\all-tests.txt") {
    if ($line -match '(\d+) passed; (\d+) failed') {
        $good += [int]$Matches[1]
        $bad += [int]$Matches[2]
    } elseif ($line -match 'panicked|^error|FAILED|^warning: unused|wardrobe:|Flashpoint:|Engulf:|wide throw|assertion|^  left|^ right|not built') {
        $line.Substring(0, [Math]::Min(320, $line.Length))
    }
}
"passed $good, failed $bad"
