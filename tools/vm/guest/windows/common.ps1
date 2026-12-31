$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
# Native programs' output is read as UTF-8 instead of the console's code page.
[Console]::OutputEncoding = New-Object System.Text.UTF8Encoding($false)
$OutputEncoding = [Console]::OutputEncoding

$ToolsFolder = 'C:\tools'
$NodeFolder = Join-Path $ToolsFolder 'node'
$DotnetFolder = Join-Path $ToolsFolder 'dotnet'
$LlvmFolder = Join-Path $ToolsFolder 'llvm'
$PortableGitFolder = Join-Path $ToolsFolder 'git'
$CargoFolder = Join-Path $env:USERPROFILE '.cargo\bin'
$VsWhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'

function Read-GuestRequest([string]$Path) {
  Get-Content -Raw -Path $Path | ConvertFrom-Json
}

function Find-GitFolder {
  if (Test-Path (Join-Path $PortableGitFolder 'cmd\git.exe')) { return $PortableGitFolder }

  Join-Path $env:ProgramFiles 'Git'
}

function Find-VisualStudioFolder {
  if (-not (Test-Path $VsWhere)) { return $null }

  & $VsWhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.ARM64 -property installationPath
}

# UTF-8 without a byte order mark, flushed per line so the host can follow it.
function Open-GuestLog([string]$Path) {
  New-Item -ItemType Directory -Force -Path (Split-Path $Path) | Out-Null
  $stream = [System.IO.File]::Open($Path, 'Append', 'Write', 'ReadWrite')
  $writer = New-Object System.IO.StreamWriter($stream, (New-Object System.Text.UTF8Encoding($false)))
  $writer.AutoFlush = $true
  $writer
}

function Write-GuestStatus($Request, [string]$Stage, [int]$Code) {
  $json = @{ stage = $Stage; code = $Code } | ConvertTo-Json -Compress
  [System.IO.File]::WriteAllText($Request.status, $json, (New-Object System.Text.UTF8Encoding($false)))
}

# Runs a program and writes its output to a log until the program exits. PowerShell's `& program | ...` instead reads
# until every process with the output open closes it, which a program the command started and that runs on, such as a
# game session or an MSBuild node, does only when it ends (launch.ps1 does the same for prlctl exec).
Add-Type -TypeDefinition @'
using System;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Text;
using System.Threading;

public static class GuestProcess
{
    private const int DrainMilliseconds = 5000;

    public static int Run(string program, string[] arguments, string directory, StreamWriter log)
    {
        var start = new ProcessStartInfo(program, string.Join(" ", arguments.Select(Quote)))
        {
            UseShellExecute = false,
            WorkingDirectory = directory,
            RedirectStandardOutput = true,
            RedirectStandardError = true,
            StandardOutputEncoding = new UTF8Encoding(false),
            StandardErrorEncoding = new UTF8Encoding(false),
        };
        var ends = new CountdownEvent(2);
        var isOpen = true;
        DataReceivedEventHandler write = (_, line) =>
        {
            if (line.Data == null)
            {
                ends.Signal();
                return;
            }
            lock (log)
            {
                if (isOpen)
                {
                    log.WriteLine(line.Data);
                }
            }
        };
        using (var process = new Process { StartInfo = start })
        {
            process.OutputDataReceived += write;
            process.ErrorDataReceived += write;
            process.Start();
            process.BeginOutputReadLine();
            process.BeginErrorReadLine();
            while (!process.WaitForExit(500)) { }
            bool isDrained = ends.Wait(DrainMilliseconds);
            lock (log)
            {
                isOpen = false;
                if (!isDrained)
                {
                    log.WriteLine("vm: programs the command started still have its output open; they run on");
                }
            }
            return process.ExitCode;
        }
    }

    /// The quoting CommandLineToArgvW and the C runtime read.
    private static string Quote(string argument)
    {
        if (argument.Length > 0 && argument.IndexOfAny(new[] { ' ', '\t', '"' }) < 0)
        {
            return argument;
        }
        var quoted = new StringBuilder("\"");
        int backslashes = 0;
        foreach (char character in argument)
        {
            if (character == '\\')
            {
                backslashes++;
                continue;
            }
            quoted.Append('\\', character == '"' ? backslashes * 2 + 1 : backslashes);
            backslashes = 0;
            quoted.Append(character);
        }
        quoted.Append('\\', backslashes * 2).Append('"');
        return quoted.ToString();
    }
}
'@

# Runs a native command in PowerShell's location, writing its standard output and error to the log, and returns its
# exit code. Batch files (pnpm's shims) run through cmd.exe, as PowerShell runs them.
function Invoke-Logged([System.IO.StreamWriter]$Log, [string]$Program, [string[]]$Arguments) {
  if ($null -eq $Arguments) { $Arguments = @() }
  $application = Get-Command $Program -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $application) {
    $Log.WriteLine("vm: $Program isn't a program on PATH")
    return 1
  }
  $path = $application.Source
  $directory = (Get-Location -PSProvider FileSystem).ProviderPath
  if ($path -match '\.(cmd|bat)$') {
    return [GuestProcess]::Run($env:ComSpec, @('/d', '/c', $path) + $Arguments, $directory, $Log)
  }
  [GuestProcess]::Run($path, [string[]]$Arguments, $directory, $Log)
}

# The build environment of the repository's tasks: MSVC for the machine's architecture, LLVM for crates that compile
# C with clang, and Git's POSIX tools for reman's `sh -c`. Git's `usr\bin` goes last because its `link.exe` shadows
# MSVC's linker.
function Enter-BuildEnvironment {
  $git = Find-GitFolder
  $env:Path = "$LlvmFolder\bin;$CargoFolder;$git\cmd;$NodeFolder;$DotnetFolder;$env:Path"

  $visualStudio = Find-VisualStudioFolder
  if ($visualStudio) {
    # Launch-VsDevShell accepts only x86 and amd64 host tools; ARM64 Windows runs them emulated.
    $arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'amd64' }
    & (Join-Path $visualStudio 'Common7\Tools\Launch-VsDevShell.ps1') -Arch $arch -HostArch amd64 -SkipAutomaticLocation | Out-Null
  }

  $env:Path = "$env:Path;$git\usr\bin"
  $env:DOTNET_ROOT = $DotnetFolder
  $env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
  $env:CARGO_INCREMENTAL = '0'
  # Debug info is most of a build folder's size; panics still name their location.
  $env:CARGO_PROFILE_DEV_DEBUG = '0'
  $env:CARGO_PROFILE_TEST_DEBUG = '0'
  $env:RUST_BACKTRACE = '1'
}

# Windows Defender's detections since `$Since`, as `<file>: <threat>`.
function Get-DefenderDetections([datetime]$Since) {
  $threats = @{}
  foreach ($threat in Get-MpThreat -ErrorAction SilentlyContinue) { $threats[$threat.ThreatID] = $threat.ThreatName }

  Get-MpThreatDetection -ErrorAction SilentlyContinue |
    Where-Object { $_.InitialDetectionTime -ge $Since } |
    ForEach-Object {
      $name = $threats[$_.ThreatID]
      foreach ($resource in $_.Resources) { "${resource}: $name" }
    }
}
