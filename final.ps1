# Fetches the crew's final build, which GitHub makes out of everybody's changes, and puts it beside the launcher: UPDATE lights up.
# The launcher runs this by itself (-Quiet) where it lies in the project's folder, and says which folder it is in (-Beside). The crew's own
# animations and effects are not on GitHub and not in the build: every launcher keeps them beside its settings and gets newer ones from the
# host (rebirth/launcher/src/extras.rs).
param([switch]$Quiet, [switch]$Again, [string]$Beside)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$env:Path = "$env:USERPROFILE\github-tools\git\cmd;$env:USERPROFILE\github-tools\gh\bin;$env:Path"
Set-Location -LiteralPath $PSScriptRoot
# Not while somebody plays: it takes the disk for half a minute.
if ($Quiet -and (Get-Process DCGAME -ErrorAction SilentlyContinue)) { exit 0 }
if ($Quiet -and -not (Get-Command gh -ErrorAction SilentlyContinue)) { exit 0 }
$note = Join-Path $PSScriptRoot '.final-build'
$from = (git remote get-url origin) -replace '^https://github\.com/', '' -replace '\.git$', ''
$tag = gh api "repos/$from/releases?per_page=1" --jq '.[0].tag_name'
if ($LASTEXITCODE -ne 0 -or -not $tag) { if ($Quiet) { exit 0 }; throw 'There is no final build yet, or GitHub could not be reached.' }
# Which folder the launcher is in: people unpack it under any name.
if (-not $Beside) {
    $Beside = @(Get-Item -LiteralPath 'DCUO RP -Dev-' -ErrorAction SilentlyContinue) + @(Get-ChildItem -Directory | Where-Object { $_.Name -notmatch '\.(new|old|extras)$' } | Sort-Object LastWriteTime -Descending) |
        Where-Object { $_ -and (Test-Path -LiteralPath (Join-Path $_.FullName 'DCUO RP -Dev-.exe')) } | Select-Object -First 1 -ExpandProperty FullName
    if (-not $Beside) { $Beside = Join-Path $PSScriptRoot 'DCUO RP -Dev-' }
}
$waits = Test-Path -LiteralPath "$Beside.new\.whole"
$has = (Test-Path -LiteralPath $note) -and (Get-Content -LiteralPath $note -TotalCount 1) -eq $tag
if (-not $Again -and $has -and ($waits -or (Get-Content -LiteralPath $note | Select-Object -Skip 1 -First 1) -eq $Beside)) { "You have the final build already: $tag"; exit 0 }
$work = Join-Path $env:TEMP "dcrp-final-$PID"
New-Item -ItemType Directory $work | Out-Null
try {
    gh release download $tag --repo $from --dir $work --pattern 'final.zip*'
    if ($LASTEXITCODE -ne 0) { throw 'the download failed' }
    $want = (Get-Content -LiteralPath "$work\final.zip.sha256" -TotalCount 1).Split(' ')[0]
    if ((Get-FileHash -LiteralPath "$work\final.zip").Hash -ne $want) { throw 'the download is not whole' }
    Expand-Archive -LiteralPath "$work\final.zip" "$work\final"
    & (Join-Path $PSScriptRoot 'pack_rp.ps1') -Final "$work\final" -Waits -Out $Beside
    Set-Content -LiteralPath $note $tag, $Beside -Encoding utf8
    "final build $tag is ready"
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -Confirm:$false
}
exit 0