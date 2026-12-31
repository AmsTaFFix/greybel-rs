param([Parameter(Mandatory)][string]$RequestPath)

. (Join-Path $PSScriptRoot 'common.ps1')

$request = Read-GuestRequest $RequestPath
$log = Open-GuestLog $request.log

# What test runs start: the repository's programs, the game, .NET test hosts, Node, VS Code and Playwright's browsers.
$names = @('greybel*', 'greyhack*', 'Grey Hack', 'testhost', 'dotnet', 'node', 'Code', 'chrome', 'cargo-nextest')
foreach ($process in Get-Process -Name $names -ErrorAction SilentlyContinue) {
  $log.WriteLine("vm: ending $($process.ProcessName) $($process.Id)")
  Stop-Process -Id $process.Id -Force -ErrorAction SilentlyContinue
}

Write-GuestStatus $request 'command' 0
$log.Dispose()
