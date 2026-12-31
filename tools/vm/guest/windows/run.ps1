param([Parameter(Mandatory)][string]$RequestPath)

. (Join-Path $PSScriptRoot 'common.ps1')

$request = Read-GuestRequest $RequestPath
$log = Open-GuestLog $request.log
$start = Get-Date
$stage = 'sync'

function Stop-Run([int]$Code) {
  Write-GuestStatus $request $stage $Code
  $log.Dispose()
  exit $Code
}

try {
  Enter-BuildEnvironment
  if ($request.environment) {
    foreach ($variable in $request.environment.PSObject.Properties) { Set-Item -Path "env:$($variable.Name)" -Value $variable.Value }
  }

  $repository = $request.repository
  $sync = $request.sync
  if (-not (Test-Path (Join-Path $repository '.git'))) {
    New-Item -ItemType Directory -Force -Path $repository | Out-Null
    $code = Invoke-Logged $log 'git' @('-C', $repository, 'init', '--quiet')
    if ($code -ne 0) { Stop-Run $code }
  }

  $lock = Join-Path $repository '.git\index.lock'
  if (Test-Path $lock) { Remove-Item -Force $lock }

  if ($sync.bundle) {
    $code = Invoke-Logged $log 'git' @('-C', $repository, 'fetch', '--quiet', '--force', $sync.bundle, "$($sync.reference):$($sync.reference)")
    if ($code -ne 0) { Stop-Run $code }
  }

  $code = Invoke-Logged $log 'git' @('-C', $repository, 'checkout', '--quiet', '--detach', '--force', $sync.commit)
  if ($code -eq 0) { $code = Invoke-Logged $log 'git' @('-C', $repository, 'clean', '-fdq') }
  if ($code -ne 0) { Stop-Run $code }
  $log.WriteLine("vm: synced $($sync.commit)")

  if (-not $request.command) { Stop-Run 0 }

  $stage = 'command'
  $directory = if ($request.directory) { Join-Path $repository $request.directory } else { $repository }
  Set-Location $directory
  $command = @($request.command)
  $log.WriteLine("vm: $($command -join ' ')")
  $code = Invoke-Logged $log $command[0] @($command | Select-Object -Skip 1)

  foreach ($detection in Get-DefenderDetections $start) {
    $log.WriteLine("vm: Windows Defender quarantined $detection")
  }

  $log.WriteLine("vm: exit code $code")
  Stop-Run $code
} catch {
  $log.WriteLine("vm: $_")
  Stop-Run 1
}
