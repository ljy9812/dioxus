<#
.SYNOPSIS
    Multi-architecture OHOS build-only smoke check.

.DESCRIPTION
    Implements the p8 multiarch flow (design D3):
      - validate prerequisites (SDK sysroot, linkers, rustup targets)
      - build armv7/x86_64 (or aarch64) with `dx build --platform ohos --target`
      - verify the HAP contains libs/<abi>/lib<name>.so with the expected ELF
        e_machine (armv7=40, aarch64=183, x86_64=62)
      - never write or sign with signing material (snapshot is read-only)

.PARAMETER Architectures
    Comma-separated or array of OHOS triples. Default: armv7 and x86_64.

.PARAMETER Release
    Build with --release.

.PARAMETER OutDir
    Output directory. Default: <repo>\artifacts\multiarch.

.PARAMETER Package
    Cargo package to build. Default: example-ohos-runner.

.PARAMETER DxPath
    dx executable. Default: dx.

.PARAMETER SkipBuild
    Skip dx and validate -HapPath instead.

.PARAMETER HapPath
    HAP path(s) used with -SkipBuild (comma-separated or array).

.PARAMETER SelfTest
    Run synthetic positive/negative checks and exit.
#>
[CmdletBinding()]
param(
    [string[]]$Architectures = @("armv7-unknown-linux-ohos", "x86_64-unknown-linux-ohos"),
    [switch]$Release,
    [string]$OutDir,
    [string]$Package = "example-ohos-runner",
    [string]$DxPath = "dx",
    [switch]$SkipBuild,
    [string[]]$HapPath,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
$RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
$WorkspaceRoot = Split-Path $RepoRoot -Parent
$SigningDir = Join-Path (Split-Path $RepoRoot -Parent) "signing"
if (-not $OutDir) {
    $OutDir = Join-Path $RepoRoot "artifacts\multiarch"
}
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Get-AbiForTriple {
    param([Parameter(Mandatory = $true)][string]$Triple)
    switch ($Triple) {
        "aarch64-unknown-linux-ohos" { return "arm64-v8a" }
        "armv7-unknown-linux-ohos" { return "armeabi-v7a" }
        "x86_64-unknown-linux-ohos" { return "x86_64" }
        default { throw "Unsupported OHOS triple: $Triple" }
    }
}

function Get-SysrootTargetForTriple {
    param([Parameter(Mandatory = $true)][string]$Triple)
    switch ($Triple) {
        "aarch64-unknown-linux-ohos" { return "aarch64-linux-ohos" }
        "armv7-unknown-linux-ohos" { return "arm-linux-ohos" }
        "x86_64-unknown-linux-ohos" { return "x86_64-linux-ohos" }
        default { throw "Unsupported OHOS triple: $Triple" }
    }
}

function Get-ElfMachineForTriple {
    param([Parameter(Mandatory = $true)][string]$Triple)
    switch ($Triple) {
        "armv7-unknown-linux-ohos" { return 40 }
        "aarch64-unknown-linux-ohos" { return 183 }
        "x86_64-unknown-linux-ohos" { return 62 }
        default { throw "Unsupported OHOS triple: $Triple" }
    }
}

function Get-SoNameForPackage {
    param([Parameter(Mandatory = $true)][string]$Name)
    return "lib$($Name.Replace('-', '_')).so"
}

function Invoke-OhosWorkspaceEnv {
    param([string]$WorkspaceRoot)
    if (-not $WorkspaceRoot) { return }
    $envScript = Join-Path $WorkspaceRoot "scripts\env.ps1"
    if (Test-Path -LiteralPath $envScript -PathType Leaf) {
        . $envScript
    }
    $abilitySrc = Join-Path $WorkspaceRoot "deps-tauri3\openharmony-ability"
    if ((Test-Path -LiteralPath $abilitySrc -PathType Container) -and -not $env:DIOXUS_OHOS_ABILITY_SRC) {
        $env:DIOXUS_OHOS_ABILITY_SRC = (Resolve-Path -LiteralPath $abilitySrc).Path
    }
}

function Resolve-NativeRootFromEnvValue {
    param([string]$Value)
    if (-not $Value) { return $null }
    $llvmBin = Join-Path (Join-Path $Value "llvm") "bin"
    if (Test-Path -LiteralPath $llvmBin -PathType Container -ErrorAction SilentlyContinue) { return $Value }
    $native = Join-Path $Value "native"
    if (Test-Path -LiteralPath (Join-Path (Join-Path $native "llvm") "bin") -PathType Container -ErrorAction SilentlyContinue) { return $native }
    $defaultNative = Join-Path (Join-Path (Join-Path $Value "default") "openharmony") "native"
    if (Test-Path -LiteralPath (Join-Path (Join-Path $defaultNative "llvm") "bin") -PathType Container -ErrorAction SilentlyContinue) { return $defaultNative }
    return $null
}

function Resolve-OhosNativeRoot {
    foreach ($name in @("OHOS_SDK_NATIVE", "OHOS_NDK_HOME", "OHOS_SDK_HOME", "DEVECO_SDK_HOME")) {
        $value = [System.Environment]::GetEnvironmentVariable($name)
        $resolved = Resolve-NativeRootFromEnvValue -Value $value
        if ($resolved) { return $resolved }
    }
    $localAppData = [System.Environment]::GetEnvironmentVariable("LOCALAPPDATA")
    if ($localAppData) {
        $sdkRoot = Join-Path $localAppData "OpenHarmony\Sdk"
        if (Test-Path -LiteralPath $sdkRoot) {
            foreach ($entry in (Get-ChildItem -LiteralPath $sdkRoot -Directory -ErrorAction SilentlyContinue)) {
                $candidate = Join-Path $entry.FullName "native"
                if (Test-Path -LiteralPath (Join-Path $candidate "llvm\bin")) { return $candidate }
            }
        }
    }
    return $null
}

function Set-ArchCompilerEnv {
    param([string]$NativeRoot)
    if (-not $NativeRoot) { $NativeRoot = Resolve-OhosNativeRoot }
    if (-not $NativeRoot) { return }
    $llvmBin = Join-Path $NativeRoot "llvm\bin"
    $sysrootFlag = (Join-Path $NativeRoot "sysroot") -replace '\\', '/'
    $isWindows = [System.Environment]::OSVersion.Platform -eq [System.PlatformID]::Win32NT
    $ar = Join-Path $llvmBin "llvm-ar.exe"
    foreach ($triple in @("aarch64-unknown-linux-ohos", "armv7-unknown-linux-ohos", "x86_64-unknown-linux-ohos")) {
        $key = $triple.Replace('-', '_')
        if ($isWindows) {
            $clang = Join-Path $llvmBin "clang.exe"
            $clangxx = Join-Path $llvmBin "clang++.exe"
        } else {
            $clang = Join-Path $llvmBin "$triple-clang"
            if (-not (Test-Path -LiteralPath $clang -PathType Leaf)) { $clang = Join-Path $llvmBin "clang" }
            $clangxx = Join-Path $llvmBin "$triple-clang++"
            if (-not (Test-Path -LiteralPath $clangxx -PathType Leaf)) { $clangxx = Join-Path $llvmBin "clang++" }
            if (-not (Test-Path -LiteralPath $ar -PathType Leaf)) { $ar = Join-Path $llvmBin "llvm-ar" }
        }
        $clangTarget = Get-SysrootTargetForTriple -Triple $triple
        $flags = "--target=$clangTarget --sysroot=$sysrootFlag -D__MUSL__"
        if (Test-Path -LiteralPath $clang -PathType Leaf) {
            Set-Item -Path "Env:CC_$key" -Value $clang
            Set-Item -Path "Env:CXX_$key" -Value $clangxx
            Set-Item -Path "Env:CFLAGS_$key" -Value $flags
            Set-Item -Path "Env:CXXFLAGS_$key" -Value $flags
        }
        if (Test-Path -LiteralPath $ar -PathType Leaf) {
            Set-Item -Path "Env:AR_$key" -Value $ar
        }
    }
}

function Test-MultiarchPrereqs {
    param(
        [Parameter(Mandatory = $true)][string[]]$Architectures,
        [string]$NativeRoot,
        [string[]]$InstalledTargets
    )
    $errors = New-Object System.Collections.Generic.List[string]
    if (-not $NativeRoot) {
        $NativeRoot = Resolve-OhosNativeRoot
    }
    if (-not $NativeRoot) {
        $errors.Add("OHOS SDK native root not found; set OHOS_SDK_NATIVE, OHOS_NDK_HOME, OHOS_SDK_HOME, or DEVECO_SDK_HOME")
        return $errors.ToArray()
    }
    if (-not (Test-Path -LiteralPath $NativeRoot)) {
        $errors.Add("OHOS SDK native root does not exist: $NativeRoot")
        return $errors.ToArray()
    }

    if ($null -eq $InstalledTargets) {
        try {
            $InstalledTargets = & rustup target list --installed 2>&1 | ForEach-Object { $_.ToString().Trim() }
            if ($LASTEXITCODE -ne 0) {
                $errors.Add("rustup target list --installed failed (exit $LASTEXITCODE)")
                $InstalledTargets = @()
            }
        } catch {
            $errors.Add("rustup not available: $($_.Exception.Message)")
            $InstalledTargets = @()
        }
    }

    $llvmBin = Join-Path $NativeRoot "llvm\bin"
    $isWindows = [System.Environment]::OSVersion.Platform -eq [System.PlatformID]::Win32NT
    foreach ($triple in $Architectures) {
        $abi = Get-AbiForTriple -Triple $triple
        if ($InstalledTargets -notcontains $triple) {
            $errors.Add("rustup target not installed: $triple")
        }
        $sysrootTarget = Get-SysrootTargetForTriple -Triple $triple
        $sysrootLib = Join-Path $NativeRoot "sysroot\usr\lib\$sysrootTarget"
        if (-not (Test-Path -LiteralPath $sysrootLib -PathType Container)) {
            $errors.Add("SDK sysroot directory missing for ${triple}: $sysrootLib")
        }
        if ($isWindows) {
            foreach ($tool in @("clang.exe", "clang++.exe")) {
                $toolPath = Join-Path $llvmBin $tool
                if (-not (Test-Path -LiteralPath $toolPath -PathType Leaf)) {
                    $errors.Add("SDK compiler missing for ${triple}: $toolPath")
                }
            }
        } else {
            $clang = Join-Path $llvmBin "$triple-clang"
            if (-not (Test-Path -LiteralPath $clang -PathType Leaf) -and -not (Test-Path -LiteralPath (Join-Path $llvmBin "clang") -PathType Leaf)) {
                $errors.Add("SDK compiler missing for ${triple}: $clang (or clang)")
            }
            $clangxx = Join-Path $llvmBin "$triple-clang++"
            if (-not (Test-Path -LiteralPath $clangxx -PathType Leaf) -and -not (Test-Path -LiteralPath (Join-Path $llvmBin "clang++") -PathType Leaf)) {
                $errors.Add("SDK compiler missing for ${triple}: $clangxx (or clang++)")
            }
        }
        $null = $abi
    }
    return $errors.ToArray()
}

function New-SignatureSnapshot {
    param([string]$Path)
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) { return @() }
    $items = Get-ChildItem -LiteralPath $Path -Recurse -File -ErrorAction SilentlyContinue | Sort-Object FullName
    $entries = New-Object System.Collections.Generic.List[string]
    foreach ($item in $items) {
        $rel = $item.FullName.Substring($Path.Length).TrimStart('\', '/')
        $entries.Add("$rel|$($item.Length)|$($item.LastWriteTimeUtc.Ticks)")
    }
    return $entries.ToArray()
}

function Test-SigningMaterialUntouched {
    param(
        [string]$SigningDir,
        [string[]]$Before = @(),
        [string[]]$After = @()
    )
    $errors = New-Object System.Collections.Generic.List[string]
    $beforeList = @($Before)
    $afterList = @($After)
    $dirExists = $SigningDir -and (Test-Path -LiteralPath $SigningDir)
    if (-not $dirExists) {
        if ($beforeList.Count -ne 0 -or $afterList.Count -ne 0) {
            $errors.Add("signing material snapshot changed even though directory is absent: $SigningDir")
        }
        return $errors.ToArray()
    }
    $beforeText = $beforeList -join "`n"
    $afterText = $afterList -join "`n"
    if ($beforeText -ne $afterText) {
        $errors.Add("signing material changed under $SigningDir (read-only directory must not be modified)")
    }
    return $errors.ToArray()
}

function Test-HapAbiEntries {
    param(
        [Parameter(Mandatory = $true)][string]$HapPath,
        [Parameter(Mandatory = $true)][string]$Triple,
        [Parameter(Mandatory = $true)][string]$SoName
    )
    Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue
    Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
    $errors = New-Object System.Collections.Generic.List[string]
    $abi = Get-AbiForTriple -Triple $Triple
    $expectedMachine = Get-ElfMachineForTriple -Triple $Triple
    $entryName = "libs/$abi/$SoName"
    $zip = $null
    try {
        if (-not (Test-Path -LiteralPath $HapPath)) {
            $errors.Add("HAP not found: $HapPath")
            return [pscustomobject]@{ ok = $false; errors = $errors.ToArray(); entry = $entryName; elfMachine = $null }
        }
        $zip = [System.IO.Compression.ZipFile]::OpenRead($HapPath)
        $entry = $zip.GetEntry($entryName)
        if ($null -eq $entry) {
            $names = @($zip.Entries | Where-Object { $_.FullName -match '^libs/' } | ForEach-Object { $_.FullName })
            $errors.Add("HAP missing $entryName (libs entries: $($names -join ', '))")
            return [pscustomobject]@{ ok = $false; errors = $errors.ToArray(); entry = $entryName; elfMachine = $null }
        }
        $foundAbis = @($zip.Entries | ForEach-Object {
            if ($_.FullName -match '^libs/([^/]+)/') { $Matches[1] }
        } | Sort-Object -Unique)
        $unexpectedAbis = @($foundAbis | Where-Object { $_ -ne $abi })
        if ($unexpectedAbis.Count -gt 0) {
            $errors.Add("HAP contains unexpected ABIs: $($unexpectedAbis -join ', ') (expected only $abi)")
        }
        $stream = $entry.Open()
        $buffer = New-Object byte[] 20
        try {
            $read = $stream.Read($buffer, 0, 20)
        } finally {
            $stream.Dispose()
        }
        if ($read -lt 20 -or $buffer[0] -ne 0x7F -or $buffer[1] -ne 0x45 -or $buffer[2] -ne 0x4C -or $buffer[3] -ne 0x46) {
            $errors.Add("$entryName is not an ELF binary (header bytes: $($buffer[0..3] -join ','))")
            return [pscustomobject]@{ ok = $false; errors = $errors.ToArray(); entry = $entryName; elfMachine = $null }
        }
        $machine = [int]$buffer[18] + ([int]$buffer[19] * 256)
        if ($machine -ne $expectedMachine) {
            $errors.Add("$entryName ELF e_machine mismatch: expected $expectedMachine, actual $machine")
        }
        return [pscustomobject]@{ ok = ($errors.Count -eq 0); errors = $errors.ToArray(); entry = $entryName; elfMachine = $machine }
    } finally {
        if ($zip) { $zip.Dispose() }
    }
}

function Find-MultiarchHap {
    param(
        [Parameter(Mandatory = $true)][string]$Package,
        [Parameter(Mandatory = $true)][bool]$Release,
        [string]$Root
    )
    if (-not $Root) { $Root = $RepoRoot }
    $sanitized = $Package.Replace("-", "_")
    $profileDir = if ($Release) { "release" } else { "debug" }
    $dxRoot = Join-Path (Join-Path $Root "target") "dx"
    $searchRoots = @(
        (Join-Path (Join-Path $dxRoot $sanitized) $profileDir),
        (Join-Path $dxRoot $sanitized)
    )
    foreach ($searchRoot in $searchRoots) {
        if (-not (Test-Path -LiteralPath $searchRoot -PathType Container)) { continue }
        $candidates = @(Get-ChildItem -LiteralPath $searchRoot -Recurse -File -Filter "entry-default-*.hap" -ErrorAction SilentlyContinue)
        if ($candidates.Count -eq 0) { continue }
        $unsigned = @($candidates | Where-Object { $_.Name -match "unsigned" -or $_.Name -notmatch "signed" })
        $pool = if ($unsigned.Count -gt 0) { $unsigned } else { $candidates }
        $best = $pool | Sort-Object LastWriteTimeUtc -Descending | Select-Object -First 1
        if ($best) { return $best.FullName }
    }
    return $null
}

function Invoke-ArchBuild {
    param(
        [Parameter(Mandatory = $true)][string]$Triple,
        [string]$Package = "example-ohos-runner",
        [switch]$Release,
        [string]$DxPath = "dx",
        [string]$OutDir,
        [switch]$SkipBuild,
        [string]$HapPath
    )
    if (-not $OutDir) { $OutDir = Join-Path $RepoRoot "artifacts\multiarch" }
    $archOutDir = Join-Path $OutDir $Triple
    $null = New-Item -ItemType Directory -Force -Path $archOutDir
    $soName = Get-SoNameForPackage -Name $Package
    $buildMs = [int64]0
    $hap = $HapPath

    if ($SkipBuild) {
        if (-not $hap) {
            throw "HAP path is required with -SkipBuild for $Triple"
        }
        if (-not (Test-Path -LiteralPath $hap)) {
            throw "HAP not found for ${Triple}: $hap"
        }
        $copyTarget = Join-Path $archOutDir (Split-Path $hap -Leaf)
        $srcFull = [System.IO.Path]::GetFullPath($hap)
        $dstFull = [System.IO.Path]::GetFullPath($copyTarget)
        if ($srcFull -ne $dstFull) {
            Copy-Item -LiteralPath $hap -Destination $copyTarget -Force
            $hap = $copyTarget
        }
    } else {
        # dx writes each build into the shared target/dx/<pkg>/<profile>/ohos
        # project; clear previous native-lib and packaging outputs so each
        # architecture's HAP contains only its own ABI. Do not delete the whole
        # generated project (hvigor caches contain long paths and are reusable).
        $sanitizedPackage = $Package.Replace("-", "_")
        $profileDir = if ($Release) { "release" } else { "debug" }
        $projectDir = Join-Path $RepoRoot "target\dx\$sanitizedPackage\$profileDir\ohos"
        foreach ($relative in @(
                "entry\libs",
                "entry\build\default\intermediates\libs",
                "entry\build\default\intermediates\stripped_native_libs",
                "entry\build\default\outputs\default"
            )) {
            $stale = Join-Path $projectDir $relative
            if (Test-Path -LiteralPath $stale) {
                Remove-Item -LiteralPath $stale -Recurse -Force
            }
        }
        $dxArgs = @("build", "--platform", "ohos", "--target", $Triple, "--package", $Package)
        if ($Release) { $dxArgs += "--release" }
        $dxExe = $DxPath
        if ($dxExe -eq "dx") {
            $localDx = Join-Path $RepoRoot "target\debug\dx.exe"
            if (Test-Path -LiteralPath $localDx) { $dxExe = $localDx }
        }
        $logPath = Join-Path $archOutDir "build.log"
        $errPath = Join-Path $archOutDir "build.err.log"
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $proc = Start-Process -FilePath $dxExe -ArgumentList $dxArgs -WorkingDirectory $RepoRoot -RedirectStandardOutput $logPath -RedirectStandardError $errPath -NoNewWindow -PassThru
        $proc.WaitForExit()
        $code = $proc.ExitCode
        if ($null -eq $code) {
            $okLog = (Test-Path -LiteralPath $logPath) -and [bool](Select-String -Quiet -LiteralPath $logPath -Pattern 'Client build completed successfully')
            $code = if ($okLog) { 0 } else { 1 }
        }
        $sw.Stop()
        $buildMs = [int64]$sw.ElapsedMilliseconds
        if ($code -ne 0) {
            throw "dx build failed for $Triple (exit $code); see $logPath"
        }
        $sourceHap = Find-MultiarchHap -Package $Package -Release ([bool]$Release)
        if (-not $sourceHap -or -not (Test-Path -LiteralPath $sourceHap)) {
            throw "HAP not found for $Triple under target/dx/$($Package.Replace('-', '_'))/"
        }
        $hap = Join-Path $archOutDir (Split-Path $sourceHap -Leaf)
        Copy-Item -LiteralPath $sourceHap -Destination $hap -Force
    }

    $hapBytes = [int64](Get-Item -LiteralPath $hap).Length
    $unsigned = (Split-Path $hap -Leaf) -match "unsigned\.hap$"
    $check = Test-HapAbiEntries -HapPath $hap -Triple $Triple -SoName $soName
    return [pscustomobject]@{
        triple     = $Triple
        abi        = Get-AbiForTriple -Triple $Triple
        hapPath    = [System.IO.Path]::GetFullPath($hap)
        hapBytes   = $hapBytes
        unsigned   = $unsigned
        elfMachine = $check.elfMachine
        soName     = $soName
        buildMs    = $buildMs
        ok         = [bool]$check.ok
        errors     = $check.errors
    }
}

function Write-MultiarchSummary {
    param(
        [Parameter(Mandatory = $true)]$Records,
        [Parameter(Mandatory = $true)][string]$OutDir
    )
    $null = New-Item -ItemType Directory -Force -Path $OutDir
    $jsonPath = Join-Path $OutDir "summary.json"
    $mdPath = Join-Path $OutDir "summary.md"
    $items = @($Records)
    [System.IO.File]::WriteAllText($jsonPath, (ConvertTo-Json -InputObject $items -Depth 6), $Utf8NoBom)

    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("# OHOS multiarch build-only summary")
    $lines.Add("")
    $lines.Add("| triple | abi | unsigned | hap bytes | e_machine | ok |")
    $lines.Add("|---|---|---|---|---|---|")
    foreach ($item in $items) {
        $lines.Add("| $($item.triple) | $($item.abi) | $($item.unsigned) | $($item.hapBytes) | $($item.elfMachine) | $($item.ok) |")
    }
    [System.IO.File]::WriteAllText($mdPath, (($lines -join "`n") + "`n"), $Utf8NoBom)
    return $jsonPath
}

function New-ElfBytes {
    param(
        [Parameter(Mandatory = $true)][int]$Machine,
        [int]$Class = 2
    )
    $bytes = New-Object byte[] 64
    $bytes[0] = 0x7F; $bytes[1] = 0x45; $bytes[2] = 0x4C; $bytes[3] = 0x46
    $bytes[4] = [byte]$Class
    $bytes[5] = 1
    $bytes[18] = [byte]($Machine -band 0xFF)
    $bytes[19] = [byte](($Machine -shr 8) -band 0xFF)
    return ,$bytes
}

function New-SyntheticZip {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][hashtable]$Entries
    )
    Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue
    Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Force }
    $parent = Split-Path $Path -Parent
    if ($parent) { $null = New-Item -ItemType Directory -Force -Path $parent }
    $zip = [System.IO.Compression.ZipFile]::Open($Path, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($name in $Entries.Keys) {
            $entry = $zip.CreateEntry($name)
            $stream = $entry.Open()
            try {
                $data = [byte[]]$Entries[$name]
                $stream.Write($data, 0, $data.Length)
            } finally {
                $stream.Dispose()
            }
        }
    } finally {
        $zip.Dispose()
    }
}

