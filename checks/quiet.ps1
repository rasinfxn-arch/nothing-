# Mutes one program in Windows' volume mixer until the file STOP appears or the program ends, then puts its setting back as it
# was: Windows remembers it for the next start of the same program. Several can run at once: only the first one sees how it was, and
# the others take its word (a file beside the temporary ones). Otherwise the second found it muted, and left it muted for the player.
#     quiet.ps1 -Id 1234 -Stop C:\somewhere\stop
param([int]$Id, [string]$Stop)
Add-Type @"
using System; using System.Collections.Generic; using System.Runtime.InteropServices;
[ComImport, Guid("BCDE0395-E52F-467C-8E3D-C4579291692E")] class Devices {}
[Guid("A95664D2-9614-4F35-A746-DE8DB63617E6"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevices { int Many(int flow, int mask, out IntPtr all); int Default(int flow, int role, out IDevice device); }
[Guid("D666063F-1587-4E43-81F1-B948E807363F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IDevice { int Activate(ref Guid id, int context, IntPtr options, [MarshalAs(UnmanagedType.IUnknown)] out object made); }
[Guid("77AA99A0-1BD6-484F-8BC7-2C654C9A9B6F"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IManager { int A(); int B(); int Sessions(out IList list); }
[Guid("E2F5BB11-0570-40CA-ACDD-3AA01277DEE8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IList { int Count(out int many); int Get(int at, out ISession session); }
[Guid("BFB7FF88-7239-4FC9-8FA2-07C950BE9C6D"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface ISession { int A(out int x); int B(out IntPtr x); int C(IntPtr x, IntPtr y); int D(out IntPtr x); int E(IntPtr x, IntPtr y); int F(out Guid x); int G(IntPtr x, IntPtr y); int H(IntPtr x); int I(IntPtr x); int J(out IntPtr x); int K(out IntPtr x); int Program(out int id); }
[Guid("87CE5498-68D6-44E5-9215-6DA47EF883D8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)] interface IVolume { int SetLevel(float level, IntPtr why); int GetLevel(out float level); int SetMute([MarshalAs(UnmanagedType.Bool)] bool mute, IntPtr why); int GetMute([MarshalAs(UnmanagedType.Bool)] out bool mute); }
public static class Quiet {
    static Dictionary<int, KeyValuePair<object, bool>> held = new Dictionary<int, KeyValuePair<object, bool>>();
    public static string First;
    static bool Was(int n, bool mute) {
        // One line for each: which of the program's sounds, and whether it was muted before any check began.
        string line = n + " ";
        if (System.IO.File.Exists(First)) foreach (var said in System.IO.File.ReadAllLines(First)) if (said.StartsWith(line)) return said == line + "True";
        System.IO.File.AppendAllText(First, line + mute + "\r\n");
        return mute;
    }
    public static int Look(int id) {
        IDevice device; if (((IDevices)new Devices()).Default(0, 1, out device) != 0) return 0;
        object made; Guid manager = typeof(IManager).GUID; device.Activate(ref manager, 23, IntPtr.Zero, out made);
        IList list; ((IManager)made).Sessions(out list); int many; list.Count(out many);
        for (int n = 0; n < many; n++) {
            ISession session; list.Get(n, out session); int whose; session.Program(out whose);
            if (whose != id) continue;
            var volume = (IVolume)session; bool mute; volume.GetMute(out mute);
            if (!held.ContainsKey(n)) held[n] = new KeyValuePair<object, bool>(volume, Was(n, mute));
            if (!mute) volume.SetMute(true, IntPtr.Zero);
        }
        return held.Count;
    }
    public static string Back() {
        string said = "";
        foreach (var one in held.Values) { var volume = (IVolume)one.Key; volume.SetMute(one.Value, IntPtr.Zero); bool now; volume.GetMute(out now); said += "was muted " + one.Value + ", is " + now + "; "; }
        return said == "" ? "it made no sound" : said;
    }
}
"@
$program = Get-Process -Id $Id -ErrorAction Stop
$mine = Join-Path $env:TEMP "quiet-$($program.ProcessName)-$PID.runs"
[Quiet]::First = Join-Path $env:TEMP "quiet-$($program.ProcessName).first"
function Get-Others { Get-ChildItem $env:TEMP -Filter "quiet-$($program.ProcessName)-*.runs" | Where-Object { $_.FullName -ne $mine -and (Get-Process -Id ([int]($_.BaseName -split '-')[-1]) -ErrorAction SilentlyContinue) } }
if (-not (Get-Others)) { Remove-Item ([Quiet]::First) -ErrorAction SilentlyContinue }
New-Item -ItemType File $mine -Force | Out-Null
while (-not (Test-Path $Stop) -and -not $program.HasExited) { try { [void][Quiet]::Look($Id) } catch {}; Start-Sleep -Milliseconds 120 }
[Quiet]::Back()
Remove-Item $mine -ErrorAction SilentlyContinue
if (-not (Get-Others)) { Remove-Item ([Quiet]::First) -ErrorAction SilentlyContinue }
