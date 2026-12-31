# Runs a guest script in a process that inherits no handles: prlctl exec waits until every process with its streams
# open ends, so a program the script starts and that runs on, such as a game session or an MSBuild node, would delay it.
param([string]$Script, [string]$RequestPath)

$arguments = @('-NoProfile', '-NonInteractive', '-ExecutionPolicy', 'Bypass', '-File', "`"$Script`"", '-RequestPath', "`"$RequestPath`"")
$process = Start-Process powershell -ArgumentList $arguments -WindowStyle Hidden -PassThru
$process.WaitForExit()
exit $process.ExitCode
