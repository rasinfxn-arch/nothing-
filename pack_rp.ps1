# Puts DCUO RP -Dev- into one folder, checks that its server starts and stops with this PC's own DCUO, and packs the same for a
# friend, who can then host as well. Nothing of DCUO's is in it, and no songs: the crew's own animations, characters and effects are
# (folder extras, tools/crew_extras.py), so this is for the crew only and must not be posted. Heroes are not in the folder: they are in
# %APPDATA%\dcuo-rebirth, so packing again never touches them.
# While the launcher is open the new build waits beside it, and its UPDATE button puts it in.
param(
    [string]$Built = "$env:USERPROFILE\rebirth-build\release",
    [string]$Game = "C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE",
    # Doesn't put it in, also when nobody plays: it waits for the UPDATE button.
    [switch]$Waits,
    # GitHub: only the programs, the world and the licenses, into this folder. No game and nothing of the crew's own is needed.
    [string]$Programs,
    # final.ps1: such a folder, made by GitHub. The crew's own files come from the build that is here.
    [string]$Final
)
$ErrorActionPreference = 'Stop'
$source = Join-Path $PSScriptRoot 'rebirth'
$out = Join-Path $PSScriptRoot 'DCUO RP -Dev-'
$new = "$out.new"
$friend = Join-Path $PSScriptRoot 'For your friend'

function Copy-Programs([string]$to) {
    New-Item -ItemType Directory "$to\server", "$to\licenses" | Out-Null
    Copy-Item "$Built\dcuo-rp-dev.exe" "$to\DCUO RP -Dev-.exe"
    Copy-Item "$Built\ingame.dll", "$source\launcher\READ ME.txt" $to
    Copy-Item "$source\LICENSE" "$to\licenses\DCUO-Rebirth-LICENSE.txt"
    Copy-Item "$Built\dcuo-server.exe" "$to\server"
    Get-ChildItem "$source\crates\look\assets\*-LICENSE.txt", "$source\launcher\assets\*-LICENSE.txt" | Copy-Item -Destination "$to\licenses"
    & "$Built\dcuo-world.exe" pack "$source\server\world" "$to\server\world" | Out-Null
    if ($LASTEXITCODE -ne 0) { throw "packing the world failed" }
}

# Starts the server the way the launcher does for a friend, with a throwaway player file, beside whatever else runs.
function Test-Server([string]$at) {
    $exe = $Game
    if (-not (Test-Path -LiteralPath $exe)) {
        # No DCUO here (GitHub, or it is installed elsewhere): a file with a made-up key stands in for it.
        $exe = Join-Path $env:TEMP "rp-pack-check-$PID.exe"
        [IO.File]::WriteAllBytes($exe, [Text.Encoding]::ASCII.GetBytes("Encryption[state=%s key=%s]" + ("`0" * 5) + "0123456789abcdef0123456789abcdef" + "`0"))
    }
    $players = Join-Path $env:TEMP "rp-pack-check-$PID.sqlite3"
    $start = New-Object Diagnostics.ProcessStartInfo
    $start.FileName = "$at\server\dcuo-server.exe"
    $start.Arguments = "up --players `"$players`" --world `"$at\server\world`""
    $start.WorkingDirectory = "$at\server"
    $start.EnvironmentVariables['DCUO_GAME_EXE'] = $exe
    $start.EnvironmentVariables['DCUO_HOST'] = '127.0.77.99'
    $start.EnvironmentVariables['DCUO_TOLD'] = '127.0.0.99'
    $start.UseShellExecute = $false; $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true; $start.RedirectStandardOutput = $true
    $server = [Diagnostics.Process]::Start($start)
    $said = @(); $ready = $false; $clock = [Diagnostics.Stopwatch]::StartNew()
    while ($clock.Elapsed.TotalSeconds -lt 60) {
        $line = $server.StandardOutput.ReadLine()
        if ($null -eq $line) { break }
        $said += $line
        if ($line -eq 'READY') { $ready = $true; break }
    }
    $seconds = [math]::Round($clock.Elapsed.TotalSeconds, 1)
    $server.StandardInput.Close()
    $stopped = $server.WaitForExit(15000)
    if (-not $stopped) { $server.Kill() }
    Remove-Item "$players*" -Force -Confirm:$false -ErrorAction SilentlyContinue
    if ($exe -ne $Game) { Remove-Item -LiteralPath $exe -Force -Confirm:$false }
    if (-not $ready) { throw "the server did not start:`n$($said -join "`n")" }
    if (-not $stopped) { throw "the server did not stop when asked" }
    "server ready in $seconds s, and it stopped when asked"
}

# What the crew's own files are made with has to be what this build was made with: every list and tool with its fingerprint, whatever its line
# ends, and without the places on one computer (tools/crew_extras.py takes those out as well).
function Get-Lists([string]$world, [string]$tools) {
    $sha = [Security.Cryptography.SHA256]::Create()
    @(Get-ChildItem -LiteralPath $world -Filter *.json) + @(Get-ChildItem -LiteralPath $tools -Filter *.py) | ForEach-Object {
        $text = [IO.File]::ReadAllText($_.FullName).Replace("`r`n", "`n") -replace 'os\.path\.expanduser\(r"~[^"]*"\)', '""'
        "{0} {1}" -f ([BitConverter]::ToString($sha.ComputeHash([Text.Encoding]::UTF8.GetBytes($text))) -replace '-'), $_.Name
    }
}

