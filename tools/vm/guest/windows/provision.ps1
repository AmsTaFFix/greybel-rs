param([Parameter(Mandatory)][string]$RequestPath)

. (Join-Path $PSScriptRoot 'common.ps1')

# Node's and .NET's major versions follow .github/workflows; pnpm, wasm-bindgen and tools.toml's crates come from the
# request, which reads them from the repository.
$NodeMajor = '24'
$DotnetChannel = '10.0'
$LlvmVersion = '23.1.6'

$request = Read-GuestRequest $RequestPath
$log = Open-GuestLog $request.log
$downloads = Join-Path $env:TEMP 'greybel-vm-provision'
$isArm = $env:PROCESSOR_ARCHITECTURE -eq 'ARM64'

function Invoke-Step([string]$Program, [string[]]$Arguments) {
  $code = Invoke-Logged $log $Program $Arguments
  if ($code -ne 0) { throw "$Program $($Arguments -join ' ') failed with $code" }
}

function Save-Download([string]$Url, [string]$Name) {
  $path = Join-Path $downloads $Name
  if (-not (Test-Path $path)) {
    $log.WriteLine("vm: downloading $Url")
    Invoke-WebRequest -UseBasicParsing $Url -OutFile $path
  }
  $path
}

function Install-Git {
  if (Test-Path (Join-Path (Find-GitFolder) 'cmd\git.exe')) { return }

  $release = Invoke-RestMethod 'https://api.github.com/repos/git-for-windows/git/releases/latest'
  $pattern = if ($isArm) { 'PortableGit-*-arm64.7z.exe' } else { 'PortableGit-*-64-bit.7z.exe' }
  $asset = $release.assets | Where-Object { $_.name -like $pattern } | Select-Object -First 1
  $archive = Save-Download $asset.browser_download_url $asset.name
  Invoke-Step $archive @('-y', "-o$PortableGitFolder")
}

