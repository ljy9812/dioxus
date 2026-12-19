<#
.SYNOPSIS
    Measure OHOS release-profile variants and write size summaries.

.DESCRIPTION
    Implements the p8 size measurement flow (design D1):
      - validate the ohos-release / ohos-release-fat / ohos-release-abort
        profiles in the root Cargo.toml
      - build (or accept -SkipBuild -HapPath) a variant and measure HAP bytes,
        libs/<abi>/*.so compressed/uncompressed bytes, the largest cdylib and
        the build time
      - write <OutDir>\size-summary.json, size-table.json and size-table.md

.PARAMETER Variant
    debug | release | fat | abort. Default: release.

.PARAMETER Package
    Cargo package to build. Default: example-ohos-runner.

.PARAMETER DxPath
    dx executable. Default: dx.

.PARAMETER OutDir
    Output directory. Default: <repo>\artifacts\size.

.PARAMETER SkipBuild
    Do not invoke dx; measure -HapPath instead.

.PARAMETER HapPath
    HAP path used with -SkipBuild.

.PARAMETER SelfTest
    Run synthetic positive/negative checks and exit.

.EXAMPLE
    .\scripts\ohos\measure-size.ps1 -SelfTest

.EXAMPLE
    .\scripts\ohos\measure-size.ps1 -Variant release
#>
[CmdletBinding()]
param(
    [ValidateSet("debug", "release", "fat", "abort")]
    [string]$Variant = "release",
    [string]$Package = "example-ohos-runner",
    [string]$DxPath = "dx",
    [string]$OutDir,
    [switch]$SkipBuild,
    [string]$HapPath,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
$RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
if (-not $OutDir) {
    $OutDir = Join-Path $RepoRoot "artifacts\size"
}
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Get-ProfileBlock {
    param(
        [Parameter(Mandatory = $true)][string]$Text,
        [Parameter(Mandatory = $true)][string]$Name
    )
    $escaped = [regex]::Escape($Name)
    $pattern = "(?ms)^\s*\[profile\.$escaped\]\s*\r?\n(.*?)(?=^\s*\[|\z)"
    $m = [regex]::Match($Text, $pattern)
    if (-not $m.Success) { return $null }
    $map = @{}
    foreach ($line in ($m.Groups[1].Value -split "\r?\n")) {
        $trim = $line.Trim()
        if (-not $trim -or $trim.StartsWith("#")) { continue }
        $kv = [regex]::Match($trim, '^([A-Za-z0-9_-]+)\s*=\s*(.*)$')
        if (-not $kv.Success) { continue }
        $value = $kv.Groups[2].Value
        $value = [regex]::Replace($value, '\s+#.*$', '')
        $value = $value.Trim().Trim('"').Trim("'")
        $map[$kv.Groups[1].Value] = $value
    }
    return $map
}

function Test-ReleaseProfileSettings {
    param(
        [string]$CargoTomlPath
    )
    if (-not $CargoTomlPath) {
        $CargoTomlPath = Join-Path $RepoRoot "Cargo.toml"
    }
    $errors = New-Object System.Collections.Generic.List[string]
    if (-not (Test-Path -LiteralPath $CargoTomlPath)) {
        $errors.Add("Cargo.toml not found: $CargoTomlPath")
        return $errors.ToArray()
    }
    $text = [System.IO.File]::ReadAllText($CargoTomlPath)

    $release = Get-ProfileBlock -Text $text -Name "ohos-release"
    if ($null -eq $release) {
        $errors.Add("missing [profile.ohos-release]")
    } else {
        if ($release["inherits"] -ne "release") { $errors.Add("ohos-release.inherits must be release") }
        if ($release["incremental"] -ne "false") { $errors.Add("ohos-release.incremental must be false") }
        if ($release["lto"] -ne "thin") { $errors.Add("ohos-release.lto must be thin") }
        if ($release["codegen-units"] -ne "1") { $errors.Add("ohos-release.codegen-units must be 1") }
        if ($release["strip"] -ne "symbols") { $errors.Add("ohos-release.strip must be symbols") }
        if ($release.ContainsKey("panic")) { $errors.Add("ohos-release must not set panic") }
    }

    $fat = Get-ProfileBlock -Text $text -Name "ohos-release-fat"
    if ($null -eq $fat) {
        $errors.Add("missing [profile.ohos-release-fat]")
    } else {
        if ($fat["inherits"] -ne "ohos-release") { $errors.Add("ohos-release-fat.inherits must be ohos-release") }
        if ($fat["lto"] -ne "true") { $errors.Add("ohos-release-fat.lto must be true") }
    }

    $abort = Get-ProfileBlock -Text $text -Name "ohos-release-abort"
    if ($null -eq $abort) {
        $errors.Add("missing [profile.ohos-release-abort]")
    } else {
        if ($abort["inherits"] -ne "ohos-release") { $errors.Add("ohos-release-abort.inherits must be ohos-release") }
        if ($abort["panic"] -ne "abort") { $errors.Add("ohos-release-abort.panic must be abort") }
    }

    return $errors.ToArray()
}

function Measure-HapEntries {
    param(
        [Parameter(Mandatory = $true)][string]$HapPath
    )
    Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue; Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
    $zip = [System.IO.Compression.ZipFile]::OpenRead($HapPath)
    try {
        $libs = New-Object System.Collections.Generic.List[object]
        foreach ($entry in $zip.Entries) {
            if ($entry.FullName -notmatch '^libs/[^/]+/[^/]+\.so$') { continue }
            $parts = $entry.FullName -split '/'
            $libs.Add([pscustomobject]@{
                abi               = $parts[1]
                name              = $parts[2]
                uncompressedBytes = [int64]$entry.Length
                compressedBytes   = [int64]$entry.CompressedLength
            })
        }
        $cdylibBytes = [int64]0
        $totalLibBytes = [int64]0
        foreach ($lib in $libs) {
            if ($lib.uncompressedBytes -gt $cdylibBytes) { $cdylibBytes = [int64]$lib.uncompressedBytes }
            $totalLibBytes += [int64]$lib.uncompressedBytes
        }
        return [pscustomobject]@{
            libs          = $libs.ToArray()
            cdylibBytes   = $cdylibBytes
            totalLibBytes = $totalLibBytes
            entryCount    = $zip.Entries.Count
        }
    } finally {
        $zip.Dispose()
    }
}

function Write-SizeSummary {
    param(
        [Parameter(Mandatory = $true)]$Summary,
        [Parameter(Mandatory = $true)][string]$OutDir
    )
    $null = New-Item -ItemType Directory -Force -Path $OutDir
    $summaryPath = Join-Path $OutDir "size-summary.json"
    $tableJsonPath = Join-Path $OutDir "size-table.json"
    $tableMdPath = Join-Path $OutDir "size-table.md"

    [System.IO.File]::WriteAllText($summaryPath, ($Summary | ConvertTo-Json -Depth 6), $Utf8NoBom)

    $rows = [ordered]@{}
    if (Test-Path -LiteralPath $tableJsonPath) {
        try {
            $existing = Get-Content -Raw -LiteralPath $tableJsonPath | ConvertFrom-Json
            foreach ($prop in $existing.PSObject.Properties) {
                $rows[$prop.Name] = $prop.Value
            }
        } catch {
            $rows = [ordered]@{}
        }
    }
    $rows[[string]$Summary.variant] = [pscustomobject]@{
        variant     = [string]$Summary.variant
        hapBytes    = [int64]$Summary.hapBytes
        cdylibBytes = [int64]$Summary.cdylibBytes
        buildMs     = [int64]$Summary.buildMs
    }
    [System.IO.File]::WriteAllText($tableJsonPath, ($rows | ConvertTo-Json -Depth 6), $Utf8NoBom)

    $lines = New-Object System.Collections.Generic.List[string]
    $lines.Add("# OHOS release size table")
    $lines.Add("")
    $lines.Add("| Variant | HAP bytes | cdylib bytes | Build ms |")
    $lines.Add("|---|---|---|---|")
    foreach ($name in @("debug", "release", "fat", "abort")) {
        if ($rows.Contains($name)) {
            $row = $rows[$name]
            $lines.Add("| $name | $($row.hapBytes) | $($row.cdylibBytes) | $($row.buildMs) |")
        } else {
            $lines.Add("| $name | - | - | - |")
        }
    }
    $lines.Add("")
    $lines.Add("Reference baseline (roadmap record, re-measure locally): debug HAP 33.5 MB / cdylib 67.7 MiB.")
    [System.IO.File]::WriteAllText($tableMdPath, (($lines -join "`n") + "`n"), $Utf8NoBom)
}

function Find-SizeHap {
    param(
        [Parameter(Mandatory = $true)][string]$Package,
        [Parameter(Mandatory = $true)][string]$Variant
    )
    $sanitized = $Package.Replace("-", "_")
    $profileDir = "release"
    if ($Variant -eq "debug") { $profileDir = "debug" }
    $outputDir = Join-Path (Join-Path (Join-Path (Join-Path (Join-Path (Join-Path $RepoRoot "target") "dx") $sanitized) $profileDir) "ohos") "entry\build\default\outputs\default"
    foreach ($candidate in @("entry-default-signed.hap", "entry-default-unsigned.hap")) {
        $path = Join-Path $outputDir $candidate
        if (Test-Path -LiteralPath $path) { return $path }
    }
    return $null
}

function Invoke-SizeMeasurement {
    param(
        [string]$Variant = "release",
        [string]$Package = "example-ohos-runner",
        [string]$DxPath = "dx",
        [string]$OutDir,
        [switch]$SkipBuild,
        [string]$HapPath
    )
    if (-not $OutDir) { $OutDir = Join-Path $RepoRoot "artifacts\size" }
    $null = New-Item -ItemType Directory -Force -Path $OutDir

    $buildMs = [int64]0
    $hap = $HapPath
    if ($SkipBuild) {
        if (-not $hap) {
            throw "HAP path is required with -SkipBuild"
        }
        if (-not (Test-Path -LiteralPath $hap)) {
            throw "HAP not found: $hap"
        }
    } else {
        $dxArgs = @("build", "--platform", "ohos", "--package", $Package)
        switch ($Variant) {
            "debug" { }
            "release" { $dxArgs += "--release" }
            "fat" { $dxArgs += @("--profile", "ohos-release-fat") }
            "abort" { $dxArgs += @("--profile", "ohos-release-abort") }
            default { throw "Unsupported variant: $Variant" }
        }
        $logPath = Join-Path $OutDir ("build-" + $Variant + ".log")
        $errPath = Join-Path $OutDir ("build-" + $Variant + ".err.log")
        $dxExe = $DxPath
        if ($dxExe -eq "dx") {
            $localDx = Join-Path $RepoRoot "target\debug\dx.exe"
            if (Test-Path -LiteralPath $localDx) { $dxExe = $localDx }
        }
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
            throw "dx build failed for variant $Variant (exit $code); see $logPath"
        }
        $hap = Find-SizeHap -Package $Package -Variant $Variant
        if (-not $hap -or -not (Test-Path -LiteralPath $hap)) {
            throw "HAP not found for package $Package variant $Variant under target/dx/$($Package.Replace('-', '_'))/"
        }
    }

    $hapBytes = [int64](Get-Item -LiteralPath $hap).Length
    $entries = Measure-HapEntries -HapPath $hap
    $summary = [pscustomobject]@{
        variant       = $Variant
        package       = $Package
        hap           = [System.IO.Path]::GetFullPath($hap)
        hapBytes      = $hapBytes
        buildMs       = $buildMs
        libs          = $entries.libs
        cdylibBytes   = $entries.cdylibBytes
        totalLibBytes = $entries.totalLibBytes
    }
    Write-SizeSummary -Summary $summary -OutDir $OutDir
    return $summary
}

function New-SyntheticHap {
    param(
        [Parameter(Mandatory = $true)][string]$Path,
        [Parameter(Mandatory = $true)][string]$EntryName,
        [Parameter(Mandatory = $true)][int]$EntryBytes
    )
    Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue; Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
    if (Test-Path -LiteralPath $Path) { Remove-Item -LiteralPath $Path -Force }
    $parent = Split-Path $Path -Parent
    if ($parent) { $null = New-Item -ItemType Directory -Force -Path $parent }
    $zip = [System.IO.Compression.ZipFile]::Open($Path, [System.IO.Compression.ZipArchiveMode]::Create)
    try {
        $entry = $zip.CreateEntry($EntryName)
        $stream = $entry.Open()
        try {
            $buffer = New-Object byte[] $EntryBytes
            $stream.Write($buffer, 0, $buffer.Length)
        } finally {
            $stream.Dispose()
        }
    } finally {
        $zip.Dispose()
    }
}

function Invoke-SelfTest {
    $failures = New-Object System.Collections.Generic.List[string]
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("dioxus-ohos-size-selftest-" + [guid]::NewGuid().ToString("N"))
    $null = New-Item -ItemType Directory -Force -Path $temp
    try {
        $goodToml = Join-Path $temp "good.toml"
        $goodText = @'
[profile.ohos-release]
inherits = "release"
incremental = false
lto = "thin"
codegen-units = 1
strip = "symbols"

[profile.ohos-release-fat]
inherits = "ohos-release"
lto = true

[profile.ohos-release-abort]
inherits = "ohos-release"
panic = "abort"
'@
        [System.IO.File]::WriteAllText($goodToml, $goodText, $Utf8NoBom)
        $goodErrors = @(Test-ReleaseProfileSettings -CargoTomlPath $goodToml)
        if ($goodErrors.Count -ne 0) {
            $failures.Add("good profile settings reported errors: $($goodErrors -join '; ')")
        }

        $badToml = Join-Path $temp "bad.toml"
        $badText = @'
[profile.ohos-release]
inherits = "release"
incremental = true
lto = "thin"
codegen-units = 1
strip = "symbols"
panic = "abort"
'@
        [System.IO.File]::WriteAllText($badToml, $badText, $Utf8NoBom)
        $badErrors = @(Test-ReleaseProfileSettings -CargoTomlPath $badToml)
        if ($badErrors.Count -eq 0) {
            $failures.Add("bad profile settings were accepted")
        }
        if (-not ($badErrors -join '; ').Contains("incremental")) {
            $failures.Add("bad profile settings did not flag incremental")
        }
        if (-not ($badErrors -join '; ').Contains("panic")) {
            $failures.Add("bad profile settings did not flag panic")
        }

        $hap = Join-Path $temp "synthetic.hap"
        New-SyntheticHap -Path $hap -EntryName "libs/arm64-v8a/libx.so" -EntryBytes 100
        $measured = Measure-HapEntries -HapPath $hap
        if ($measured.cdylibBytes -ne 100) {
            $failures.Add("cdylibBytes expected 100 got $($measured.cdylibBytes)")
        }
        if ($measured.libs.Count -ne 1 -or $measured.libs[0].uncompressedBytes -ne 100) {
            $failures.Add("libs[0].uncompressedBytes expected 100")
        }
        if ($measured.libs[0].name -ne "libx.so") {
            $failures.Add("libs[0].name expected libx.so got $($measured.libs[0].name)")
        }

        $missing = Join-Path $temp "missing.hap"
        $missingThrew = $false
        try {
            $null = Invoke-SizeMeasurement -Variant release -Package example-ohos-runner -OutDir (Join-Path $temp "out") -SkipBuild -HapPath $missing
        } catch {
            $missingThrew = $true
            if (-not $_.Exception.Message.Contains($missing)) {
                $failures.Add("missing HAP error did not include path: $($_.Exception.Message)")
            }
        }
        if (-not $missingThrew) {
            $failures.Add("missing HAP did not fail")
        }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($failures.Count -gt 0) {
        foreach ($f in $failures) { Write-Host "SELFTEST FAIL: $f" -ForegroundColor Red }
        return $false
    }
    Write-Host "SelfTest passed: measure-size" -ForegroundColor Green
    return $true
}

if ($SelfTest) {
    if (Invoke-SelfTest) { exit 0 } else { exit 1 }
}

try {
    $profileErrors = @(Test-ReleaseProfileSettings)
    if ($profileErrors.Count -gt 0) {
        Write-Host ("Profile settings invalid: " + ($profileErrors -join "; ")) -ForegroundColor Red
        exit 1
    }
    $summary = Invoke-SizeMeasurement -Variant $Variant -Package $Package -DxPath $DxPath -OutDir $OutDir -SkipBuild:$SkipBuild -HapPath $HapPath
    Write-Host ("{0}: HAP {1} bytes, cdylib {2} bytes, build {3} ms -> {4}" -f $summary.variant, $summary.hapBytes, $summary.cdylibBytes, $summary.buildMs, $summary.hap)
    exit 0
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message) -ForegroundColor Red
    exit 1
}
