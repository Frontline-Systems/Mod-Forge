# ModForge update test feed. Serves test updates to a ModForge "update test build" on this PC only (127.0.0.1).
# It changes nothing on the PC and stops when the window is closed. Works in Windows PowerShell 5.1.
param([string]$ControlFile = "", [int]$Port = 47820)
$ErrorActionPreference = "Stop"
$here = Split-Path -Parent $MyInvocation.MyCommand.Path
$list = @(
  @("genuine",     "Genuine update             ModForge should install it"),
  @("none",        "Nothing published          ModForge should say there are no releases"),
  @("tampered",    "Package changed            ModForge must refuse it"),
  @("wrong-key",   "Signed with another key    ModForge must refuse it"),
  @("wrong-version", "Lies about its version     ModForge must refuse it"),
  @("interrupted", "Download breaks halfway    ModForge should say so and stay as it is"),
  @("dev-on-stable", "Test build on Stable       ModForge must refuse it on the Stable channel")
)
$script:scenario = "genuine"
function Show-Menu {
  Write-Host ""; Write-Host "ModForge update test feed" -ForegroundColor Red; Write-Host "Press a number to choose what ModForge is offered. Close this window to go offline."; Write-Host ""
  for ($i = 0; $i -lt $list.Count; $i++) { $mark = " "; if ($list[$i][0] -eq $script:scenario) { $mark = ">" }; Write-Host (" {0} {1}  {2}" -f $mark, ($i + 1), $list[$i][1]) }
  Write-Host ""
}
function Send-Text($stream, [string]$status, [string]$body, [string]$type) {
  $b = [Text.Encoding]::UTF8.GetBytes($body)
  $h = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 $status`r`nContent-Type: $type`r`nContent-Length: $($b.Length)`r`nConnection: close`r`n`r`n")
  $stream.Write($h, 0, $h.Length); $stream.Write($b, 0, $b.Length); $stream.Flush()
}
function Send-File($stream, [string]$path, [bool]$break) {
  $f = [IO.File]::OpenRead($path)
  try {
    $h = [Text.Encoding]::ASCII.GetBytes("HTTP/1.1 200 OK`r`nContent-Type: application/octet-stream`r`nContent-Length: $($f.Length)`r`nConnection: close`r`n`r`n")
    $stream.Write($h, 0, $h.Length)
    $buf = New-Object byte[] 131072; $sent = 0
    while (($n = $f.Read($buf, 0, $buf.Length)) -gt 0) {
      $stream.Write($buf, 0, $n); $stream.Flush(); $sent += $n
      Start-Sleep -Milliseconds 40   # slow enough to watch the progress bar
      if ($break -and $sent -gt ($f.Length / 2)) { Write-Host "  connection dropped on purpose"; return }
    }
  } finally { $f.Close() }
}

$listener = New-Object Net.Sockets.TcpListener ([Net.IPAddress]::Loopback, $Port)
try { $listener.Start() } catch { Write-Host "Could not start: port $Port is in use. Is this feed already running?" -ForegroundColor Yellow; if (-not $ControlFile) { Read-Host "Press Enter to close" }; exit 1 }
if (-not $ControlFile) { Show-Menu }
while ($true) {
  if ($ControlFile) { if (Test-Path $ControlFile) { $t = (Get-Content $ControlFile -Raw); if ($t) { $script:scenario = $t.Trim() } } }
  elseif ([Console]::KeyAvailable) {
    $k = [Console]::ReadKey($true).KeyChar.ToString(); $n = 0
    if ([int]::TryParse($k, [ref]$n) -and $n -ge 1 -and $n -le $list.Count) { $script:scenario = $list[$n - 1][0]; Show-Menu }
  }
  if (-not $listener.Pending()) { Start-Sleep -Milliseconds 40; continue }
  $client = $listener.AcceptTcpClient()
  try {
    $client.ReceiveTimeout = 3000
    $stream = $client.GetStream()
    $reader = New-Object IO.StreamReader ($stream, [Text.Encoding]::ASCII)
    $line = $reader.ReadLine()
    while ($true) { $x = $reader.ReadLine(); if ([string]::IsNullOrEmpty($x)) { break } }
    # Only two kinds of address exist, both matched exactly, so no request can reach any other file.
    if ($line -match '^GET /modforge-rehearsal/(stable|development)/latest\.json ') {
      $file = Join-Path $here ("{0}\{1}.json" -f $script:scenario, $Matches[1])
      if (Test-Path $file) { Write-Host "  $($script:scenario): $($Matches[1]) channel asked, update offered"; Send-Text $stream "200 OK" ([IO.File]::ReadAllText($file)) "application/json" }
      else { Write-Host "  $($script:scenario): $($Matches[1]) channel asked, nothing there"; Send-Text $stream "404 Not Found" "not found" "text/plain" }
    } elseif ($line -match '^GET /modforge-rehearsal/files/(update|tampered|broken)\.exe ') {
      $name = $Matches[1]; $file = "$name.exe"; if ($name -eq "broken") { $file = "update.exe" }
      Write-Host "  download started"; Send-File $stream (Join-Path $here $file) ($name -eq "broken")
    } else { Send-Text $stream "404 Not Found" "not found" "text/plain" }
  } catch { Write-Host "  connection closed" } finally { $client.Close() }
}