function Invoke-SelfTest {
    $failures = New-Object System.Collections.Generic.List[string]
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("dioxus-ohos-multiarch-selftest-" + [guid]::NewGuid().ToString("N"))
    $null = New-Item -ItemType Directory -Force -Path $temp
    try {
        $triples = @(
            @{ triple = "armv7-unknown-linux-ohos"; abi = "armeabi-v7a"; machine = 40; wrong = 62 },
            @{ triple = "aarch64-unknown-linux-ohos"; abi = "arm64-v8a"; machine = 183; wrong = 62 },
            @{ triple = "x86_64-unknown-linux-ohos"; abi = "x86_64"; machine = 62; wrong = 40 }
        )
        foreach ($case in $triples) {
            $so = "libtest.so"
            $goodHap = Join-Path $temp ("good-" + $case.abi + ".hap")
            $entries = @{}
            $entries["libs/$($case.abi)/$so"] = New-ElfBytes -Machine $case.machine
            New-SyntheticZip -Path $goodHap -Entries $entries
            $res = Test-HapAbiEntries -HapPath $goodHap -Triple $case.triple -SoName $so
            if (-not $res.ok -or $res.elfMachine -ne $case.machine) {
                $failures.Add("positive $($case.triple) failed: $($res.errors -join '; ')")
            }

            $wrongHap = Join-Path $temp ("wrong-" + $case.abi + ".hap")
            $wrongEntries = @{}
            $wrongEntries["libs/$($case.abi)/$so"] = New-ElfBytes -Machine $case.wrong
            New-SyntheticZip -Path $wrongHap -Entries $wrongEntries
            $res = Test-HapAbiEntries -HapPath $wrongHap -Triple $case.triple -SoName $so
            if ($res.ok) {
                $failures.Add("cross negative $($case.triple) with e_machine $($case.wrong) was accepted")
            }
            $msg = $res.errors -join "; "
            if (-not $msg.Contains("expected $($case.machine)") -or -not $msg.Contains("actual $($case.wrong)")) {
                $failures.Add("cross negative $($case.triple) error lacks expected/actual: $msg")
            }
        }

        $missingHap = Join-Path $temp "missing.hap"
        $entries = @{}
        $entries["libs/x86_64/libtest.so"] = New-ElfBytes -Machine 62
        New-SyntheticZip -Path $missingHap -Entries $entries
        $res = Test-HapAbiEntries -HapPath $missingHap -Triple "armv7-unknown-linux-ohos" -SoName "libtest.so"
        if ($res.ok) { $failures.Add("missing ABI entry was accepted") }

        $mixedHap = Join-Path $temp "mixed.hap"
        $mixedEntries = @{}
        $mixedEntries["libs/armeabi-v7a/libtest.so"] = New-ElfBytes -Machine 40
        $mixedEntries["libs/arm64-v8a/libtest.so"] = New-ElfBytes -Machine 183
        New-SyntheticZip -Path $mixedHap -Entries $mixedEntries
        $res = Test-HapAbiEntries -HapPath $mixedHap -Triple "armv7-unknown-linux-ohos" -SoName "libtest.so"
        if ($res.ok) { $failures.Add("HAP with unexpected ABI was accepted") }
        if (-not (($res.errors -join "; ").Contains("unexpected ABIs"))) {
            $failures.Add("mixed ABI error lacks unexpected ABIs detail: $($res.errors -join '; ')")
        }

        $signErrors = @(Test-SigningMaterialUntouched -SigningDir (Join-Path $temp "no-signing") -Before @() -After @())
        if ($signErrors.Count -ne 0) { $failures.Add("absent signing dir reported errors: $($signErrors -join '; ')") }

        $signDir = Join-Path $temp "signing"
        $null = New-Item -ItemType Directory -Force -Path $signDir
        [System.IO.File]::WriteAllText((Join-Path $signDir "material.p12"), "data")
        $before = @(New-SignatureSnapshot -Path $signDir)
        $after = @(New-SignatureSnapshot -Path $signDir)
        $signErrors = @(Test-SigningMaterialUntouched -SigningDir $signDir -Before $before -After $after)
        if ($signErrors.Count -ne 0) { $failures.Add("unchanged signing dir reported errors: $($signErrors -join '; ')") }
        [System.IO.File]::WriteAllText((Join-Path $signDir "material2.p12"), "changed")
        $afterChanged = @(New-SignatureSnapshot -Path $signDir)
        $signErrors = @(Test-SigningMaterialUntouched -SigningDir $signDir -Before $before -After $afterChanged)
        if ($signErrors.Count -eq 0) { $failures.Add("modified signing dir was accepted") }

        $preErrors = @(Test-MultiarchPrereqs -Architectures @("armv7-unknown-linux-ohos") -NativeRoot (Join-Path $temp "missing-sdk") -InstalledTargets @("armv7-unknown-linux-ohos"))
        if ($preErrors.Count -eq 0) { $failures.Add("missing SDK root accepted") }

        $fakeNative = Join-Path $temp "fake-native"
        $llvmBin = Join-Path $fakeNative "llvm\bin"
        $null = New-Item -ItemType Directory -Force -Path $llvmBin
        foreach ($tool in @("clang.exe", "clang++.exe", "clang", "clang++")) {
            [System.IO.File]::WriteAllBytes((Join-Path $llvmBin $tool), @())
        }
        foreach ($t in @("aarch64-unknown-linux-ohos", "armv7-unknown-linux-ohos", "x86_64-unknown-linux-ohos")) {
            $libDir = Join-Path $fakeNative ("sysroot\usr\lib\" + (Get-SysrootTargetForTriple -Triple $t))
            $null = New-Item -ItemType Directory -Force -Path $libDir
        }
        $installed = @("aarch64-unknown-linux-ohos", "armv7-unknown-linux-ohos", "x86_64-unknown-linux-ohos")
        $preErrors = @(Test-MultiarchPrereqs -Architectures $installed -NativeRoot $fakeNative -InstalledTargets $installed)
        if ($preErrors.Count -ne 0) { $failures.Add("complete fake SDK reported errors: $($preErrors -join '; ')") }
        foreach ($binName in @("clang.exe", "clang++.exe", "clang", "clang++")) {
            $path = Join-Path $llvmBin $binName
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -Force }
        }
        $preErrors = @(Test-MultiarchPrereqs -Architectures @("armv7-unknown-linux-ohos") -NativeRoot $fakeNative -InstalledTargets @())
        if ($preErrors.Count -eq 0) { $failures.Add("missing rustup target/compiler accepted") }

        $oldAbilitySrc = [System.Environment]::GetEnvironmentVariable("DIOXUS_OHOS_ABILITY_SRC")
        $oldMarker = [System.Environment]::GetEnvironmentVariable("DIOXUS_OHOS_TEST_ENV_MARKER")
        try {
            $ws = Join-Path $temp "workspace"
            $wsScripts = Join-Path $ws "scripts"
            $null = New-Item -ItemType Directory -Force -Path $wsScripts
            [System.IO.File]::WriteAllText((Join-Path $wsScripts "env.ps1"), '$env:DIOXUS_OHOS_TEST_ENV_MARKER = "loaded"' + "`n")
            $abilityDir = Join-Path $ws "deps-tauri3\openharmony-ability"
            $null = New-Item -ItemType Directory -Force -Path $abilityDir

            [System.Environment]::SetEnvironmentVariable("DIOXUS_OHOS_TEST_ENV_MARKER", $null, "Process")
            [System.Environment]::SetEnvironmentVariable("DIOXUS_OHOS_ABILITY_SRC", $null, "Process")
            Invoke-OhosWorkspaceEnv -WorkspaceRoot $ws
            if ($env:DIOXUS_OHOS_TEST_ENV_MARKER -ne "loaded") {
                $failures.Add("Invoke-OhosWorkspaceEnv did not dot-source scripts/env.ps1")
            }
            $expectedAbility = (Resolve-Path -LiteralPath $abilityDir).Path
            if ($env:DIOXUS_OHOS_ABILITY_SRC -ne $expectedAbility) {
                $failures.Add("Invoke-OhosWorkspaceEnv ability injection expected '$expectedAbility' got '$env:DIOXUS_OHOS_ABILITY_SRC'")
            }

            $env:DIOXUS_OHOS_ABILITY_SRC = "user-provided-ability"
            Invoke-OhosWorkspaceEnv -WorkspaceRoot $ws
            if ($env:DIOXUS_OHOS_ABILITY_SRC -ne "user-provided-ability") {
                $failures.Add("Invoke-OhosWorkspaceEnv overwrote existing ability src: $env:DIOXUS_OHOS_ABILITY_SRC")
            }

            [System.Environment]::SetEnvironmentVariable("DIOXUS_OHOS_TEST_ENV_MARKER", $null, "Process")
            $emptyWs = Join-Path $temp "empty-workspace"
            $null = New-Item -ItemType Directory -Force -Path $emptyWs
            [System.Environment]::SetEnvironmentVariable("DIOXUS_OHOS_ABILITY_SRC", $null, "Process")
            Invoke-OhosWorkspaceEnv -WorkspaceRoot $emptyWs
            if ($env:DIOXUS_OHOS_ABILITY_SRC) {
                $failures.Add("Invoke-OhosWorkspaceEnv injected ability src without ability directory: $env:DIOXUS_OHOS_ABILITY_SRC")
            }
        } finally {
            [System.Environment]::SetEnvironmentVariable("DIOXUS_OHOS_ABILITY_SRC", $oldAbilitySrc, "Process")
            [System.Environment]::SetEnvironmentVariable("DIOXUS_OHOS_TEST_ENV_MARKER", $oldMarker, "Process")
        }

        $envNames = @("OHOS_SDK_NATIVE", "OHOS_NDK_HOME", "OHOS_SDK_HOME", "DEVECO_SDK_HOME")
        $oldEnv = @{}
        foreach ($name in $envNames) {
            $oldEnv[$name] = [System.Environment]::GetEnvironmentVariable($name)
        }
        function Set-OhosEnvForSelfTest {
            param([hashtable]$Values)
            foreach ($name in @("OHOS_SDK_NATIVE", "OHOS_NDK_HOME", "OHOS_SDK_HOME", "DEVECO_SDK_HOME")) {
                $value = $null
                if ($Values.ContainsKey($name)) { $value = $Values[$name] }
                [System.Environment]::SetEnvironmentVariable($name, $value, "Process")
            }
        }
        function Assert-ResolvedNativeRoot {
            param([string]$CaseName, [string]$Expected)
            $actual = Resolve-OhosNativeRoot
            $actualFull = if ($actual) { [System.IO.Path]::GetFullPath($actual) } else { $null }
            $expectedFull = [System.IO.Path]::GetFullPath($Expected)
            if ($actualFull -ne $expectedFull) {
                $failures.Add("Resolve-OhosNativeRoot ${CaseName}: expected '$expectedFull' got '$actualFull'")
            }
        }
        try {
            $normSdk = Join-Path $temp "norm-sdk"
            $normNative = Join-Path $normSdk "native"
            $null = New-Item -ItemType Directory -Force -Path (Join-Path (Join-Path $normNative "llvm") "bin")
            $prioA = Join-Path (Join-Path $temp "prio-a") "native"
            $prioB = Join-Path (Join-Path $temp "prio-b") "native"
            $null = New-Item -ItemType Directory -Force -Path (Join-Path (Join-Path $prioA "llvm") "bin")
            $null = New-Item -ItemType Directory -Force -Path (Join-Path (Join-Path $prioB "llvm") "bin")
            $sdkHome = Join-Path $temp "sdk-home"
            $sdkHomeNative = Join-Path $sdkHome "native"
            $null = New-Item -ItemType Directory -Force -Path (Join-Path (Join-Path $sdkHomeNative "llvm") "bin")
            $devecoHome = Join-Path $temp "deveco-home"
            $devecoNative = Join-Path (Join-Path (Join-Path $devecoHome "default") "openharmony") "native"
            $null = New-Item -ItemType Directory -Force -Path (Join-Path (Join-Path $devecoNative "llvm") "bin")
            $missingPath = Join-Path $temp "definitely-missing"

            Set-OhosEnvForSelfTest @{ OHOS_NDK_HOME = $normNative }
            Assert-ResolvedNativeRoot "native form" $normNative

            Set-OhosEnvForSelfTest @{ OHOS_NDK_HOME = $normSdk }
            Assert-ResolvedNativeRoot "sdk-root form" $normNative

            Set-OhosEnvForSelfTest @{ OHOS_SDK_NATIVE = $prioA; OHOS_NDK_HOME = $prioB }
            Assert-ResolvedNativeRoot "OHOS_SDK_NATIVE priority" $prioA

            Set-OhosEnvForSelfTest @{ OHOS_NDK_HOME = $missingPath; OHOS_SDK_HOME = $sdkHome }
            Assert-ResolvedNativeRoot "OHOS_SDK_HOME fallback" $sdkHomeNative

            Set-OhosEnvForSelfTest @{ OHOS_SDK_HOME = $missingPath; DEVECO_SDK_HOME = $devecoHome }
            Assert-ResolvedNativeRoot "DEVECO_SDK_HOME fallback" $devecoNative
        } finally {
            foreach ($name in $envNames) {
                [System.Environment]::SetEnvironmentVariable($name, $oldEnv[$name], "Process")
            }
        }

        $compilerEnvNames = @()
        foreach ($triple in @("aarch64-unknown-linux-ohos", "armv7-unknown-linux-ohos", "x86_64-unknown-linux-ohos")) {
            $key = $triple.Replace("-", "_")
            foreach ($prefix in @("CC_", "CXX_", "CFLAGS_", "CXXFLAGS_", "AR_")) {
                $compilerEnvNames += "$prefix$key"
            }
        }
        $oldCompilerEnv = @{}
        foreach ($name in $compilerEnvNames) {
            $oldCompilerEnv[$name] = [System.Environment]::GetEnvironmentVariable($name)
        }
        try {
            $flagNative = Join-Path $temp "flag-native"
            $flagBin = Join-Path (Join-Path $flagNative "llvm") "bin"
            $null = New-Item -ItemType Directory -Force -Path $flagBin
            foreach ($tool in @("clang.exe", "clang++.exe", "llvm-ar.exe", "clang", "clang++", "llvm-ar")) {
                [System.IO.File]::WriteAllBytes((Join-Path $flagBin $tool), @())
            }
            Set-ArchCompilerEnv -NativeRoot $flagNative
            $expectedTargets = @{
                "aarch64-unknown-linux-ohos" = "aarch64-linux-ohos"
                "armv7-unknown-linux-ohos" = "arm-linux-ohos"
                "x86_64-unknown-linux-ohos" = "x86_64-linux-ohos"
            }
            foreach ($triple in $expectedTargets.Keys) {
                $key = $triple.Replace("-", "_")
                $expectedTarget = $expectedTargets[$triple]
                foreach ($flagsVar in @("CFLAGS_$key", "CXXFLAGS_$key")) {
                    $flags = [System.Environment]::GetEnvironmentVariable($flagsVar)
                    if (-not $flags -or -not $flags.Contains("--target=$expectedTarget")) {
                        $failures.Add("Set-ArchCompilerEnv $triple $flagsVar expected --target=$expectedTarget got '$flags'")
                    }
                    if ($flags -and $flags.Contains("armv7-linux-ohos")) {
                        $failures.Add("Set-ArchCompilerEnv $triple $flagsVar contains armv7-linux-ohos: '$flags'")
                    }
                    if (-not $flags -or -not $flags.Contains("--sysroot=")) {
                        $failures.Add("Set-ArchCompilerEnv $triple $flagsVar lacks --sysroot: '$flags'")
                    }
                    if (-not $flags -or -not $flags.Contains("-D__MUSL__")) {
                        $failures.Add("Set-ArchCompilerEnv $triple $flagsVar lacks -D__MUSL__: '$flags'")
                    }
                }
            }
        } finally {
            foreach ($name in $compilerEnvNames) {
                [System.Environment]::SetEnvironmentVariable($name, $oldCompilerEnv[$name], "Process")
            }
        }

        $hapRoot = Join-Path $temp "hap-root"
        $writeHap = {
            param([string]$Path, [int]$MinutesAgo)
            $parent = Split-Path $Path -Parent
            if ($parent) { $null = New-Item -ItemType Directory -Force -Path $parent }
            [System.IO.File]::WriteAllText($Path, "hap")
            [System.IO.File]::SetLastWriteTimeUtc($Path, [datetime]::UtcNow.AddMinutes(-$MinutesAgo))
        }
        function Assert-FoundHap {
            param([string]$CaseName, [string]$Expected, [string]$Actual)
            if (-not $Actual -or ([System.IO.Path]::GetFullPath($Actual) -ne [System.IO.Path]::GetFullPath($Expected))) {
                $failures.Add("Find-MultiarchHap ${CaseName}: expected '$Expected' got '$Actual'")
            }
        }
        $stdDir = Join-Path $hapRoot "target\dx\example_ohos_runner\debug\ohos\entry\build\default\outputs\default"
        $unsignedOld = Join-Path $stdDir "entry-default-unsigned.hap"
        $signedNew = Join-Path $stdDir "entry-default-signed.hap"
        & $writeHap $unsignedOld 10
        & $writeHap $signedNew 1
        Assert-FoundHap "unsigned priority" $unsignedOld (Find-MultiarchHap -Package "example-ohos-runner" -Release $false -Root $hapRoot)

        $unsignedNew = Join-Path $stdDir "entry-default-unsigned-2.hap"
        & $writeHap $unsignedNew 2
        Assert-FoundHap "latest unsigned" $unsignedNew (Find-MultiarchHap -Package "example-ohos-runner" -Release $false -Root $hapRoot)

        $releaseDir = Join-Path $hapRoot "target\dx\example_ohos_runner\release\ohos\entry\build\default\outputs\default"
        $releaseUnsigned = Join-Path $releaseDir "entry-default-unsigned.hap"
        & $writeHap $releaseUnsigned 5
        Assert-FoundHap "debug profile" $unsignedNew (Find-MultiarchHap -Package "example-ohos-runner" -Release $false -Root $hapRoot)
        Assert-FoundHap "release profile" $releaseUnsigned (Find-MultiarchHap -Package "example-ohos-runner" -Release $true -Root $hapRoot)

        $signedRoot = Join-Path $temp "signed-root"
        $signedDir = Join-Path $signedRoot "target\dx\example_ohos_runner\release\ohos\entry\build\default\outputs\default"
        $signedOld = Join-Path $signedDir "entry-default-signed-old.hap"
        $signedLatest = Join-Path $signedDir "entry-default-signed-new.hap"
        & $writeHap $signedOld 20
        & $writeHap $signedLatest 3
        Assert-FoundHap "latest signed" $signedLatest (Find-MultiarchHap -Package "example-ohos-runner" -Release $true -Root $signedRoot)

        $altRoot = Join-Path $temp "alt-root"
        $altHap = Join-Path $altRoot "target\dx\example_ohos_runner\other-layout\entry-default-unsigned.hap"
        & $writeHap $altHap 4
        Assert-FoundHap "alternative layout" $altHap (Find-MultiarchHap -Package "example-ohos-runner" -Release $false -Root $altRoot)

        $emptyRoot = Join-Path $temp "empty-hap-root"
        $null = New-Item -ItemType Directory -Force -Path $emptyRoot
        $missing = Find-MultiarchHap -Package "example-ohos-runner" -Release $false -Root $emptyRoot
        if ($null -ne $missing) {
            $failures.Add("Find-MultiarchHap empty root expected null got '$missing'")
        }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($failures.Count -gt 0) {
        foreach ($f in $failures) { Write-Host "SELFTEST FAIL: $f" -ForegroundColor Red }
        return $false
    }
    Write-Host "SelfTest passed: build-multiarch" -ForegroundColor Green
    return $true
}

if ($SelfTest) {
    if (Invoke-SelfTest) { exit 0 } else { exit 1 }
}

try {
    $archList = @()
    foreach ($entry in $Architectures) {
        foreach ($part in ($entry -split ',')) {
            $trimmed = $part.Trim()
            if ($trimmed) { $archList += $trimmed }
        }
    }
    if ($archList.Count -eq 0) {
        throw "No architectures specified"
    }

    Invoke-OhosWorkspaceEnv -WorkspaceRoot $WorkspaceRoot
    $prereqErrors = @(Test-MultiarchPrereqs -Architectures $archList)
    if (-not $SkipBuild -and $prereqErrors.Count -gt 0) {
        foreach ($err in $prereqErrors) { Write-Host "PREREQ: $err" -ForegroundColor Red }
        exit 1
    }
    if (-not $SkipBuild) {
        Set-ArchCompilerEnv
    }

    $hapList = @()
    foreach ($entry in $HapPath) {
        foreach ($part in ($entry -split ',')) {
            $trimmed = $part.Trim()
            if ($trimmed) { $hapList += $trimmed }
        }
    }

    $snapshotBefore = New-SignatureSnapshot -Path $SigningDir
    $records = @()
    $failed = $false
    for ($i = 0; $i -lt $archList.Count; $i++) {
        $triple = $archList[$i]
        $hapForArch = $null
        if ($SkipBuild) {
            if ($hapList.Count -eq 1) { $hapForArch = $hapList[0] }
            elseif ($i -lt $hapList.Count) { $hapForArch = $hapList[$i] }
            else { throw "-HapPath count does not match -Architectures for $triple" }
        }
        try {
            $record = Invoke-ArchBuild -Triple $triple -Package $Package -Release:$Release -DxPath $DxPath -OutDir $OutDir -SkipBuild:$SkipBuild -HapPath $hapForArch
        } catch {
            $record = [pscustomobject]@{
                triple     = $triple
                abi        = Get-AbiForTriple -Triple $triple
                hapPath    = $null
                hapBytes   = 0
                unsigned   = $false
                elfMachine = $null
                soName     = Get-SoNameForPackage -Name $Package
                buildMs    = 0
                ok         = $false
                errors     = @($_.Exception.Message)
            }
        }
        $records += $record
        if (-not $record.ok) {
            $failed = $true
            foreach ($err in @($record.errors)) { Write-Host "FAIL ${triple}: $err" -ForegroundColor Red }
        } else {
            Write-Host "PASS ${triple}: $($record.hapPath) ($($record.abi), e_machine=$($record.elfMachine))" -ForegroundColor Green
        }
    }
    $snapshotAfter = New-SignatureSnapshot -Path $SigningDir
    $signErrors = @(Test-SigningMaterialUntouched -SigningDir $SigningDir -Before $snapshotBefore -After $snapshotAfter)
    if ($signErrors.Count -gt 0) {
        $failed = $true
        foreach ($err in $signErrors) { Write-Host "FAIL signing: $err" -ForegroundColor Red }
    }

    $summaryPath = Write-MultiarchSummary -Records $records -OutDir $OutDir
    Write-Host "Summary: $summaryPath"
    if ($failed) { exit 1 }
    exit 0
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message) -ForegroundColor Red
    Write-Host ("AT: " + $_.ScriptStackTrace) -ForegroundColor DarkGray
    exit 1
}
