# Starts YTFast's demo at YouTube Music's measuring size, presses its
# buttons by their names, and saves pictures of it, without moving the
# mouse or taking the keyboard. Windows only.
#
# The demo opens itself out of the way (YTFAST_DEMO_AWAY, which start
# sets; `app::demo_away`): its window far left of every screen, never given
# the keyboard, with no button on the taskbar, and the keyboard's media
# keys left alone, so whoever uses the computer meanwhile sees and loses
# nothing; only the demo's icon by the clock shows. Start closes the demo
# at once if its window is on a screen or in front all the same (a build
# older than 1.13.1 does not know the mode). Pictures are still
# taken. Pass -Visible to watch it on the screen instead. Off the screen,
# use press, key, shot, list, size and cost; search and tour give the
# window the keyboard, which brings it forward.
#
#   .\tools\look\demo.ps1 start                 # target\release (else debug) ytfast.exe --demo
#   .\tools\look\demo.ps1 start -Visible        # on the screen
#   .\tools\look\demo.ps1 start -Exe C:\path\YTFast.exe
#   .\tools\look\demo.ps1 start -FullLog        # everything in ytfast-demo.log
#   .\tools\look\demo.ps1 press -Names "Explore"          # ";" between several; "Name#2" = the second
#   .\tools\look\demo.ps1 search -Text "mara"             # types in the search box and searches
#   .\tools\look\demo.ps1 key -Key Escape
#   .\tools\look\demo.ps1 type -Text "gl"                 # letters as shortcuts (no Shift)
#   .\tools\look\demo.ps1 rclick -X 400 -Y 300             # a right-click there, in points
#   .\tools\look\demo.ps1 pointer -Text "over Low Tide"   # the demo's made-up pointer (below)
#   .\tools\look\demo.ps1 shot -Name explore              # saves target\look\app\explore.png
#   .\tools\look\demo.ps1 list                            # every named thing on screen, in points
#   .\tools\look\demo.ps1 size -Width 960 -Height 600     # the inside of the window, in points
#   .\tools\look\demo.ps1 tour                            # pictures of every main screen
#   .\tools\look\demo.ps1 cost -Seconds 10                # CPU and memory while left alone
#   .\tools\look\demo.ps1 frames -Seconds 10              # how many frames it draws meanwhile
#   .\tools\look\demo.ps1 film -Name open -Frames 45 -Text "press Open the player page"
#                                                         # a film: target\look\film\open\000.png ...
#   .\tools\look\demo.ps1 stop                            # closes the demo it started (never another)
#
# Pictures are of the window's inside at the screen's own pixels (1920x1230
# for 1280x820 points at 150% scaling). They go to target\look\app, which
# git ignores.
#
# A screen larger than this one: set $env:YTFAST_DEMO_ZOOM before start
# (0.4962 with size 1707x715 lays it out as a 3440x1440 screen, smaller).
#
# What shows only under the pointer (a row's buttons, a card's play button,
# a menu opened with the right button, a row being dragged): a demo out of
# the way, from 1.14.1, has a made-up pointer of its own (--pointer:
# driver.rs), which the real one has no part in. -Text says what it does:
#   "over Low Tide"   goes over the middle of that part ("Name#2": the second)
#   "at 520,300"      goes to that point of the window, in points
#   "down", "up"      presses its first button, lets go of it (a drag: down,
#                     then at ..., a picture, then up)
#   "click", "menu"   its first button, or its second, pressed and let go
#   "wheel 0,-300"    turns its wheel: what is under it moves that far, in
#                     points (up here: what was below comes into sight)
#   "off"             leaves the window
#
# Whether something moves well shows only in a film (from 1.16.0: --film,
# driver.rs): so many frames one after another, each a sixtieth of a second
# of the demo's own clock after the one before, at half size, in
# target\look\film\<Name>. -Text says what starts it, carried out in its
# first frame: "press Name", or a step of the made-up pointer ("pointer
# click", "pointer over Low Tide"); nothing films the demo as it is.
# tools\look\film_sheet.py lays the frames out on one sheet.
param(
    [Parameter(Mandatory, Position = 0)]
    [ValidateSet('start', 'press', 'search', 'type', 'key', 'rclick', 'pointer', 'shot', 'list', 'size', 'tour', 'cost', 'frames', 'film', 'stop')]
    [string]$Action,
    [string]$Exe,
    [string]$Names,
    [string]$Text,
    [ValidateSet('Return', 'Escape', 'Right', 'Left', 'Up', 'Down', 'Space', 'Tab', 'End', 'Home', 'PageDown', 'PageUp', 'F')][string]$Key,
    [string]$Name,
    [double]$Width = 1280,
    [double]$Height = 820,
    [int]$PauseMs = 600,
    [int]$Seconds = 10,
    [int]$Frames = 45,
    [double]$X,
    [double]$Y,
    [switch]$NoEnter,
    [switch]$Visible,
    [switch]$FullLog
)

