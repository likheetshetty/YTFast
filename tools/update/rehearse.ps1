# Rehearses YTFast's updater on this computer, without GitHub: a version
# found, downloaded, checked, and put in by itself. Windows only.
#
# The updater takes its releases from GitHub, so a new way to install could
# only be tried once a release carried it. A debug build's demo can take
# them from a feed on this computer instead (`Updates::rehearsal` in
# crates/ytfast/src/update.rs: YTFAST_UPDATE_REHEARSAL and
# YTFAST_UPDATE_REHEARSAL_KEY; a release build knows neither). This script
# makes that feed from two programs you built and runs the whole path:
#
#   1. a copy of the old program in a folder of its own, as a portable copy;
#   2. a release of the new program beside it, made by ytfast-release and
#      signed with a key made for this run only (never the release key);
#   3. the demo of the old program, which finds the release, downloads it
#      and checks it;
#   4. the version goes in by itself, one of two ways (-Way):
#      Quit    the demo runs out of the way (tools\look\demo.ps1) and is
#              asked to quit: it hands the version over as it ends, the
#              helper puts the new program in and starts it with
#              --stay-closed, and that run tells the helper that it works
#              and ends with no window;
#      Hidden  the demo runs without a window (--hidden), as YTFast started
#              with the computer: once it has rested (five seconds in a
#              rehearsal, ten minutes for real), it hands the version over
#              and ends, and the helper starts the new program without a
#              window again;
#      Restart the demo runs out of the way and its "Restart to update" is
#              pressed: it closes, and the helper starts the new program,
#              as the demo again, its window out of the way too.
#
# It then says what happened: the program in the folder must be the new
# version, the helper's last word "Updated to <version>", YTFast left as
# it was (closed, or running without a window), and no window of it shown
# meanwhile. With -TriesSpent the version counts as tried three times
# already: nothing may go in by itself, and the old program must stay.
#
# The two programs are debug builds of the same code at two versions:
#
#   cargo build -p ytfast -p ytfast-release     # the old one; keep a copy
#   (raise `version` in Cargo.toml, for the build only)
#   cargo build -p ytfast                       # the new one; keep a copy
#   (put `version` back)
#   .\tools\update\rehearse.ps1 -Old old.exe -New new.exe -NewVersion 1.15.99
#   .\tools\update\rehearse.ps1 -Old old.exe -New new.exe -NewVersion 1.15.99 -Way Hidden
#
# Only a portable copy is rehearsed. An installed copy updates by the next
# release's installer, which this script must not run: it would take the
# place of the YTFast installed on this computer (same AppId).
param(
    [Parameter(Mandatory)][string]$Old,
    [Parameter(Mandatory)][string]$New,
    [Parameter(Mandatory)][string]$NewVersion,
    [ValidateSet('Quit', 'Hidden', 'Restart')][string]$Way = 'Quit',
    [switch]$TriesSpent,
    [int]$Port = 47615,
    # Leaves the run's folder (target\update-rehearsal\run) for a look.
    [switch]$Keep
)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$demo = Join-Path $root 'tools\look\demo.ps1'
$release = Join-Path $root 'target\debug\ytfast-release.exe'
if (-not (Test-Path $release)) { throw 'no target\debug\ytfast-release.exe (cargo build -p ytfast-release)' }
$Old = (Resolve-Path $Old).Path
$New = (Resolve-Path $New).Path

if (-not ('RehearseWin1' -as [type])) {
    Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class RehearseWin1 {
    delegate bool EachWindow(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] static extern bool EnumWindows(EachWindow each, IntPtr l);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint process);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out RECT r);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, System.Text.StringBuilder text, int most);
    [StructLayout(LayoutKind.Sequential)] struct RECT { public int L, T, R, B; }
    // The process's visible windows named YTFast (its own window; never
    // .NET's MainWindowHandle, which is the window library's unseen
    // helper window): 0 none, 1 out of the way, 2 on a screen.
    public static int Shown(int process) {
        int shown = 0;
        EnumWindows((h, l) => {
            uint owner;
            GetWindowThreadProcessId(h, out owner);
            if (owner != (uint)process || !IsWindowVisible(h)) return true;
            var title = new System.Text.StringBuilder(64);
            GetWindowText(h, title, 64);
            if (title.ToString() != "YTFast") return true;
            RECT at;
            GetWindowRect(h, out at);
            shown = Math.Max(shown, at.R > -1000 ? 2 : 1);
            return true;
        }, IntPtr.Zero);
        return shown;
    }
}
'@
}

