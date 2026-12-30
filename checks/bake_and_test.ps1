# Builds the baker, bakes the lists, and runs the server's own tests (about a minute). -Bake: only these parts of the world.
param([string[]]$Bake = @(), [switch]$Only)
$new = "$env:USERPROFILE\rebirth-build"
$env:CARGO_TARGET_DIR = $new
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Set-Location (Join-Path (Split-Path $PSScriptRoot) 'rebirth')
$out = cmd /c "cargo build --release --locked -p world 2>&1"
if ($LASTEXITCODE -ne 0) { $out | Select-String '^error|^warning|-->|^\s+\|' | Select-Object -First 60 | ForEach-Object { $_.Line }; "the baker does not build"; exit 1 }
$out | Select-String '^warning' -Context 0, 5 | Select-Object -First 6 | ForEach-Object { $_.Line; $_.Context.PostContext }
$out = cmd /c "$new\release\dcuo-world.exe bake server\world $($Bake -join ' ') 2>&1"
if ($LASTEXITCODE -ne 0) { $out | Select-Object -Last 8; "the bake failed"; exit 1 }
"baked: $($out.Count) files"
if ($Only) { exit 0 }
$out = cmd /c "cargo test --release --locked -p server --lib -- --nocapture 2>&1"
$out | Out-File "$new\server-tests.txt" -Encoding utf8
$out | Select-String '^error|^warning' -Context 0, 9 | Select-Object -First 14 | ForEach-Object { $_.Line; $_.Context.PostContext }
$out | Select-String 'panicked' -Context 0, 4 | ForEach-Object { $_.Line; $_.Context.PostContext }
$out | Select-String 'FAILED|passed|spells:|Flashpoint:|Engulf:|not built' | ForEach-Object { $_.Line }
exit 0