function Install-Rust([string]$WasmBindgenVersion, $CargoTools) {
  $rustup = Join-Path $CargoFolder 'rustup.exe'
  if (-not (Test-Path $rustup)) {
    $hostTriple = if ($isArm) { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
    $installer = Save-Download "https://static.rust-lang.org/rustup/dist/$hostTriple/rustup-init.exe" 'rustup-init.exe'
    Invoke-Step $installer @('-y', '--no-modify-path', '--default-host', $hostTriple, '--default-toolchain', 'stable', '--profile', 'minimal')
  }

  Invoke-Step $rustup @('toolchain', 'install', 'stable', '--profile', 'minimal', '--component', 'clippy')
  Invoke-Step $rustup @('toolchain', 'install', 'nightly', '--profile', 'minimal', '--component', 'rustfmt')
  Invoke-Step $rustup @('target', 'add', 'wasm32-unknown-unknown', '--toolchain', 'stable')

  $cargo = Join-Path $CargoFolder 'cargo.exe'
  if (-not (Test-Path (Join-Path $CargoFolder 'cargo-nextest.exe'))) {
    Invoke-Step $cargo @('install', 'cargo-nextest', '--locked')
  }

  $bindgen = Join-Path $CargoFolder 'wasm-bindgen.exe'
  if (-not (Test-Path $bindgen) -or -not ((& $bindgen --version) -match [regex]::Escape($WasmBindgenVersion))) {
    Invoke-Step $cargo @('install', 'wasm-bindgen-cli', '--version', $WasmBindgenVersion, '--locked', '--force')
  }

  # `cargo install` skips a crate already installed at its version.
  foreach ($tool in $CargoTools.PSObject.Properties) {
    Invoke-Step $cargo @('install', '--locked', "$($tool.Name)@$($tool.Value)")
  }
}

function Install-Llvm {
  if (Test-Path (Join-Path $LlvmFolder 'bin\clang.exe')) { return }

  $triple = if ($isArm) { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
  $name = "clang+llvm-$LlvmVersion-$triple"
  $archive = Save-Download "https://github.com/llvm/llvm-project/releases/download/llvmorg-$LlvmVersion/$name.tar.xz" "$name.tar.xz"
  $sevenZip = Save-Download 'https://www.7-zip.org/a/7zr.exe' '7zr.exe'
  $extract = Join-Path $downloads 'llvm'
  if (Test-Path $extract) { Remove-Item -Recurse -Force $extract }
  Invoke-Step $sevenZip @('x', $archive, "-o$extract", '-y')
  Invoke-Step 'tar.exe' @('-xf', (Join-Path $extract "$name.tar"), '-C', $extract)
  Move-Item (Join-Path $extract $name) $LlvmFolder
}

function Install-Node([string]$PnpmVersion) {
  $node = Join-Path $NodeFolder 'node.exe'
  if (-not (Test-Path $node) -or -not ((& $node --version) -like "v$NodeMajor.*")) {
    $arch = if ($isArm) { 'win-arm64' } else { 'win-x64' }
    $listing = Invoke-WebRequest -UseBasicParsing "https://nodejs.org/dist/latest-v$NodeMajor.x/SHASUMS256.txt"
    $name = ($listing.Content -split "`n" | Where-Object { $_ -like "*-$arch.zip" } | Select-Object -First 1).Split(' ')[-1].Trim()
    $archive = Save-Download "https://nodejs.org/dist/latest-v$NodeMajor.x/$name" $name
    $extract = Join-Path $downloads 'node'
    if (Test-Path $extract) { Remove-Item -Recurse -Force $extract }
    Expand-Archive $archive $extract
    if (Test-Path $NodeFolder) { Remove-Item -Recurse -Force $NodeFolder }
    Move-Item (Join-Path $extract ($name -replace '\.zip$', '')) $NodeFolder
  }

  # Corepack's pnpm command picks the version of each project's `packageManager`; the global one matches it.
  $pnpm = Join-Path $NodeFolder 'pnpm.cmd'
  if ((Test-Path $pnpm) -and ((& $pnpm --version | Select-Object -Last 1) -eq $PnpmVersion)) { return }

  $env:COREPACK_ENABLE_DOWNLOAD_PROMPT = '0'
  $corepack = Join-Path $NodeFolder 'corepack.cmd'
  Invoke-Step $corepack @('enable', 'pnpm', '--install-directory', $NodeFolder)
  Invoke-Step $corepack @('install', '--global', "pnpm@$PnpmVersion")
}

# The marker tells this script's installs from others; an SDK installed some other way may lack files.
function Install-Dotnet {
  $dotnet = Join-Path $DotnetFolder 'dotnet.exe'
  $marker = Join-Path $DotnetFolder '.greybel-vm'
  if ((Test-Path $marker) -and (Get-Content -Raw $marker).Trim() -eq $DotnetChannel -and (Test-Path $dotnet)) { return }

  # Build servers of earlier runs hold the SDK's files open.
  Get-Process -Name dotnet -ErrorAction SilentlyContinue | Where-Object { $_.Path -like "$DotnetFolder\*" } | Stop-Process -Force
  Start-Sleep -Seconds 1
  if (Test-Path $DotnetFolder) { Remove-Item -Recurse -Force $DotnetFolder }
  $script = Save-Download 'https://dot.net/v1/dotnet-install.ps1' 'dotnet-install.ps1'
  & $script -Channel $DotnetChannel -InstallDir $DotnetFolder -NoPath *>&1 | ForEach-Object { $log.WriteLine("$_") }
  Set-Content -Path $marker -Value $DotnetChannel
}

try {
  New-Item -ItemType Directory -Force -Path $ToolsFolder, $downloads | Out-Null
  Install-Git
  Install-Llvm
  Install-Node $request.toolchain.pnpm
  Install-Dotnet
  Enter-BuildEnvironment
  Install-Rust $request.toolchain.wasmBindgen $request.toolchain.cargo

  foreach ($tool in @('git', 'clang', 'node', 'pnpm', 'dotnet', 'rustc', 'cargo-nextest', 'wasm-bindgen', 'reman', 'typeport')) {
    $version = if ($tool -eq 'cargo-nextest') { & $tool nextest --version } else { & $tool --version }
    $log.WriteLine("vm: $tool $(@($version)[0])")
  }

  Write-GuestStatus $request 'command' 0
} catch {
  $log.WriteLine("vm: $_")
  Write-GuestStatus $request 'command' 1
  exit 1
} finally {
  $log.Dispose()
}