$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..\..')
$shots = Join-Path $root 'target\look\app'

Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
if (-not ('LookWin5' -as [type])) {
    Add-Type -ReferencedAssemblies System.Drawing @'
using System;
using System.Runtime.InteropServices;
public static class LookWin5 {
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int hgt, uint flags);
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint flags);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint msg, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] public static extern short VkKeyScan(char c);
    [DllImport("user32.dll")] public static extern uint MapVirtualKey(uint code, uint type);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern bool GetWindowPlacement(IntPtr h, ref PLACEMENT p);
    [DllImport("user32.dll")] public static extern bool SetWindowPlacement(IntPtr h, ref PLACEMENT p);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    delegate bool EachWindow(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EachWindow each, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int most);
    // The demo's own window: the process's visible top-level window named
    // YTFast. (.NET's MainWindowHandle is the first "visible" one, and the
    // window library keeps an unseen helper window, empty, at 0, 0, that
    // counts as visible: it comes first whenever the app's window is not
    // in front, as when it opens without the keyboard.)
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
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcess(string app, string cmd, IntPtr pa, IntPtr ta, bool inherit, uint flags, IntPtr env, string dir, ref STARTUP si, out STARTED pi);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct STARTUP {
        public int Cb; public string Reserved, Desktop, Title;
        public int X, Y, XSize, YSize, XChars, YChars, Fill, Flags;
        public short ShowWindow, Reserved2Size; public IntPtr Reserved2, StdIn, StdOut, StdErr;
    }
    [StructLayout(LayoutKind.Sequential)] struct STARTED { public IntPtr Process, Thread; public int ProcessId, ThreadId; }
    // Starts `exe` with `args` in `dir`, saying nothing of how its window
    // should show: the demo opens it out of the way itself. (Start-Process's
    // Minimized activates the window, which takes the keyboard; and a
    // minimised start that does not activate left the window on the screen,
    // in front, where the demo had last been.)
    public static int Start(string exe, string args, string dir) {
        var startup = new STARTUP();
        startup.Cb = Marshal.SizeOf(startup);
        STARTED started;
        if (!CreateProcess(null, "\"" + exe + "\" " + args, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, dir, ref startup, out started))
            throw new InvalidOperationException("CreateProcess failed: error " + Marshal.GetLastWin32Error());
        CloseHandle(started.Thread); CloseHandle(started.Process);
        return started.ProcessId;
    }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct PLACEMENT {
        public int Length, Flags, ShowCmd; public POINT Min, Max; public RECT Normal;
    }
}
'@
}
[void][LookWin5]::SetProcessDPIAware()

# The demo this tool started: its process number is kept in
# target\look\demo.pid, so the tool never acts on another demo (another
# assistant may have one open) or on a real YTFast.
$pidFile = Join-Path $root 'target\look\demo.pid'
function Get-Demo {
    if (-not (Test-Path $pidFile)) { throw 'no demo started by this tool (start it with: demo.ps1 start)' }
    $id = [int](Get-Content $pidFile -Raw)
    $process = Get-Process -Id $id -ErrorAction SilentlyContinue
    $line = (Get-CimInstance Win32_Process -Filter "ProcessId = $id" -ErrorAction SilentlyContinue).CommandLine
    if (-not $process -or $line -notmatch '--demo') { throw "the demo this tool started (process $id) is no longer running" }
    if ((Get-Window $process) -eq [IntPtr]::Zero) { throw 'the demo has no window yet' }
    Assert-Away $process
    $process
}