if ($Programs) {
    Copy-Programs $Programs
    Get-Lists "$source\server\world" (Join-Path $PSScriptRoot 'tools') | Set-Content -LiteralPath "$Programs\.lists" -Encoding ascii
    Test-Server $Programs
    exit 0
}

# Somebody may play out of that very folder.
$plays = Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith("$new\") }
if ($plays) { throw "DCUO RP is running from '$new'. Nothing was changed. Close it first." }
if ($Final) {
    # The crew's own files: the newest there are here. They are only made again by packing without -Final.
    $own = "$new\extras", "$out\extras" | Where-Object { Test-Path -LiteralPath "$_\LIST.json" } | Select-Object -First 1
    if (-not $own) { throw "the crew's own files (the folder extras) are not in '$out'. Get a build from the host's launcher first." }
    $wanted = @(Get-Content -LiteralPath "$Final\.lists")
    $fits = -not (Get-Lists "$own\rebirth\server\world" "$own\tools" | Where-Object { $_ -notin $wanted })
    if (-not $fits) {
        # Somebody added moves or the like. Only the PC with the crew's own packs can make them, out of the same source.
        $here = Get-Lists "$source\server\world" (Join-Path $PSScriptRoot 'tools')
        $asSent = -not (Get-Lists "$own\rebirth\server\world" "$own\tools" | ForEach-Object { $_.Split(' ')[1] } | Where-Object { $name = $_; ($here | Where-Object { $_.EndsWith(" $name") }) -notin $wanted })
        if (-not (Test-Path -LiteralPath (Join-Path $PSScriptRoot 'my characters')) -or -not $asSent) { throw "this final build has new moves. They come with the host's launcher: press UPDATE there first, or run sync.ps1." }
    }
    $kept = "$out.extras"
    if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Recurse -Force -Confirm:$false }
    if ($fits) { Copy-Item -LiteralPath $own $kept -Recurse }
}
if (Test-Path -LiteralPath $new) { Remove-Item -LiteralPath $new -Recurse -Force -Confirm:$false }
if ($Final) {
    New-Item -ItemType Directory $new | Out-Null
    Get-ChildItem -LiteralPath $Final -Force | Where-Object { $_.Name -ne '.lists' } | Copy-Item -Destination $new -Recurse
    if ($fits) { Move-Item -LiteralPath $kept "$new\extras" } else {
        "new moves: making the crew's own files again"
        python -B (Join-Path $PSScriptRoot 'tools\crew_extras.py') "$new\extras"
        if ($LASTEXITCODE -ne 0) { throw "putting the crew's own files together failed" }
    }
} else {
    Copy-Programs $new
    # It makes everything once, out of this PC's DCUO, and compares it with what is in use here.
    python -B (Join-Path $PSScriptRoot 'tools\crew_extras.py') "$new\extras"
    if ($LASTEXITCODE -ne 0) { throw "putting the crew's own files together failed" }
}
Test-Server $new

# What a friend gets. Nothing in it may be DCUO's, and no music: only these are ours to give.
$allowed = 'DCUO RP -Dev-.exe', 'ingame.dll', 'READ ME.txt', 'licenses', 'server', 'extras'
$kinds = '.exe', '.dll', '.txt', '.json', '.gz', '.bin', '.py', '.pyd', '._pth', '.anim', '.glb', '.dds'
$extra = @(Get-ChildItem -LiteralPath $new | Where-Object { $_.Name -notin $allowed }) + @(Get-ChildItem -LiteralPath $new -Recurse -File | Where-Object { $_.Extension -notin $kinds -or $_.Name -match 'sqlite|players|CUSTOM\.JSON' })
if ($extra) { throw "this doesn't belong into the folder: $($extra.Name -join ', ')" }
# Only the build of before goes: whatever else is in there stays.
"$friend\DCUO RP -Dev-", "$friend\DCUO RP -Dev-.zip" | Where-Object { Test-Path -LiteralPath $_ } | ForEach-Object { Remove-Item -LiteralPath $_ -Recurse -Force -Confirm:$false }
New-Item -ItemType Directory "$friend\DCUO RP -Dev-" | Out-Null
$allowed | ForEach-Object { Copy-Item -LiteralPath "$new\$_" "$friend\DCUO RP -Dev-" -Recurse }
New-Item -ItemType File "$friend\DCUO RP -Dev-\.friend" | Out-Null
Compress-Archive -LiteralPath "$friend\DCUO RP -Dev-" "$friend\DCUO RP -Dev-.zip"
Remove-Item -LiteralPath "$friend\DCUO RP -Dev-" -Recurse -Force -Confirm:$false
"for a friend: {0} ({1:n1} MB)" -f "$friend\DCUO RP -Dev-.zip", ((Get-Item -LiteralPath "$friend\DCUO RP -Dev-.zip").Length / 1MB)

$busy = Get-Process | Where-Object { $_.Path -and $_.Path.StartsWith("$out\") }
if ($busy -or $Waits) {
    New-Item -ItemType File "$new\.whole" | Out-Null
    # Nobody should start it from there by mistake: the launcher finds it.
    (Get-Item -LiteralPath $new -Force).Attributes = 'Directory, Hidden'
    "WAITING: press UPDATE in the launcher to put this build in."
} else {
    if (Test-Path -LiteralPath $out) { Remove-Item -LiteralPath $out -Recurse -Force -Confirm:$false }
    Move-Item -LiteralPath $new $out
    "INSTALLED: $out"
}
