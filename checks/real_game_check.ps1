# Starts the installed DCUO with our in-game layer, the way the launcher does, and checks that it stays open.
# It sends no keys or clicks. It uses the "play" folder the launcher made, where only our own xinput1_3.dll is replaced.
# The server is one of its own at 127.0.0.2 with a throwaway player file, so it runs beside the launcher's and changes no hero.
param(
    [string]$Layer = "$env:USERPROFILE\rebirth-build\release\ingame.dll",
    [string]$ServerProgram = "$env:USERPROFILE\rebirth-build\release\dcuo-server.exe",
    # Starts from a copy of the player's real heroes instead of none.
    [switch]$MyHeroes,
    [string]$Picture = "$env:USERPROFILE\rebirth-build\checks\game.png",
    [int]$Seconds = 50,
    # To find out what a crash comes from: without our layer at all, or with it but without the F9 menu and its drawing.
    [switch]$NoLayer,
    [switch]$NoMenu,
    # Nobody answers there: the game stays by itself.
    [switch]$NoServer,
    # Takes the picture after so many seconds, for a game that closes by itself. 0: at the end.
    [int]$PictureAt = 0,
    # Sends the Enter key to the game's own window after so many seconds, to press Play. The mouse and other windows are left alone.
    [int]$EnterAt = 0,
    # Where the game and the server write down every message, for looking into a problem.
    [string]$Tap = '',
    # Opens the whole wardrobe to the hero in this place of the copy.
    [int]$Unlock = 0,
    [string]$World = "$env:USERPROFILE\rebirth-build\world"
)
$ErrorActionPreference = 'Stop'
$packed = Join-Path (Split-Path $PSScriptRoot) 'DCUO-Rebirth'
$play = Join-Path $env:APPDATA 'dcuo-rebirth\play\UNREAL3\BINARIES\WIN64'
$installed = "C:\Program Files (x86)\Steam\steamapps\common\DC Universe Online\UNREAL3\BINARIES\WIN64\DCGAME.EXE"
if (Get-Process DCGAME -ErrorAction SilentlyContinue) { throw "DCUO is open already" }
if (-not (Test-Path "$play\DCGAME.EXE")) { throw "press Play in the launcher once first: it makes the folder" }
if ($NoLayer) { Remove-Item "$play\xinput1_3.dll" -Force -ErrorAction SilentlyContinue } else { Copy-Item $Layer "$play\xinput1_3.dll" -Force }

function Start-Quiet($file, $words, $folder, $settings) {
    $start = New-Object Diagnostics.ProcessStartInfo
    ($start.FileName, $start.Arguments, $start.WorkingDirectory) = ($file, $words, $folder)
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $true
    foreach ($name in $settings.Keys | Where-Object { $settings[$_] }) { $start.EnvironmentVariables[$name] = $settings[$name] }
    [Diagnostics.Process]::Start($start)
}

Add-Type -AssemblyName System.Drawing
Add-Type -Namespace Check -Name Win -MemberDefinition '[StructLayout(LayoutKind.Sequential)] public struct Area { public int L, T, R, B; } [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Area a); [DllImport("user32.dll")] public static extern bool SetProcessDPIAware(); [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);' -ErrorAction SilentlyContinue
[void][Check.Win]::SetProcessDPIAware()
function Save-Picture($game) {
    $game.Refresh()
    $area = New-Object Check.Win+Area
    if (-not [Check.Win]::GetWindowRect($game.MainWindowHandle, [ref]$area) -or $area.R -le $area.L) { return "no window to take a picture of" }
    $image = New-Object Drawing.Bitmap ($area.R - $area.L), ($area.B - $area.T)
    $draw = [Drawing.Graphics]::FromImage($image)
    $draw.CopyFromScreen($area.L, $area.T, 0, 0, $image.Size)
    $small = New-Object Drawing.Bitmap $image, 1100, ([int](1100 * $image.Height / $image.Width))
    $small.Save($Picture)
    "picture of its window: $Picture"
}