# The demo's own window (never .NET's MainWindowHandle: see AppWindow).
function Get-Window([System.Diagnostics.Process]$demo) { [LookWin5]::AppWindow($demo.Id) }

# Asks the demo to quit, as its icon's Quit does (closing its window would
# leave it running, its icon by the clock: "Keep playing when closed"), and
# only closes it by force if it does not.
function Close-Demo([System.Diagnostics.Process]$demo) {
    Start-Process -FilePath $demo.Path -ArgumentList '--demo', '--quit' -WindowStyle Hidden -Wait
    if (-not $demo.WaitForExit(5000)) { $demo.Kill() }
    Remove-Item $pidFile, $awayFile -ErrorAction SilentlyContinue
}

# A demo started out of the way must stay there: whoever uses the computer
# comes first. Looked at before every step; a window found on a screen or
# in front closes the demo at once.
$awayFile = Join-Path $root 'target\look\demo.away'
function Assert-Away([System.Diagnostics.Process]$demo) {
    if (-not (Test-Path $awayFile)) { return }
    $at = New-Object LookWin5+RECT
    $hwnd = Get-Window $demo
    [void][LookWin5]::GetWindowRect($hwnd, [ref]$at)
    $front = [LookWin5]::GetForegroundWindow() -eq $hwnd
    if ($at.R -gt -1000 -or $front) {
        Close-Demo $demo
        throw "the demo's window was not out of the way (at $($at.L), $($at.T); in front: $front), so the demo was closed. A build older than 1.13.1 does not know YTFAST_DEMO_AWAY: build again, or pass -Visible."
    }
}

function Get-Scale([IntPtr]$hwnd) { [LookWin5]::GetDpiForWindow($hwnd) / 96.0 }

# Shows the window in its normal state without bringing it forward (when
# minimised or maximised), and when `$away`, far left of every screen.
function Set-Placement([IntPtr]$hwnd, [bool]$away) {
    $place = New-Object LookWin5+PLACEMENT
    $place.Length = [System.Runtime.InteropServices.Marshal]::SizeOf($place)
    [void][LookWin5]::GetWindowPlacement($hwnd, [ref]$place)
    if ($away) {
        $normal = $place.Normal
        $w = $normal.R - $normal.L; $h = $normal.B - $normal.T
        $normal.L = -12000; $normal.T = 0; $normal.R = -12000 + $w; $normal.B = $h
        $place.Normal = $normal
    }
    $place.ShowCmd = 4 # SW_SHOWNOACTIVATE
    [void][LookWin5]::SetWindowPlacement($hwnd, [ref]$place)
}

