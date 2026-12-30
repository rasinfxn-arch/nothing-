# Fetches the crew's final build, which GitHub makes out of everybody's changes, and puts it beside the launcher: UPDATE lights up.
# The launcher runs this by itself (-Quiet) where it lies in the project's folder. The crew's own animations and effects are not on
# GitHub: they come from the build that is here already.
param([switch]$Quiet, [switch]$Again)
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
if (-not $Again -and (Test-Path -LiteralPath $note) -and (Get-Content -LiteralPath $note -TotalCount 1) -eq $tag) { "You have the final build already: $tag"; exit 0 }
$work = Join-Path $env:TEMP "dcrp-final-$PID"
New-Item -ItemType Directory $work | Out-Null
try {
    gh release download $tag --repo $from --dir $work --pattern 'final.zip*'
    if ($LASTEXITCODE -ne 0) { throw 'the download failed' }
    $want = (Get-Content -LiteralPath "$work\final.zip.sha256" -TotalCount 1).Split(' ')[0]
    if ((Get-FileHash -LiteralPath "$work\final.zip").Hash -ne $want) { throw 'the download is not whole' }
    Expand-Archive -LiteralPath "$work\final.zip" "$work\final"
    & (Join-Path $PSScriptRoot 'pack_rp.ps1') -Final "$work\final" -Waits
    Set-Content -LiteralPath $note $tag -Encoding ascii
    "final build $tag is ready"
} finally {
    Remove-Item -LiteralPath $work -Recurse -Force -Confirm:$false
}
exit 0