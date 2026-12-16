# Builds and runs Kairo with everything its build needs, in any PowerShell
# window: Visual Studio's C++ tools, LLVM and NASM.
#
#   .\kairo.ps1               build and run
#   .\kairo.ps1 -BuildOnly    just build
#
# Each build deletes the old build files it no longer uses, so the target
# folder doesn't grow with every version.
#   .\kairo.ps1 -EmojiLinks   run with emoji always sent as links (to test FakeNitro)
#   . .\kairo.ps1 -SetupOnly  only set up this window's tools (make-installer.ps1 uses it)
#
# If Windows refuses to run scripts, use:
#   powershell -ExecutionPolicy Bypass -File .\kairo.ps1
param([switch]$BuildOnly, [switch]$EmojiLinks, [switch]$SetupOnly)
Set-Location $PSScriptRoot

# Visual Studio's C++ tools and the Windows SDK, unless this window
# already has them (a Developer PowerShell).
if (-not $env:VCINSTALLDIR) {
    $vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
    if (Test-Path $vswhere) {
        $vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
        if ($vs) {
            try {
                Import-Module (Join-Path $vs 'Common7\Tools\Microsoft.VisualStudio.DevShell.dll')
                Enter-VsDevShell -VsInstallPath $vs -SkipAutomaticLocation -DevCmdArguments '-arch=x64 -host_arch=x64' | Out-Null
            } catch {
                Write-Warning "Visual Studio's developer shell reported a problem; carrying on: $_"
            }
        }
    }
    if (-not $env:VCINSTALLDIR) {
        Write-Warning "Couldn't set up Visual Studio's C++ tools. If the build fails to link, install 'Desktop development with C++' from Visual Studio Installer."
    }
}

# LLVM: clang-cl, lld-link (the linker Kairo uses) and libclang.
$llvm = 'C:\Program Files\LLVM\bin'
if (-not (Test-Path "$llvm\lld-link.exe")) {
    Write-Error "LLVM isn't installed at $llvm. Run: winget install --id LLVM.LLVM -e"
    exit 1
}
$env:Path = "$llvm;$env:Path"
$env:LIBCLANG_PATH = $llvm

# NASM, for FFmpeg's and x264's assembly.
$nasm = @(
    "$env:LOCALAPPDATA\bin\NASM\nasm.exe",
    'C:\Program Files\NASM\nasm.exe',
    'C:\Program Files (x86)\NASM\nasm.exe'
) | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $nasm) {
    Write-Error "NASM isn't installed. Run: winget install --id NASM.NASM -e"
    exit 1
}
$env:NASM = $nasm
$env:Path = "$(Split-Path $nasm);$env:Path"

# Builds with Cargo, then deletes what earlier builds left in the profile's
# folder that this build no longer uses: old versions of Kairo's crates and
# of its dependencies, which pile up to tens of GB. Cargo names each built
# piece with a hash and tells which pieces the build used, so only pieces
# no build of this code needs go; at worst a deleted piece is built again.
# Returns Cargo's exit code.
function Invoke-KairoBuild([string]$ProfileDir, [string[]]$CargoArgs) {
    $used = New-Object 'System.Collections.Generic.HashSet[string]'
    $hash = [regex]'-([0-9a-f]{16})(?=[.\\/]|$)'
    cargo build @CargoArgs --message-format json-render-diagnostics | ForEach-Object {
        if (-not $_.StartsWith('{')) { Write-Host $_; return }
        foreach ($m in $hash.Matches($_)) { [void]$used.Add($m.Groups[1].Value) }
    }
    $code = $LASTEXITCODE
    if ($code -ne 0 -or $used.Count -lt 50 -or -not (Test-Path $ProfileDir)) { return $code }
    $freed = 0L
    foreach ($folder in 'deps', 'build', '.fingerprint') {
        $path = Join-Path $ProfileDir $folder
        if (-not (Test-Path $path)) { continue }
        Get-ChildItem -LiteralPath $path -Force | ForEach-Object {
            $m = $hash.Match($_.Name)
            if ($m.Success -and -not $used.Contains($m.Groups[1].Value)) {
                if ($_.PSIsContainer) {
                    $freed += (Get-ChildItem -LiteralPath $_.FullName -Recurse -File -Force -ErrorAction SilentlyContinue |
                        Measure-Object Length -Sum).Sum
                } else {
                    $freed += $_.Length
                }
                Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue
            }
        }
    }
    # Incremental builds' caches a month unused.
    $incremental = Join-Path $ProfileDir 'incremental'
    if (Test-Path $incremental) {
        Get-ChildItem -LiteralPath $incremental -Directory |
            Where-Object { $_.LastWriteTime -lt (Get-Date).AddDays(-30) } |
            ForEach-Object {
                $freed += (Get-ChildItem -LiteralPath $_.FullName -Recurse -File -Force -ErrorAction SilentlyContinue |
                    Measure-Object Length -Sum).Sum
                Remove-Item -LiteralPath $_.FullName -Recurse -Force -ErrorAction SilentlyContinue
            }
    }
    if ($freed -gt 0) {
        Write-Host ("Deleted {0:N1} GB of old build files." -f ($freed / 1GB))
    }
    return $code
}

if ($SetupOnly) { return }

if ($EmojiLinks) { $env:YAPFAST_EMOJI_LINKS = 'always' }

# The dev build keeps the changelog beside its exe, as an install does.
$changelog = Join-Path $PSScriptRoot 'CHANGELOG.txt'
$fast = Join-Path $PSScriptRoot 'target\fast'
New-Item -ItemType Directory -Force -Path $fast | Out-Null
Copy-Item $changelog (Join-Path $fast 'CHANGELOG.txt')

$code = Invoke-KairoBuild $fast @('--locked', '--profile', 'fast')
if ($code -ne 0 -or $BuildOnly) { exit $code }
cargo run --locked --profile fast
exit $LASTEXITCODE