$run = Join-Path $root 'target\update-rehearsal\run'
if (Test-Path $run) { Remove-Item $run -Recurse -Force }
$app = Join-Path $run 'app'
$feed = Join-Path $run 'feed'
New-Item -ItemType Directory -Force $app, $feed | Out-Null
$program = Join-Path $app 'ytfast.exe'
Copy-Item $Old $program
# What tells the updater that this copy may update itself (a debug build
# does not write it).
Set-Content -Path (Join-Path $app 'ytfast-portable.txt') -Value 'ytfast-portable-v1'
$oldVersion = (& $program --version).Trim()

# A key for this run only, and the release it signs.
$key = Join-Path $run 'rehearsal-key.hex'
$public = (& $release key $key | Select-Object -Last 1).Trim()
if ($public -notmatch '^[0-9a-f]{64}$') { throw "ytfast-release made no key: $public" }
& $release pack $NewVersion $key $feed $New | Out-Null
$assets = Get-ChildItem $feed -File | ForEach-Object {
    @{ name = $_.Name; size = $_.Length; browser_download_url = "http://127.0.0.1:$Port/$($_.Name)" }
}
$latest = @{
    tag_name = "v$NewVersion"; html_url = "http://127.0.0.1:$Port/"
    draft = $false; prerelease = $false; assets = @($assets)
}
# Without a byte-order mark: the updater reads plain JSON.
[System.IO.File]::WriteAllText((Join-Path $feed 'latest.json'), ($latest | ConvertTo-Json -Depth 4))

$log = Join-Path $env:LOCALAPPDATA 'YtFast\cache\ytfast-demo.log'
# The rehearsal's own count of tries (three for a version): every run
# starts from none, or, with -TriesSpent, from all three.
$tries = Join-Path $env:LOCALAPPDATA 'YtFast\cache\demo-update-on-close.txt'
Remove-Item $tries -ErrorAction SilentlyContinue
if ($TriesSpent) { [System.IO.File]::WriteAllText($tries, "$NewVersion 3`n") }
$server = $null
$started = $false
$said = [System.Collections.Generic.List[string]]::new()
$ok = $true
$window = $false
function Note([bool]$good, [string]$words) {
    $script:said.Add(('{0}  {1}' -f $(if ($good) { 'ok  ' } else { 'FAIL' }), $words))
    if (-not $good) { $script:ok = $false }
}
# The YTFast programs running from the run's folder (the demo, the helper,
# the new version started by the helper).
function Get-Ours {
    Get-CimInstance Win32_Process -Filter "Name = 'ytfast.exe' OR Name = 'helper.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.ExecutablePath -and $_.ExecutablePath.StartsWith($run, [System.StringComparison]::OrdinalIgnoreCase) }
}
# Looks for a window of theirs: one on a screen ends them at once (whoever
# uses the computer comes first), and any window is noted.
function Watch-Windows([switch]$AllowAway) {
    foreach ($ours in @(Get-Ours)) {
        $shown = [RehearseWin1]::Shown([int]$ours.ProcessId)
        if ($shown -eq 2) {
            Stop-Process -Id $ours.ProcessId -Force -ErrorAction SilentlyContinue
            throw 'a window of the rehearsal was on a screen: its program was ended'
        }
        if ($shown -eq 1 -and -not $AllowAway) { $script:window = $true }
    }
}
function Test-Log([string]$words) { (Test-Path $log) -and [bool](Select-String -Path $log -SimpleMatch $words -Quiet) }
function Add-Log { if (Test-Path $log) { Get-Content $log | Where-Object { $_ -match 'updates:' } | ForEach-Object { $said.Add("      log: $_") } } }
function Get-Result {
    Get-ChildItem $app -Directory -Force -Filter '.ytfast-update-*' |
        ForEach-Object { Join-Path $_.FullName 'result.txt' } | Where-Object { Test-Path $_ } | Select-Object -First 1
}
function Get-HandedOver { @(Get-ChildItem $app -Directory -Force -Filter '.ytfast-update-*' | Where-Object { Test-Path (Join-Path $_.FullName 'handoff.json') }) }
# Asks the demo of the run's folder to quit, as its icon's Quit does.
function Stop-Ours {
    Start-Process -FilePath $program -ArgumentList '--demo', '--quit' -WindowStyle Hidden -Wait
    for ($i = 0; $i -lt 100 -and @(Get-Ours | Where-Object Name -eq 'ytfast.exe').Count -gt 0; $i++) { Start-Sleep -Milliseconds 100 }
}
function Wait-Ready {
    $ready = $false
    for ($i = 0; $i -lt 240 -and -not $ready; $i++) {
        Start-Sleep -Milliseconds 500
        $ready = Test-Log "YTFast $NewVersion is ready to install"
    }
    Note $ready "the demo ($oldVersion) found YTFast $NewVersion on this computer's feed, downloaded it and checked it"
    if (-not $ready) { Add-Log }
}