$server = $null
$players = Join-Path $env:TEMP "rebirth-real-check-$PID.sqlite3"
if (-not $NoServer) {
    if ($MyHeroes) {
        foreach ($end in '', '-wal', '-shm') {
            $own = (Join-Path $env:APPDATA 'dcuo-rebirth\players.sqlite3') + $end
            if (Test-Path $own) { Copy-Item $own "$players$end" }
        }
    }
    if ($Unlock) { & $ServerProgram characters unlock $Unlock --players $players --world $World | Out-Null }
    $server = Start-Quiet $ServerProgram "up --players `"$players`" --world `"$World`"" $World @{ DCUO_GAME_EXE = $installed; DCUO_HOST = '127.0.0.2'; DCUO_TAP = $Tap }
    Start-Sleep -Seconds 2
    if ($server.HasExited) { throw "the server for this check did not start" }
}
"server: $(if ($NoServer) { 'none' } else { "one for this check, with $(if ($MyHeroes) { 'a copy of the real heroes' } else { 'no heroes' })" })"

$game = $null
try {
    $words = '-installed -language=en_US -sessiontype=31 -sessionid=ABCDEFGHJKLMNPQR -recapserverip=127.0.0.1 -loginserver=PLACE -STEAM_ENABLED'.Replace('PLACE', $(if ($NoServer) { '127.0.0.2:7975-7978' } else { '127.0.0.2:7775-7778' }))
    $settings = @{ SteamAppId = '24200'; SteamGameId = '24200' }
    if (-not $NoMenu) { $settings['DCUO_MENU'] = '127.0.0.1:20790' }
    $game = Start-Quiet "$play\DCGAME.EXE" $words $play $settings
    $clock = [Diagnostics.Stopwatch]::StartNew()
    $taken = $PictureAt -eq 0
    $entered = $EnterAt -eq 0
    while (-not $game.WaitForExit(500) -and $clock.Elapsed.TotalSeconds -lt $Seconds) {
        if (-not $entered -and $clock.Elapsed.TotalSeconds -ge $EnterAt) {
            $entered = $true
            $game.Refresh()
            [void][Check.Win]::PostMessage($game.MainWindowHandle, 0x100, [IntPtr]13, [IntPtr]0x1C0001)
            Start-Sleep -Milliseconds 120
            [void][Check.Win]::PostMessage($game.MainWindowHandle, 0x101, [IntPtr]13, [IntPtr]0xC01C0001L)
            "Enter was sent after $EnterAt s"
        }
        if (-not $taken -and $clock.Elapsed.TotalSeconds -ge $PictureAt) {
            $taken = $true
            "after $PictureAt s: connections $(@(Get-NetUDPEndpoint -OwningProcess $game.Id -ErrorAction SilentlyContinue).Count), $(Save-Picture $game)"
        }
    }
    $lived = [math]::Round($clock.Elapsed.TotalSeconds)
    if ($game.HasExited) {
        "CLOSED after $lived s, exit code 0x$($game.ExitCode.ToString('X8'))"
    } else {
        $game.Refresh()
        $loaded = $game.Modules | ForEach-Object { $_.ModuleName }
        "STILL OPEN after $lived s, answering: $($game.Responding), window: '$($game.MainWindowTitle)', memory $([math]::Round($game.WorkingSet64 / 1MB)) MB"
        "Steam's overlay is in it: $($loaded -contains 'gameoverlayrenderer64.dll'); our layer is in it: $($loaded -contains 'xinput1_3.dll')"
        "connections of the game: $(@(Get-NetUDPEndpoint -OwningProcess $game.Id -ErrorAction SilentlyContinue).Count)"
        if ($PictureAt -eq 0) { Save-Picture $game }
    }
} finally {
    # Only what this script started is ended.
    if ($game -and -not $game.HasExited) { $game.Kill(); [void]$game.WaitForExit(10000) }
    if ($server) {
        $server.StandardInput.Close()
        if (-not $server.WaitForExit(15000)) { $server.Kill() }
        Remove-Item "$players*" -Force -Confirm:$false -ErrorAction SilentlyContinue
    }
}