function Set-Size([System.Diagnostics.Process]$demo, [double]$w, [double]$h) {
    $hwnd = Get-Window $demo
    $scale = Get-Scale $hwnd
    if ([LookWin5]::IsIconic($hwnd) -or [LookWin5]::IsZoomed($hwnd)) {
        Set-Placement $hwnd $false
        Start-Sleep -Milliseconds 300
    }
    $outer = New-Object LookWin5+RECT; $inner = New-Object LookWin5+RECT
    [void][LookWin5]::GetWindowRect($hwnd, [ref]$outer); [void][LookWin5]::GetClientRect($hwnd, [ref]$inner)
    $frameW = ($outer.R - $outer.L) - ($inner.R - $inner.L)
    $frameH = ($outer.B - $outer.T) - ($inner.B - $inner.T)
    $flags = 0x0002 -bor 0x0004 -bor 0x0010 # keep its place and order, do not activate
    # Twice: the first change can change the frame (after a maximised window).
    for ($i = 0; $i -lt 2; $i++) {
        [void][LookWin5]::GetWindowRect($hwnd, [ref]$outer); [void][LookWin5]::GetClientRect($hwnd, [ref]$inner)
        $frameW = ($outer.R - $outer.L) - ($inner.R - $inner.L)
        $frameH = ($outer.B - $outer.T) - ($inner.B - $inner.T)
        [void][LookWin5]::SetWindowPos($hwnd, [IntPtr]::Zero, 0, 0, [int][math]::Round($w * $scale) + $frameW, [int][math]::Round($h * $scale) + $frameH, $flags)
        Start-Sleep -Milliseconds 400
    }
    [void][LookWin5]::GetClientRect($hwnd, [ref]$inner)
    "inside: {0}x{1} points ({2}x{3} pixels at {4:P0})" -f (($inner.R - $inner.L) / $scale), (($inner.B - $inner.T) / $scale), ($inner.R - $inner.L), ($inner.B - $inner.T), $scale
}

function Get-Named([System.Diagnostics.Process]$demo) {
    $top = [System.Windows.Automation.AutomationElement]::FromHandle((Get-Window $demo))
    $top.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition)
}

# A demo out of the way, from 1.14.0, saves its own picture and its own
# list of names (--shot, --names: driver.rs). While the screen sleeps,
# Windows gives neither: PrintWindow returns a blank picture, and UI
# Automation an empty tree. An older build would take the flag for a
# second launch and show its window, so it is never asked.
function Test-OwnFiles { (Test-Path $awayFile) -and ((Get-Content $awayFile -Raw) -match 'own files') }

# A demo out of the way, from 1.14.1, has a made-up pointer (--pointer).
# An older build is never asked, as for its own files.
function Test-Pointer { (Test-Path $awayFile) -and ((Get-Content $awayFile -Raw) -match 'pointer') }

# A demo out of the way, from 1.16.0, takes films of itself (--film). An
# older build is never asked: it would take the flag for a second launch
# and show its window.
function Test-Film { (Test-Path $awayFile) -and ((Get-Content $awayFile -Raw) -match 'film') }

# A film of the demo: $frames frames in target\look\film\$name, started by
# $then ("press Name", "pointer click", or nothing). Waits until the frames
# are written.
function Save-Film([System.Diagnostics.Process]$demo, [string]$name, [int]$frames, [string]$then) {
    if (-not (Test-Film)) { throw 'this demo takes no films: it needs a build from 1.16.0, started out of the way' }
    if (-not $name) { throw 'a film needs -Name' }
    $folder = Join-Path $root "target\look\film\$name"
    Remove-Item $folder -Recurse -Force -ErrorAction SilentlyContinue
    New-Item -ItemType Directory -Force $folder | Out-Null
    $done = Join-Path $folder 'done.txt'
    Start-Process -FilePath $demo.Path -ArgumentList '--demo', '--film', "`"$frames|$folder|$then`"" -WindowStyle Hidden -Wait
    for ($i = 0; $i -lt 600 -and -not (Test-Path $done); $i++) { Start-Sleep -Milliseconds 100 }
    if (-not (Test-Path $done)) { throw 'the demo did not finish its film' }
    "filmed $(Get-Content $done) frames in $folder"
}

# One step of the demo's made-up pointer ("over Name", "at 520,300",
# "down", "up", "click", "menu", "wheel 0,-300", "text mara", "enter", "off"), and time for the
# frames it takes.
function Send-Pointer([System.Diagnostics.Process]$demo, [string]$what) {
    if (-not (Test-Pointer)) { throw 'this demo has no pointer of its own: it needs a build from 1.14.1, started out of the way' }
    Start-Process -FilePath $demo.Path -ArgumentList '--demo', '--pointer', "`"$what`"" -WindowStyle Hidden -Wait
    Start-Sleep -Milliseconds 250
}