try {
    $server = Start-Process -FilePath 'python' -WindowStyle Hidden -PassThru -ArgumentList @(
        '-m', 'http.server', "$Port", '--bind', '127.0.0.1', '--directory', "`"$feed`"")
    Start-Sleep -Milliseconds 800
    if ($server.HasExited) { throw "the feed's server did not start (is port $Port taken?)" }
    $env:YTFAST_UPDATE_REHEARSAL = "http://127.0.0.1:$Port"
    $env:YTFAST_UPDATE_REHEARSAL_KEY = $public

    if ($Way -eq 'Quit') {
        & $demo start -Exe $program | Out-Null
        $started = $true
        Wait-Ready
        # Quit: the version is handed over as the demo ends.
        & $demo stop | Out-Null
        $started = $false
        if ($TriesSpent) {
            Start-Sleep -Seconds 3
            Note (Test-Log "YTFast $NewVersion did not go in by itself, 3 times") 'tried three times already: the log says that it goes in no more by itself'
            Note ((Get-HandedOver).Count -eq 0) 'nothing was handed to the helper'
        } else {
            Note (Test-Log "YTFast $NewVersion goes in now that YTFast quits") 'as it quit, the demo handed the version to the helper'
            # The helper waits for the demo to end, swaps the program,
            # starts the new one with --stay-closed and hears from it.
            $result = $null
            for ($i = 0; $i -lt 600 -and -not $result; $i++) {
                Start-Sleep -Milliseconds 200
                Watch-Windows
                $result = Get-Result
            }
            $word = if ($result) { (Get-Content $result -Raw).Trim() } else { 'none in two minutes' }
            Note ($word -eq "Updated to $NewVersion") "the helper's last word: $word"
            Start-Sleep -Milliseconds 1500
        }
        Add-Log
        $now = (& $program --version).Trim()
        $wanted = if ($TriesSpent) { $oldVersion } else { "ytfast $NewVersion" }
        Note ($now -eq $wanted) "the program in the folder is now: $now (it was: $oldVersion)"
        $left = @(Get-Ours)
        Note ($left.Count -eq 0) "YTFast stayed closed: $($left.Count) of its programs still running"
        Note (-not $window) 'no window showed while the version went in'

        if (-not $TriesSpent) {
            # The next start is the new version: it runs, says once that it
            # was updated, and finds nothing newer.
            & $demo start -Exe $program | Out-Null
            $started = $true
            $told = $false
            for ($i = 0; $i -lt 40 -and -not $told; $i++) {
                Start-Sleep -Milliseconds 250
                $told = Test-Log "YTFast was updated to $NewVersion."
            }
            Note $told "opened again, YTFast $NewVersion runs and says once that it was updated"
            Start-Sleep -Seconds 4
            Note (-not (Test-Log 'is out')) 'and it finds nothing newer to download'
            & $demo stop | Out-Null
            $started = $false
            Add-Log
        }
    } elseif ($Way -eq 'Restart') {
        & $demo start -Exe $program | Out-Null
        $started = $true
        $first = @(Get-Ours | Where-Object Name -eq 'ytfast.exe')[0].ProcessId
        Wait-Ready
        # The Update badge opens the update window; its button restarts.
        & $demo press -Names 'Update available' | Out-Null
        & $demo press -Names 'Restart to update' | Out-Null
        $result = $null
        for ($i = 0; $i -lt 600 -and -not $result; $i++) {
            Start-Sleep -Milliseconds 200
            Watch-Windows -AllowAway
            $result = Get-Result
        }
        $started = $false
        Remove-Item (Join-Path $root 'target\look\demo.pid'), (Join-Path $root 'target\look\demo.away') -ErrorAction SilentlyContinue
        $word = if ($result) { (Get-Content $result -Raw).Trim() } else { 'none in two minutes' }
        Note ($word -eq "Updated to $NewVersion") "the helper's last word: $word"
        $job = Get-HandedOver | Select-Object -First 1
        $words = if ($job) { (Get-Content (Join-Path $job.FullName 'handoff.json') -Raw | ConvertFrom-Json).arguments -join ' ' } else { 'nothing handed over' }
        Note ($words -eq '--demo') "the helper started the new version with: $words"
        for ($i = 0; $i -lt 15; $i++) { Start-Sleep -Milliseconds 200; Watch-Windows -AllowAway }
        $again = @(Get-Ours | Where-Object { $_.Name -eq 'ytfast.exe' -and $_.CommandLine -match '--demo' })
        Note ($again.Count -eq 1 -and $again[0].ProcessId -ne $first) "the demo is open again: $($again.Count) of it, a new one"
        $shown = if ($again.Count -eq 1) { [RehearseWin1]::Shown([int]$again[0].ProcessId) } else { -1 }
        Note ($shown -eq 1) 'its window is open, out of the way'
        $now = (& $program --version).Trim()
        Note ($now -eq "ytfast $NewVersion") "the program in the folder is now: $now (it was: $oldVersion)"
        Add-Log
        Stop-Ours
        Start-Sleep -Milliseconds 800
        $left = @(Get-Ours)
        Note ($left.Count -eq 0) "asked to quit, it ended: $($left.Count) of its programs still running"
    } else {
        # Without a window, as YTFast started with the computer. Should a
        # window open all the same, it opens out of the way.
        $env:YTFAST_DEMO_AWAY = '1'
        $first = Start-Process -FilePath $program -ArgumentList '--demo', '--hidden' -WindowStyle Hidden -PassThru
        $started = $true
        for ($i = 0; $i -lt 15; $i++) { Start-Sleep -Milliseconds 200; Watch-Windows }
        Note ((-not $first.HasExited) -and -not $window) 'the demo runs without a window, as YTFast started with the computer'
        Wait-Ready
        if ($TriesSpent) {
            for ($i = 0; $i -lt 100; $i++) { Start-Sleep -Milliseconds 200; Watch-Windows }
            Note (Test-Log "YTFast $NewVersion did not go in by itself, 3 times") 'tried three times already: the log says that it goes in no more by itself'
            Note (-not $first.HasExited) 'the demo runs on, as it was'
            Note ((Get-HandedOver).Count -eq 0) 'nothing was handed to the helper'
            Add-Log
            Stop-Ours
            $started = $false
            Start-Sleep -Seconds 2
            Note ((Get-HandedOver).Count -eq 0) 'nor as it quit'
            $now = (& $program --version).Trim()
            Note ($now -eq $oldVersion) "the program in the folder is still: $now"
        } else {
            # It rests, hands the version over and ends; the helper puts
            # the new program in and starts it without a window again.
            $result = $null
            for ($i = 0; $i -lt 600 -and -not $result; $i++) {
                Start-Sleep -Milliseconds 200
                Watch-Windows
                $result = Get-Result
            }
            $word = if ($result) { (Get-Content $result -Raw).Trim() } else { 'none in two minutes' }
            Note ($word -eq "Updated to $NewVersion") "the helper's last word: $word"
            Note $first.HasExited 'the demo that rested has ended'
            $job = Get-HandedOver | Select-Object -First 1
            $words = if ($job) { (Get-Content (Join-Path $job.FullName 'handoff.json') -Raw | ConvertFrom-Json).arguments -join ' ' } else { 'nothing handed over' }
            Note ($words -eq '--demo --hidden') "the helper started the new version with: $words"
            for ($i = 0; $i -lt 15; $i++) { Start-Sleep -Milliseconds 200; Watch-Windows }
            $again = @(Get-Ours | Where-Object { $_.Name -eq 'ytfast.exe' -and $_.CommandLine -match '--hidden' })
            Note ($again.Count -eq 1 -and $again[0].ProcessId -ne $first.Id) "YTFast runs again without a window: $($again.Count) of it, a new one"
            $now = (& $program --version).Trim()
            Note ($now -eq "ytfast $NewVersion") "the program in the folder is now: $now (it was: $oldVersion)"
            $told = $false
            for ($i = 0; $i -lt 40 -and -not $told; $i++) {
                Start-Sleep -Milliseconds 250
                $told = Test-Log "YTFast was updated to $NewVersion."
            }
            Note $told 'its log says once that it was updated'
            Note (-not $window) 'no window showed, before or after'
            Start-Sleep -Seconds 4
            Note (-not (Test-Log 'is out')) 'and it finds nothing newer to download'
            Add-Log
            Stop-Ours
            $started = $false
        }
        Start-Sleep -Milliseconds 800
        $left = @(Get-Ours)
        Note ($left.Count -eq 0) "asked to quit, it ended: $($left.Count) of its programs still running"
    }
}
finally {
    Remove-Item Env:YTFAST_UPDATE_REHEARSAL, Env:YTFAST_UPDATE_REHEARSAL_KEY, Env:YTFAST_DEMO_AWAY -ErrorAction SilentlyContinue
    if ($started -and $Way -ne 'Hidden') { try { & $demo stop | Out-Null } catch { } }
    foreach ($ours in @(Get-Ours)) { Stop-Process -Id $ours.ProcessId -Force -ErrorAction SilentlyContinue }
    if ($server -and -not $server.HasExited) { Stop-Process -Id $server.Id -Force -ErrorAction SilentlyContinue }
    Remove-Item $tries -ErrorAction SilentlyContinue
    if (-not $Keep -and (Test-Path $run)) {
        Start-Sleep -Milliseconds 500
        Remove-Item $run -Recurse -Force -ErrorAction SilentlyContinue
    }
}
$said
if ($ok) { 'The rehearsal passed.' } else { 'The rehearsal FAILED.'; exit 1 }
