param([Parameter(Mandatory)][string]$RequestPath)

. (Join-Path $PSScriptRoot 'common.ps1')

$request = Read-GuestRequest $RequestPath
$log = Open-GuestLog $request.log

try {
  if (-not (Find-VisualStudioFolder)) {
    $installer = Join-Path $env:TEMP 'vs_BuildTools.exe'
    $log.WriteLine('vm: installing Visual Studio Build Tools')
    Invoke-WebRequest -UseBasicParsing 'https://aka.ms/vs/17/release/vs_BuildTools.exe' -OutFile $installer
    $arguments = '--wait --quiet --norestart --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended ' +
      '--add Microsoft.VisualStudio.Component.VC.Tools.ARM64 --add Microsoft.VisualStudio.Component.VC.Tools.x86.x64 ' +
      '--add Microsoft.VisualStudio.Component.Windows11SDK.22621'
    $process = Start-Process -FilePath $installer -ArgumentList $arguments -Wait -PassThru
    # 3010: installed, restart required.
    if ($process.ExitCode -ne 0 -and $process.ExitCode -ne 3010) { throw "Visual Studio Build Tools failed with $($process.ExitCode)" }
  }

  # Defender's machine-learning detections flag test executables now and then (TrojanDropper:Win32/Dapato!pz), so only
  # the build output is excluded; `cargo vm scan` checks executables outside of it.
  $target = Join-Path $request.repository 'target'
  if ((Get-MpPreference).ExclusionPath -notcontains $target) {
    $log.WriteLine("vm: excluding $target from Windows Defender's real-time scans")
    Add-MpPreference -ExclusionPath $target
  }

  Write-GuestStatus $request 'command' 0
} catch {
  $log.WriteLine("vm: $_")
  Write-GuestStatus $request 'command' 1
  exit 1
} finally {
  $log.Dispose()
}
