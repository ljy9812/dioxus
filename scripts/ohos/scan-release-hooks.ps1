<#
.SYNOPSIS
    Scan release artifacts and the static feature tree for autotest/OpenSSL hooks.

.DESCRIPTION
    Implements the p8 release hook scan (design D5):
      - static: `cargo tree -p <Package> --features mobile --target <Target>
        -e features` must not resolve dioxus/dioxus-desktop `autotest`
      - artifacts: every `libs/*/*.so` in HAP(s) and optional -Binary files
        must not contain autotest hook strings or libssl.so/libcrypto.so

.PARAMETER StaticOnly
    Only run the static feature-tree check.

.PARAMETER Hap
    HAP path(s) to scan.

.PARAMETER Binary
    Extra .so/binary path(s) to scan.

.PARAMETER Target
    OHOS target triple. Default: aarch64-unknown-linux-ohos.

.PARAMETER Package
    Cargo package for the feature tree. Default: example-ohos-runner.

.PARAMETER Features
    Cargo features passed to the static feature tree query. Default: mobile.

.PARAMETER OutDir
    Output directory. Default: <repo>\artifacts\hook-scan.

.PARAMETER SelfTest
    Run synthetic positive/negative checks and exit.
#>
[CmdletBinding()]
param(
    [switch]$StaticOnly,
    [string[]]$Hap,
    [string[]]$Binary,
    [string]$Target = "aarch64-unknown-linux-ohos",
    [string]$Package = "example-ohos-runner",
    [string[]]$Features = @("mobile"),
    [string]$OutDir,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
$RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
if (-not $OutDir) {
    $OutDir = Join-Path $RepoRoot "artifacts\hook-scan"
}
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

$ForbiddenTokens = @(
    "simulate_menu_click",
    "query_menu_items",
    "query_statusbar_items",
    "simulate_click_error",
    "DIOXUS_AUTOTEST",
    "libssl.so",
    "libcrypto.so"
)
$ForbiddenFeatureLines = @(
    'dioxus feature "autotest"',
    'dioxus-desktop feature "autotest"'
)
$ForbiddenLibraryNames = @("libssl.so", "libcrypto.so")

function Find-ForbiddenStrings {
    param(
        [byte[]]$Bytes = @(),
        [string]$Text = "",
        [string[]]$Tokens = $ForbiddenTokens
    )
    $hits = New-Object System.Collections.Generic.List[object]
    $haystack = $Text
    if ($Bytes -and $Bytes.Length -gt 0) {
        $haystack = [System.Text.Encoding]::ASCII.GetString($Bytes)
    }
    if (-not $haystack) {
        return $hits.ToArray()
    }
    foreach ($token in $Tokens) {
        $offset = $haystack.IndexOf($token, [System.StringComparison]::Ordinal)
        if ($offset -ge 0) {
            $hits.Add([pscustomobject]@{ token = $token; offset = $offset })
        }
    }
    return $hits.ToArray()
}

function Get-RunnerResolvedFeatures {
    param(
        [string]$Package = "example-ohos-runner",
        [string]$Target = "aarch64-unknown-linux-ohos",
        [string]$WorkspaceRoot,
        [string[]]$Features = @("mobile"),
        [scriptblock]$CargoRunner,
        [string[]]$TreeLines
    )
    $lines = $TreeLines
    if ($null -eq $lines) {
        if (-not $WorkspaceRoot) {
            $WorkspaceRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
        }
        $treeArgs = @("tree", "-p", $Package, "--features", ($Features -join ","), "--target", $Target, "-e", "features")
        if (-not $CargoRunner) {
            $CargoRunner = { param([string[]]$cargoArgs) & cargo @cargoArgs }
        }
        Push-Location $WorkspaceRoot
        try {
            $global:LASTEXITCODE = 0
            $lines = & $CargoRunner $treeArgs 2>&1 | ForEach-Object { $_.ToString() }
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
        }
        if ($code -ne 0) {
            $message = "cargo tree failed (exit $code): $($lines -join "`n")"
            return [pscustomobject]@{
                ok           = $false
                featuresClean = $false
                errors       = @($message)
            }
        }
    }

    $errors = New-Object System.Collections.Generic.List[string]
    $text = ($lines -join "`n")
    foreach ($forbidden in $ForbiddenFeatureLines) {
        if ($text.Contains($forbidden)) {
            $errors.Add("forbidden resolved feature present: $forbidden")
        }
    }
    return [pscustomobject]@{
        ok            = ($errors.Count -eq 0)
        featuresClean = ($errors.Count -eq 0)
        errors        = $errors.ToArray()
    }
}

function Test-ReleaseArtifacts {
    param(
        [string[]]$Hap = @(),
        [string[]]$Binary = @(),
        [string[]]$Tokens = $ForbiddenTokens
    )
    Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue
    Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
    $hits = New-Object System.Collections.Generic.List[object]
    $errors = New-Object System.Collections.Generic.List[string]
    $checked = New-Object System.Collections.Generic.List[string]

    $hapList = @($Hap | Where-Object { $_ })
    $binaryList = @($Binary | Where-Object { $_ })
    if ($hapList.Count -eq 0 -and $binaryList.Count -eq 0) {
        $errors.Add("no release artifacts supplied (pass -Hap or -Binary)")
        return [pscustomobject]@{ ok = $false; hits = $hits.ToArray(); errors = $errors.ToArray(); checkedArtifacts = $checked.ToArray() }
    }

    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("dioxus-ohos-hookscan-" + [guid]::NewGuid().ToString("N"))
    $null = New-Item -ItemType Directory -Force -Path $temp
    try {
        foreach ($hapPath in $hapList) {
            if (-not (Test-Path -LiteralPath $hapPath)) {
                $errors.Add("HAP not found: $hapPath")
                continue
            }
            $checked.Add([System.IO.Path]::GetFullPath($hapPath))
            $zip = $null
            try {
                $zip = [System.IO.Compression.ZipFile]::OpenRead($hapPath)
                $libEntries = New-Object System.Collections.Generic.List[object]
                foreach ($entry in $zip.Entries) {
                    if ($entry.FullName -match '^libs/.*\.so$') {
                        $libEntries.Add($entry)
                    }
                    foreach ($libName in $ForbiddenLibraryNames) {
                        if ($entry.FullName -match "(^|/)$([regex]::Escape($libName))$") {
                            $hits.Add([pscustomobject]@{
                                token  = $libName
                                file   = [System.IO.Path]::GetFullPath($hapPath)
                                offset = $entry.FullName
                            })
                        }
                    }
                }
                if ($libEntries.Count -eq 0) {
                    $errors.Add("HAP contains no libs/*.so entries: $hapPath")
                    continue
                }
                foreach ($entry in $libEntries) {
                    if (-not $entry.FullName.EndsWith(".so")) { continue }
                    $safeName = ($entry.FullName -replace '[\\/:*?"<>|]', '_')
                    $extracted = Join-Path $temp $safeName
                    [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $extracted, $true)
                    $checked.Add("$([System.IO.Path]::GetFullPath($hapPath)):$($entry.FullName)")
                    $bytes = [System.IO.File]::ReadAllBytes($extracted)
                    foreach ($hit in @(Find-ForbiddenStrings -Bytes $bytes -Tokens $Tokens)) {
                        $hits.Add([pscustomobject]@{ token = $hit.token; file = [System.IO.Path]::GetFullPath($hapPath); offset = "$($entry.FullName)@$($hit.offset)" })
                    }
                    Remove-Item -LiteralPath $extracted -Force -ErrorAction SilentlyContinue
                }
            } finally {
                if ($zip) { $zip.Dispose() }
            }
        }

        foreach ($binaryPath in $binaryList) {
            if (-not (Test-Path -LiteralPath $binaryPath)) {
                $errors.Add("binary not found: $binaryPath")
                continue
            }
            $checked.Add([System.IO.Path]::GetFullPath($binaryPath))
            $bytes = [System.IO.File]::ReadAllBytes($binaryPath)
            foreach ($hit in @(Find-ForbiddenStrings -Bytes $bytes -Tokens $Tokens)) {
                $hits.Add([pscustomobject]@{ token = $hit.token; file = [System.IO.Path]::GetFullPath($binaryPath); offset = $hit.offset })
            }
        }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    return [pscustomobject]@{
        ok               = ($hits.Count -eq 0 -and $errors.Count -eq 0)
        hits             = $hits.ToArray()
        errors           = $errors.ToArray()
        checkedArtifacts = $checked.ToArray()
    }
}

function Write-HookScanSummary {
    param(
        [Parameter(Mandatory = $true)]$Summary,
        [Parameter(Mandatory = $true)][string]$OutDir
    )
    $null = New-Item -ItemType Directory -Force -Path $OutDir
    $path = Join-Path $OutDir "hook-scan-summary.json"
    [System.IO.File]::WriteAllText($path, ($Summary | ConvertTo-Json -Depth 6), $Utf8NoBom)
    return $path
}

function Invoke-HookScan {
    param(
        [switch]$StaticOnly,
        [string[]]$Hap = @(),
        [string[]]$Binary = @(),
        [string]$Target = "aarch64-unknown-linux-ohos",
        [string]$Package = "example-ohos-runner",
        [string[]]$Features = @("mobile"),
        [string]$OutDir,
        [string]$WorkspaceRoot,
        [scriptblock]$CargoRunner
    )
    if (-not $OutDir) { $OutDir = Join-Path $RepoRoot "artifacts\hook-scan" }
    $allHits = New-Object System.Collections.Generic.List[object]
    $allErrors = New-Object System.Collections.Generic.List[string]
    $checked = New-Object System.Collections.Generic.List[string]

    $static = Get-RunnerResolvedFeatures -Package $Package -Target $Target -WorkspaceRoot $WorkspaceRoot -Features $Features -CargoRunner $CargoRunner
    $featuresClean = [bool]$static.ok
    if (-not $static.ok) {
        foreach ($err in @($static.errors)) { $allErrors.Add($err) }
    }

    if (-not $StaticOnly) {
        $artifactResult = Test-ReleaseArtifacts -Hap $Hap -Binary $Binary
        foreach ($hit in @($artifactResult.hits)) { $allHits.Add($hit) }
        foreach ($err in @($artifactResult.errors)) { $allErrors.Add($err) }
        foreach ($artifact in @($artifactResult.checkedArtifacts)) { $checked.Add($artifact) }
    }

    $ok = ($featuresClean -and $allHits.Count -eq 0 -and $allErrors.Count -eq 0)
    $summary = [pscustomobject]@{
        mode             = $(if ($StaticOnly) { "static" } else { "artifacts" })
        target           = $Target
        featuresClean    = $featuresClean
        tokens           = $ForbiddenTokens
        hits             = $allHits.ToArray()
        errors           = $allErrors.ToArray()
        checkedArtifacts = $checked.ToArray()
        ok               = $ok
    }
    $summaryPath = Write-HookScanSummary -Summary $summary -OutDir $OutDir

    foreach ($err in $allErrors) { Write-Host "ERROR: $err" -ForegroundColor Red }
    foreach ($hit in $allHits) {
        Write-Host ("HIT {0} in {1} ({2})" -f $hit.token, $hit.file, $hit.offset) -ForegroundColor Red
    }
    if ($ok) {
        Write-Host ("Hook scan PASS ({0}); summary: {1}" -f $summary.mode, $summaryPath) -ForegroundColor Green
    } else {
        Write-Host ("Hook scan FAIL ({0}); summary: {1}" -f $summary.mode, $summaryPath) -ForegroundColor Red
    }
    return $summary
}

function Invoke-SelfTest {
    Add-Type -AssemblyName System.IO.Compression -ErrorAction SilentlyContinue
    Add-Type -AssemblyName System.IO.Compression.FileSystem -ErrorAction SilentlyContinue
    $failures = New-Object System.Collections.Generic.List[string]
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("dioxus-ohos-hookscan-selftest-" + [guid]::NewGuid().ToString("N"))
    $null = New-Item -ItemType Directory -Force -Path $temp
    try {
        $harmless = [System.Text.Encoding]::ASCII.GetBytes("harmless_symbol")

        foreach ($token in $ForbiddenTokens) {
            $bytes = [System.Text.Encoding]::ASCII.GetBytes("prefix_${token}_suffix")
            $hits = @(Find-ForbiddenStrings -Bytes $bytes)
            if ($hits.Count -ne 1 -or $hits[0].token -ne $token) {
                $failures.Add("token positive failed for $token (hits=$($hits.Count))")
            }
        }
        $hits = @(Find-ForbiddenStrings -Bytes $harmless)
        if ($hits.Count -ne 0) { $failures.Add("harmless bytes produced hits: $($hits.token -join ',')") }

        $cleanHap = Join-Path $temp "clean.hap"
        $zip = [System.IO.Compression.ZipFile]::Open($cleanHap, [System.IO.Compression.ZipArchiveMode]::Create)
        try {
            $entry = $zip.CreateEntry("libs/arm64-v8a/libapp.so")
            $stream = $entry.Open()
            try { $stream.Write($harmless, 0, $harmless.Length) } finally { $stream.Dispose() }
        } finally { $zip.Dispose() }
        $result = Test-ReleaseArtifacts -Hap @($cleanHap)
        if (-not $result.ok) { $failures.Add("clean HAP failed: $($result.errors -join '; ')") }

        foreach ($token in $ForbiddenTokens) {
            if ($token -in $ForbiddenLibraryNames) { continue }
            $badHap = Join-Path $temp ("bad-" + $token + ".hap")
            $data = [System.Text.Encoding]::ASCII.GetBytes("xx${token}yy")
            $zip = [System.IO.Compression.ZipFile]::Open($badHap, [System.IO.Compression.ZipArchiveMode]::Create)
            try {
                $entry = $zip.CreateEntry("libs/arm64-v8a/libapp.so")
                $stream = $entry.Open()
                try { $stream.Write($data, 0, $data.Length) } finally { $stream.Dispose() }
            } finally { $zip.Dispose() }
            $result = Test-ReleaseArtifacts -Hap @($badHap)
            if ($result.ok) { $failures.Add("token $token in .so was accepted") }
        }

        $libsslHap = Join-Path $temp "libssl.hap"
        $zip = [System.IO.Compression.ZipFile]::Open($libsslHap, [System.IO.Compression.ZipArchiveMode]::Create)
        try {
            $entry = $zip.CreateEntry("libs/arm64-v8a/libapp.so")
            $stream = $entry.Open()
            try { $stream.Write($harmless, 0, $harmless.Length) } finally { $stream.Dispose() }
            $libEntry = $zip.CreateEntry("libs/arm64-v8a/libssl.so")
            $libStream = $libEntry.Open()
            try { $libStream.Write($harmless, 0, $harmless.Length) } finally { $libStream.Dispose() }
        } finally { $zip.Dispose() }
        $result = Test-ReleaseArtifacts -Hap @($libsslHap)
        if ($result.ok) { $failures.Add("HAP with libssl.so entry was accepted") }

        $noLibsHap = Join-Path $temp "nolibs.hap"
        $zip = [System.IO.Compression.ZipFile]::Open($noLibsHap, [System.IO.Compression.ZipArchiveMode]::Create)
        try {
            $entry = $zip.CreateEntry("resources/base/element.json")
            $stream = $entry.Open()
            try { $stream.Write($harmless, 0, $harmless.Length) } finally { $stream.Dispose() }
        } finally { $zip.Dispose() }
        $result = Test-ReleaseArtifacts -Hap @($noLibsHap)
        if ($result.ok) { $failures.Add("HAP without libs entries was accepted") }

        $cleanTree = @('dioxus v0.7.11', '├── dioxus-desktop v0.7.11')
        $res = Get-RunnerResolvedFeatures -TreeLines $cleanTree
        if (-not $res.ok) { $failures.Add("clean feature lines failed: $($res.errors -join '; ')") }
        foreach ($forbidden in $ForbiddenFeatureLines) {
            $badTree = @('dioxus v0.7.11', $forbidden)
            $res = Get-RunnerResolvedFeatures -TreeLines $badTree
            if ($res.ok) { $failures.Add("forbidden feature line accepted: $forbidden") }
        }

        $script:SelfTestCapturedArgs = @()
        $captureRunner = {
            param([string[]]$cargoArgs)
            $script:SelfTestCapturedArgs = @($cargoArgs)
            return @('dioxus v0.7.11', '├── dioxus-desktop v0.7.11')
        }
        $res = Get-RunnerResolvedFeatures -WorkspaceRoot $temp -CargoRunner $captureRunner
        if (-not $res.ok) { $failures.Add("default feature query failed: $($res.errors -join '; ')") }
        $expectedDefault = @("tree", "-p", "example-ohos-runner", "--features", "mobile", "--target", "aarch64-unknown-linux-ohos", "-e", "features")
        if (($script:SelfTestCapturedArgs -join "|") -ne ($expectedDefault -join "|")) {
            $failures.Add("default feature args mismatch: $($script:SelfTestCapturedArgs -join ' ')")
        }

        $script:SelfTestCapturedArgs = @()
        $res = Get-RunnerResolvedFeatures -Package "custom-pkg" -Target "x86_64-unknown-linux-ohos" -Features @("mobile", "extra") -WorkspaceRoot $temp -CargoRunner $captureRunner
        if (-not $res.ok) { $failures.Add("custom feature query failed: $($res.errors -join '; ')") }
        $expectedCustom = @("tree", "-p", "custom-pkg", "--features", "mobile,extra", "--target", "x86_64-unknown-linux-ohos", "-e", "features")
        if (($script:SelfTestCapturedArgs -join "|") -ne ($expectedCustom -join "|")) {
            $failures.Add("custom feature args mismatch: $($script:SelfTestCapturedArgs -join ' ')")
        }

        $script:SelfTestCapturedArgs = @()
        $scanOut = Join-Path $temp "scan-out"
        $summary = Invoke-HookScan -StaticOnly -Package "hooked" -Target "armv7-unknown-linux-ohos" -Features @("one", "two") -OutDir $scanOut -CargoRunner $captureRunner
        if (-not $summary.ok) { $failures.Add("Invoke-HookScan mock static scan failed") }
        $expectedScan = @("tree", "-p", "hooked", "--features", "one,two", "--target", "armv7-unknown-linux-ohos", "-e", "features")
        if (($script:SelfTestCapturedArgs -join "|") -ne ($expectedScan -join "|")) {
            $failures.Add("Invoke-HookScan features passthrough mismatch: $($script:SelfTestCapturedArgs -join ' ')")
        }
        Remove-Variable -Name SelfTestCapturedArgs -Scope Script -ErrorAction SilentlyContinue
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($failures.Count -gt 0) {
        foreach ($f in $failures) { Write-Host "SELFTEST FAIL: $f" -ForegroundColor Red }
        return $false
    }
    Write-Host "SelfTest passed: scan-release-hooks" -ForegroundColor Green
    return $true
}

if ($SelfTest) {
    if (Invoke-SelfTest) { exit 0 } else { exit 1 }
}

try {
    $summary = Invoke-HookScan -StaticOnly:$StaticOnly -Hap $Hap -Binary $Binary -Target $Target -Package $Package -Features $Features -OutDir $OutDir
    if ($summary.ok) { exit 0 } else { exit 1 }
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message) -ForegroundColor Red
    exit 1
}