# Asks the demo for a file of its own making; true once the file is there.
function Get-FromDemo([System.Diagnostics.Process]$demo, [string]$flag, [string]$file) {
    Remove-Item $file -ErrorAction SilentlyContinue
    Start-Process -FilePath $demo.Path -ArgumentList '--demo', $flag, "`"$file`"" -WindowStyle Hidden -Wait
    for ($i = 0; $i -lt 60 -and -not (Test-Path $file); $i++) { Start-Sleep -Milliseconds 100 }
    Test-Path $file
}

# The demo's own list: one object per named part (Kind, Name, and X, Y,
# Width, Height in points when it has a place).
function Get-OwnNames([System.Diagnostics.Process]$demo) {
    $file = Join-Path $root 'target\look\demo.names'
    if (-not (Get-FromDemo $demo '--names' $file)) { throw 'the demo did not write its names' }
    foreach ($line in [System.IO.File]::ReadAllLines($file)) {
        $f = $line.Split("`t")
        # (The list begins with the frames drawn: see Get-Frames.)
        if ($f.Count -lt 2 -or $f[0] -eq 'frames') { continue }
        $place = $f.Count -ge 6
        [pscustomobject]@{
            Kind = $f[0]; Name = $f[1]; Placed = $place
            X = if ($place) { [double]$f[2] } else { 0 }; Y = if ($place) { [double]$f[3] } else { 0 }
            Width = if ($place) { [double]$f[4] } else { 0 }; Height = if ($place) { [double]$f[5] } else { 0 }
        }
    }
}

# How many frames the demo has drawn (its list of names begins with the
# count, in builds after 1.14.1). Each frame costs the processor a few
# milliseconds whatever it shows, so a window that draws while nothing
# changes is what to look for; asking draws one or two frames itself.
# Count frames before trusting a short `cost`: with the screen asleep the
# same four frames a second cost from nothing to 25 ms each, in waves of
# about 20 s (the graphics driver, by all that could be measured).
function Get-Frames([System.Diagnostics.Process]$demo) {
    $file = Join-Path $root 'target\look\demo.names'
    if (-not (Get-FromDemo $demo '--names' $file)) { throw 'the demo did not write its names' }
    $first = [System.IO.File]::ReadAllLines($file) | Select-Object -First 1
    if ($first -notmatch '^frames\t(\d+)$') { throw 'this demo does not count its frames (it needs a build after 1.14.1)' }
    [long]$Matches[1]
}

