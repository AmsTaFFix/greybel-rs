param([Parameter(Mandatory)][string]$RequestPath)

. (Join-Path $PSScriptRoot 'common.ps1')

$request = Read-GuestRequest $RequestPath
$log = Open-GuestLog $request.log
$start = Get-Date

# The build folder is excluded from real-time scans, so the executables are copied out and scanned there.
$copies = Join-Path $env:TEMP 'greybel-vm-scan'
if (Test-Path $copies) { Remove-Item -Recurse -Force $copies }
New-Item -ItemType Directory -Force -Path $copies | Out-Null

$count = 0
foreach ($path in $request.paths) {
  $source = Join-Path $request.repository $path
  foreach ($file in Get-ChildItem -Path $source -Recurse -File -Include '*.exe', '*.dll' -ErrorAction SilentlyContinue) {
    $relative = $file.FullName.Substring($request.repository.TrimEnd('\').Length + 1)
    $target = Join-Path $copies ($relative -replace '[\\/]', '--')
    Copy-Item $file.FullName $target -Force
    $count++
  }
}
$log.WriteLine("vm: scanning $count files")

$scanner = Join-Path $env:ProgramFiles 'Windows Defender\MpCmdRun.exe'
$code = Invoke-Logged $log $scanner @('-Scan', '-ScanType', '3', '-File', $copies, '-DisableRemediation')
foreach ($detection in Get-DefenderDetections $start) {
  $log.WriteLine("vm: Windows Defender detected $detection")
}

Remove-Item -Recurse -Force $copies -ErrorAction SilentlyContinue

# MpCmdRun exits with 2 when it finds threats.
Write-GuestStatus $request 'command' $code
$log.Dispose()
exit $code
