# Rehearses YTFast's updater on this computer, without GitHub: a version
# found, downloaded, checked, and put in as YTFast quits. Windows only.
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
#   3. the demo of the old program, out of the way (tools\look\demo.ps1),
#      which finds the release, downloads it and checks it;
#   4. the demo asked to quit: it hands the version over as it ends;
#   5. the helper puts the new program in and starts it with --stay-closed;
#      that run tells the helper that it works, and ends with no window.
#
# It then says what happened: the program in the folder must be the new
# version, the helper's last word "Updated to <version>", no YTFast of that
# folder still running, and no window of it shown meanwhile.
#
# The two programs are debug builds of the same code at two versions:
#
#   cargo build -p ytfast -p ytfast-release     # the old one; keep a copy
#   (raise `version` in Cargo.toml, for the build only)
#   cargo build -p ytfast                       # the new one; keep a copy
#   (put `version` back)
#   .\tools\update\rehearse.ps1 -Old old.exe -New new.exe -NewVersion 1.15.99
#
# Only a portable copy is rehearsed. An installed copy updates by the next
# release's installer, which this script must not run: it would take the
# place of the YTFast installed on this computer (same AppId).
param(
    [Parameter(Mandatory)][string]$Old,
    [Parameter(Mandatory)][string]$New,
    [Parameter(Mandatory)][string]$NewVersion,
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
# The rehearsal's own count of tries as YTFast quits (three for a version):
# every run starts from none.
$tries = Join-Path $env:LOCALAPPDATA 'YtFast\cache\demo-update-on-close.txt'
Remove-Item $tries -ErrorAction SilentlyContinue
$server = $null
$started = $false
$said = [System.Collections.Generic.List[string]]::new()
$ok = $true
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

try {
    $server = Start-Process -FilePath 'python' -WindowStyle Hidden -PassThru -ArgumentList @(
        '-m', 'http.server', "$Port", '--bind', '127.0.0.1', '--directory', "`"$feed`"")
    Start-Sleep -Milliseconds 800
    if ($server.HasExited) { throw "the feed's server did not start (is port $Port taken?)" }

    $env:YTFAST_UPDATE_REHEARSAL = "http://127.0.0.1:$Port"
    $env:YTFAST_UPDATE_REHEARSAL_KEY = $public
    try { & $demo start -Exe $program | Out-Null }
    finally { Remove-Item Env:YTFAST_UPDATE_REHEARSAL, Env:YTFAST_UPDATE_REHEARSAL_KEY }
    $started = $true

    # Found, downloaded and checked: the demo's log says so.
    $ready = $false
    for ($i = 0; $i -lt 240 -and -not $ready; $i++) {
        Start-Sleep -Milliseconds 500
        $ready = (Test-Path $log) -and [bool](Select-String -Path $log -SimpleMatch "YTFast $NewVersion is ready to install" -Quiet)
    }
    Note $ready "the demo ($oldVersion) found YTFast $NewVersion on this computer's feed, downloaded it and checked it"
    if (-not $ready -and (Test-Path $log)) { Get-Content $log | Where-Object { $_ -match 'updates' } | ForEach-Object { $said.Add("      log: $_") } }

    # Quit: the version is handed over as the demo ends.
    & $demo stop | Out-Null
    $started = $false
    $handed = (Test-Path $log) -and [bool](Select-String -Path $log -SimpleMatch "YTFast $NewVersion goes in now that YTFast quits" -Quiet)
    Note $handed 'as it quit, the demo handed the version to the helper'

    # The helper waits for the demo to end, swaps the program, starts the
    # new one with --stay-closed and hears from it. No window may show.
    $result = $null
    $window = $false
    for ($i = 0; $i -lt 600 -and -not $result; $i++) {
        Start-Sleep -Milliseconds 200
        foreach ($ours in @(Get-Ours)) {
            $shown = Get-Process -Id $ours.ProcessId -ErrorAction SilentlyContinue
            if ($shown -and $shown.MainWindowHandle -ne [IntPtr]::Zero) { $window = $true }
        }
        $result = Get-ChildItem $app -Directory -Force -Filter '.ytfast-update-*' |
            ForEach-Object { Join-Path $_.FullName 'result.txt' } | Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    $word = if ($result) { (Get-Content $result -Raw).Trim() } else { 'none in two minutes' }
    Note ($word -eq "Updated to $NewVersion") "the helper's last word: $word"
    Start-Sleep -Milliseconds 1500
    $now = (& $program --version).Trim()
    Note ($now -eq "ytfast $NewVersion") "the program in the folder is now: $now (it was: $oldVersion)"
    $left = @(Get-Ours)
    Note ($left.Count -eq 0) "YTFast stayed closed: $($left.Count) of its programs still running"
    Note (-not $window) 'no window showed while the version went in'
    # What the updater wrote in the demo's log, for the record (the next
    # start makes the log new).
    if (Test-Path $log) { Get-Content $log | Where-Object { $_ -match 'updates:' } | ForEach-Object { $said.Add("      log: $_") } }

    # The next start is the new version: it runs, says once that it was
    # updated, and finds nothing newer.
    $env:YTFAST_UPDATE_REHEARSAL = "http://127.0.0.1:$Port"
    $env:YTFAST_UPDATE_REHEARSAL_KEY = $public
    try { & $demo start -Exe $program | Out-Null }
    finally { Remove-Item Env:YTFAST_UPDATE_REHEARSAL, Env:YTFAST_UPDATE_REHEARSAL_KEY }
    $started = $true
    $told = $false
    for ($i = 0; $i -lt 40 -and -not $told; $i++) {
        Start-Sleep -Milliseconds 250
        $told = (Test-Path $log) -and [bool](Select-String -Path $log -SimpleMatch "YTFast was updated to $NewVersion." -Quiet)
    }
    Note $told "opened again, YTFast $NewVersion runs and says once that it was updated"
    Start-Sleep -Seconds 4
    $again = (Test-Path $log) -and [bool](Select-String -Path $log -SimpleMatch 'is out' -Quiet)
    Note (-not $again) 'and it finds nothing newer to download'
    & $demo stop | Out-Null
    $started = $false
    if (Test-Path $log) { Get-Content $log | Where-Object { $_ -match 'updates:' } | ForEach-Object { $said.Add("      log: $_") } }
}
finally {
    if ($started) { try { & $demo stop | Out-Null } catch { } }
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