function Invoke-Named([System.Diagnostics.Process]$demo, [string]$steps) {
    foreach ($step in ($steps.Split(';') | ForEach-Object { $_.Trim() } | Where-Object { $_ })) {
        $want = $step; $nth = 1
        if ($step -match '^(.*)#(\d+)$') { $want = $Matches[1]; $nth = [int]$Matches[2] }
        if (Test-Path $awayFile) {
            # Out of the way, the demo presses its own button (--press,
            # driver.rs): a press through UI Automation brings the window
            # in front, which takes the keyboard. The demo's own list of
            # names says whether the button is there; an older build's
            # comes from UI Automation, which only reads.
            $count = if (Test-OwnFiles) { @(Get-OwnNames $demo | Where-Object { $_.Name -eq $want }).Count }
                     else { @(Get-Named $demo | Where-Object { $_.Current.Name -eq $want }).Count }
            if ($count -lt $nth) { "not found: $step ($count named so)"; continue }
            Start-Process -FilePath $demo.Path -ArgumentList '--demo', '--press', "`"$step`"" -WindowStyle Hidden -Wait
            "pressed: $step"
            Start-Sleep -Milliseconds $PauseMs
            continue
        }
        $found = @(Get-Named $demo | Where-Object { $_.Current.Name -eq $want })
        if ($found.Count -lt $nth) { "not found: $step ($($found.Count) named so)"; continue }
        $element = $found[$nth - 1]
        $pattern = $null
        if ($element.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pattern)) { $pattern.Invoke(); "pressed: $step" }
        elseif ($element.TryGetCurrentPattern([System.Windows.Automation.TogglePattern]::Pattern, [ref]$pattern)) { $pattern.Toggle(); "toggled: $step" }
        elseif ($element.TryGetCurrentPattern([System.Windows.Automation.SelectionItemPattern]::Pattern, [ref]$pattern)) { $pattern.Select(); "selected: $step" }
        else { "cannot press: $step" }
        Start-Sleep -Milliseconds $PauseMs
    }
}

# A key pressed and let go, posted to the window (it need not have the
# keyboard).
function Send-Key([System.Diagnostics.Process]$demo, [uint32]$vk) {
    $hwnd = Get-Window $demo
    $scan = [LookWin5]::MapVirtualKey($vk, 0)
    $down = 1 -bor ($scan -shl 16)
    $up = [int64]$down -bor 0xC0000000
    [void][LookWin5]::PostMessage($hwnd, 0x0100, [IntPtr]$vk, [IntPtr]$down)
    Start-Sleep -Milliseconds 30
    [void][LookWin5]::PostMessage($hwnd, 0x0101, [IntPtr]$vk, [IntPtr]$up)
    Start-Sleep -Milliseconds 30
}

$keys = @{ F = 0x46; Return = 0x0D; Escape = 0x1B; Right = 0x27; Left = 0x25; Up = 0x26; Down = 0x28; Space = 0x20; Tab = 0x09; End = 0x23; Home = 0x24; PageDown = 0x22; PageUp = 0x21 }

function Save-Shot([System.Diagnostics.Process]$demo, [string]$name) {
    New-Item -ItemType Directory -Force $shots | Out-Null
    Start-Sleep -Milliseconds $PauseMs
    $out = Join-Path $shots "$name.png"
    if (Test-OwnFiles) {
        # The demo's own picture of what it drew: right while the screen
        # sleeps too.
        if (-not (Get-FromDemo $demo '--shot' $out)) { throw 'the demo did not save its picture' }
        $picture = [System.Drawing.Image]::FromFile($out)
        try { "saved $out ($($picture.Width)x$($picture.Height))" } finally { $picture.Dispose() }
        return
    }
    $hwnd = Get-Window $demo
    $inner = New-Object LookWin5+RECT
    [void][LookWin5]::GetClientRect($hwnd, [ref]$inner)
    $w = $inner.R - $inner.L; $h = $inner.B - $inner.T
    if ($w -le 0 -or $h -le 0) { throw 'the window has no size (minimised?)' }
    $bitmap = New-Object System.Drawing.Bitmap $w, $h
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    $hdc = $graphics.GetHdc()
    [void][LookWin5]::PrintWindow($hwnd, $hdc, 3) # the inside only, drawn by the window itself
    $graphics.ReleaseHdc($hdc); $graphics.Dispose()
    $bitmap.Save($out, [System.Drawing.Imaging.ImageFormat]::Png); $bitmap.Dispose()
    "saved $out (${w}x${h})"
}

function Search-For([System.Diagnostics.Process]$demo, [string]$words) {
    $box = Get-Named $demo | Where-Object { $_.Current.ControlType -eq [System.Windows.Automation.ControlType]::Edit } | Select-Object -First 1
    if (-not $box) { throw 'no search box' }
    $box.SetFocus(); Start-Sleep -Milliseconds 300
    # The app ignores a screen reader's "set the value", so the words are
    # typed: each letter a key posted to the window.
    foreach ($c in $words.ToCharArray()) { Send-Key $demo ([uint32]([LookWin5]::VkKeyScan($c) -band 0xFF)) }
    Start-Sleep -Milliseconds $PauseMs
    if ($NoEnter) { return "typed: $words" }
    Send-Key $demo $keys.Return
    "searched: $words"
}

switch ($Action) {
    'start' {
        if (-not $Exe) {
            $Exe = @('target\release\ytfast.exe', 'target\debug\ytfast.exe') | ForEach-Object { Join-Path $root $_ } | Where-Object { Test-Path $_ } | Select-Object -First 1
            if (-not $Exe) { throw 'no ytfast.exe built in target\ (build it, or pass -Exe)' }
        }
        # -FullLog: everything in ytfast-demo.log (the cache folder), not
        # only warnings.
        $how = if ($FullLog) { '--demo --verbose' } else { '--demo' }
        $process = if ($Visible) {
            Remove-Item $awayFile -ErrorAction SilentlyContinue
            Start-Process -FilePath $Exe -ArgumentList $how -PassThru -WindowStyle Normal
        } else {
            New-Item -ItemType Directory -Force (Split-Path $awayFile) | Out-Null
            # From 1.14.0 the demo makes its own pictures and lists, and
            # from 1.14.1 it has a pointer of its own.
            $built = try { [version](Get-Item $Exe).VersionInfo.ProductVersion } catch { [version]'0.0' }
            $can = $(if ($built -ge [version]'1.14.0') { '; own files' }) + $(if ($built -ge [version]'1.14.1') { '; pointer' }) + $(if ($built -ge [version]'1.16.0') { '; film' })
            Set-Content -Path $awayFile -Value ('the demo was started out of the way' + $can)
            $env:YTFAST_DEMO_AWAY = '1'
            try { Get-Process -Id ([LookWin5]::Start((Resolve-Path $Exe).Path, $how, (Get-Location).Path)) }
            finally { Remove-Item Env:YTFAST_DEMO_AWAY }
        }
        New-Item -ItemType Directory -Force (Split-Path $pidFile) | Out-Null
        Set-Content -Path $pidFile -Value $process.Id
        for ($i = 0; $i -lt 50 -and (Get-Window $process) -eq [IntPtr]::Zero; $i++) { Start-Sleep -Milliseconds 200 }
        if ((Get-Window $process) -eq [IntPtr]::Zero) { Close-Demo $process; throw 'the demo opened no window in 10 s; it was closed' }
        Assert-Away $process
        Start-Sleep -Milliseconds 1200
        $where = if ($Visible) { 'on the screen' } else { 'out of the way' }
        "started the demo (process $($process.Id)) from $Exe, $where"
        Set-Size $process $Width $Height
        Assert-Away $process
    }
    'size' { Set-Size (Get-Demo) $Width $Height }
    'press' { Invoke-Named (Get-Demo) $Names }
    'search' { Search-For (Get-Demo) $Text }
    'key' { Send-Key (Get-Demo) $keys[$Key]; "pressed key $Key" }
    # Letters to whatever has the keyboard (shortcuts), without Shift.
    'type' {
        $demo = Get-Demo
        foreach ($c in $Text.ToCharArray()) { Send-Key $demo ([uint32]([LookWin5]::VkKeyScan($c) -band 0xFF)) }
        "typed: $Text"
    }
    'pointer' { Send-Pointer (Get-Demo) $Text; "pointer: $Text" }
    'film' { Save-Film (Get-Demo) $Name $Frames $Text }
    'rclick' {
        # The pointer is posted there, then the right button pressed and
        # let go (the real pointer does not move). Out of the way a posted
        # pointer is taken as gone at once: the demo's own goes there.
        $demo = Get-Demo
        if (Test-Pointer) {
            Send-Pointer $demo "at $X,$Y"
            Send-Pointer $demo 'menu'
            return "right-clicked at $X,$Y"
        }
        $hwnd = Get-Window $demo
        $scale = Get-Scale $hwnd
        $at = [IntPtr]((([int]($Y * $scale)) -shl 16) -bor (([int]($X * $scale)) -band 0xFFFF))
        [void][LookWin5]::PostMessage($hwnd, 0x0200, [IntPtr]0, $at)
        [void][LookWin5]::PostMessage($hwnd, 0x0204, [IntPtr]2, $at)
        [void][LookWin5]::PostMessage($hwnd, 0x0205, [IntPtr]0, $at)
        "right-clicked at $X,$Y"
    }
    'shot' { Save-Shot (Get-Demo) $Name }
    'list' {
        $demo = Get-Demo
        if (Test-OwnFiles) {
            foreach ($part in Get-OwnNames $demo) {
                if (-not $part.Placed) { continue }
                "{0,-12} {1,-40} {2,7:0.0},{3,7:0.0} {4,6:0.0}x{5,-6:0.0}" -f $part.Kind, $part.Name, $part.X, $part.Y, $part.Width, $part.Height
            }
            return
        }
        $scale = Get-Scale (Get-Window $demo)
        $origin = New-Object LookWin5+POINT; [void][LookWin5]::ClientToScreen((Get-Window $demo), [ref]$origin)
        foreach ($e in Get-Named $demo) {
            $c = $e.Current; $r = $c.BoundingRectangle
            if ($r.IsEmpty -or -not $c.Name) { continue }
            "{0,-12} {1,-40} {2,7:0.0},{3,7:0.0} {4,6:0.0}x{5,-6:0.0}" -f $c.LocalizedControlType, $c.Name, (($r.X - $origin.X) / $scale), (($r.Y - $origin.Y) / $scale), ($r.Width / $scale), ($r.Height / $scale)
        }
    }
    'tour' {
        # Every main screen, in the demo's made-up music. Names are the
        # buttons' screen-reader names (see .claude/rules/demo.md).
        $demo = Get-Demo
        Invoke-Named $demo 'Home'; Save-Shot $demo 'home'
        Invoke-Named $demo 'Explore'; Save-Shot $demo 'explore'
        Invoke-Named $demo 'Library'; Save-Shot $demo 'library'
        Invoke-Named $demo 'Songs'; Save-Shot $demo 'library-songs'
        Invoke-Named $demo 'Playlists'
        Invoke-Named $demo 'Road trip'; Save-Shot $demo 'playlist'
        Invoke-Named $demo 'Liked Music'; Save-Shot $demo 'liked'
        Search-For $demo 'mara'; Save-Shot $demo 'search'
        Invoke-Named $demo 'Home'
        Invoke-Named $demo 'Postcards'; Save-Shot $demo 'album'
        Invoke-Named $demo 'Home'
        Invoke-Named $demo 'Mara Sol'; Save-Shot $demo 'artist'
        Invoke-Named $demo 'Shuffle'; Start-Sleep -Milliseconds 800; Save-Shot $demo 'player-bar'
        Invoke-Named $demo 'Open the player page'; Save-Shot $demo 'player-upnext'
        Invoke-Named $demo 'LYRICS'; Save-Shot $demo 'player-lyrics'
        Invoke-Named $demo 'RELATED'; Save-Shot $demo 'player-related'
        Invoke-Named $demo 'Close the player page'
        Invoke-Named $demo 'Menu'; Save-Shot $demo 'mini-guide'
        Invoke-Named $demo 'Menu'
    }
    'cost' {
        # What the window costs while nobody touches it: the share of one
        # CPU core it used over the last few seconds, and its memory. Idle
        # (nothing playing) must stay at 0%; playing, it wakes about four
        # times a second.
        $demo = Get-Demo
        $before = $demo.TotalProcessorTime
        Start-Sleep -Seconds $Seconds
        $demo.Refresh()
        $used = ($demo.TotalProcessorTime - $before).TotalSeconds
        "CPU: {0:0.00}% of one core over {1} s" -f (100 * $used / $Seconds), $Seconds
        "memory: {0:0} MB private, {1:0} MB working set" -f ($demo.PrivateMemorySize64 / 1MB), ($demo.WorkingSet64 / 1MB)
    }
    'frames' {
        # How many frames the window draws while nobody touches it: the
        # count before and after -Seconds. Playing, about four a second;
        # paused or idle, none.
        $demo = Get-Demo
        $before = Get-Frames $demo
        Start-Sleep -Seconds $Seconds
        $drawn = (Get-Frames $demo) - $before
        "frames: {0} in {1} s ({2:0.0} a second)" -f $drawn, $Seconds, ($drawn / $Seconds)
    }
    'stop' {
        $demo = Get-Demo
        Close-Demo $demo
        "closed the demo (process $($demo.Id))"
    }
}
