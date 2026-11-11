# Saves a picture of the installed YTFast's window as it is now, as its
# owner has it: no press, no key, no focus, no mouse (PrintWindow only),
# so it disturbs nothing. Windows only.
#
# Look here first when the owner says something looks wrong: what they
# see is their own window (maximised, their covers, their playlists), not
# the demo at 1280 by 820. 1.13.1's faults showed only there.
#
#   .\tools\look\window.ps1                    # target\look\real\window.png
#   .\tools\look\window.ps1 -Name settings     # target\look\real\settings.png
#
# The picture shows the owner's account (their playlists, the song
# playing): it stays in target\look\real, which git ignores, and goes to
# nobody but the owner.
param([string]$Name = 'window')

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$out = Join-Path $root "target\look\real\$Name.png"

Add-Type -AssemblyName System.Drawing
if (-not ('LookRealWindow1' -as [type])) {
    Add-Type -ReferencedAssemblies System.Drawing @'
using System;
using System.Runtime.InteropServices;
public static class LookRealWindow1 {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    delegate bool EachWindow(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EachWindow each, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int most);
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    // The app's own window, by its name: .NET's MainWindowHandle is the
    // window library's unseen helper whenever the window is not in front.
    public static IntPtr AppWindow(int process) {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) => {
            uint owner;
            GetWindowThreadProcessId(h, out owner);
            if (owner != (uint)process || !IsWindowVisible(h)) return true;
            var title = new System.Text.StringBuilder(64);
            GetWindowText(h, title, 64);
            if (title.ToString() != "YTFast") return true;
            found = h;
            return false;
        }, IntPtr.Zero);
        return found;
    }
}
'@
}
[void][LookRealWindow1]::SetProcessDPIAware()

$installed = Join-Path $env:LOCALAPPDATA 'Programs\YTFast\YTFast.exe'
$running = Get-Process -Name YTFast -ErrorAction SilentlyContinue |
    Where-Object { $_.Path -eq $installed } | Select-Object -First 1
if (-not $running) { throw 'the installed YTFast is not running' }
$window = [LookRealWindow1]::AppWindow($running.Id)
if ($window -eq [IntPtr]::Zero) { throw 'YTFast has no window open (only its icon by the clock)' }
if ([LookRealWindow1]::IsIconic($window)) { throw 'the window is minimised: it draws nothing to take a picture of' }

$inside = New-Object LookRealWindow1+RECT
$place = New-Object LookRealWindow1+RECT
[void][LookRealWindow1]::GetClientRect($window, [ref]$inside)
[void][LookRealWindow1]::GetWindowRect($window, [ref]$place)
$width = $inside.R - $inside.L
$height = $inside.B - $inside.T
$bitmap = New-Object System.Drawing.Bitmap $width, $height
$graphics = [System.Drawing.Graphics]::FromImage($bitmap)
$hdc = $graphics.GetHdc()
[void][LookRealWindow1]::PrintWindow($window, $hdc, 3) # the inside only, drawn by the window itself
$graphics.ReleaseHdc($hdc)
$graphics.Dispose()
New-Item -ItemType Directory -Force (Split-Path $out) | Out-Null
$bitmap.Save($out, [System.Drawing.Imaging.ImageFormat]::Png)
$bitmap.Dispose()

$scale = [LookRealWindow1]::GetDpiForWindow($window) / 96
"saved $out"
"{0}x{1} pixels at {2:0}%: {3:0} by {4:0} points; the window at ({5}, {6}); in front: {7}" -f `
    $width, $height, ($scale * 100), ($width / $scale), ($height / $scale), $place.L, $place.T, `
    ([LookRealWindow1]::GetForegroundWindow() -eq $window)
