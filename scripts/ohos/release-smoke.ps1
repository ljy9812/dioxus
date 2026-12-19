<#
.SYNOPSIS
    Local Gate 2 release build, hook scan, install and first-frame smoke test.

.DESCRIPTION
    Implements the p8 release smoke flow (design D6):
      1. `dx build --platform ohos --release` (never --features autotest)
      2. resolve the release HAP (signed preferred, unsigned recorded) and run
         scan-release-hooks.ps1 on it (must pass)
      3. hdc install -r, aa start, wait 3s, pidof check, pull DioxusRunner hilog
      4. assert no loader/crash markers, `first frame <n>ms` present and no
         autotest markers (`TEST pass:` / `TEST SUMMARY:`)
      5. write release-summary.json + hilog.txt; exit 1 on any failed assertion

    Signing material (default ../signing/example-ohos-runner) is read-only: only
    signing-config.json5 content is copied into the generated target/dx
    build-profile.json5, nothing is written back or uploaded.

.PARAMETER OutDir
    Output directory. Default: <repo>\artifacts\release-smoke.

.PARAMETER Package
    Cargo package to build. Default: example-ohos-runner.

.PARAMETER BundleId
    Runner bundle id. Default: com.example.example_ohos_runner.

.PARAMETER AbilityName
    Entry ability name. Default: EntryAbility.

.PARAMETER Device
    hdc target serial. Default: first connected device.

.PARAMETER SigningDir
    Read-only signing material dir. Default: <workspace>\signing\example-ohos-runner.

.PARAMETER SkipBuild
    Reuse existing HAP/-HapPath.

.PARAMETER HapPath
    HAP path to install when -SkipBuild is used.

.PARAMETER SelfTest
    Run synthetic negative summary checks and exit.
#>
[CmdletBinding()]
param(
    [string]$OutDir,
    [string]$Package = "example-ohos-runner",
    [string]$BundleId = "com.example.example_ohos_runner",
    [string]$AbilityName = "EntryAbility",
    [string]$Device,
    [string]$SigningDir,
    [switch]$SkipBuild,
    [string]$HapPath,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
$RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
$WorkspaceRoot = Split-Path $RepoRoot -Parent
if (-not $OutDir) {
    $OutDir = Join-Path $RepoRoot "artifacts\release-smoke"
}
if (-not $SigningDir) {
    $SigningDir = Join-Path $WorkspaceRoot "signing\example-ohos-runner"
}
$Target = "aarch64-unknown-linux-ohos"
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$ForbiddenLogPatterns = @(
    "Error loading shared library",
    "Fatal signal",
    "panicked at",
    "Abort message",
    "TEST pass:",
    "TEST SUMMARY:"
)

function Get-RunnerOhosProjectDir {
    param(
        [Parameter(Mandatory = $true)][string]$PackageName,
        [switch]$Release
    )
    $sanitized = $PackageName.Replace("-", "_")
    $profileDir = if ($Release) { "release" } else { "debug" }
    return Join-Path $RepoRoot "target\dx\$sanitized\$profileDir\ohos"
}

function Set-OhosSigningConfig {
    param(
        [Parameter(Mandatory = $true)][string]$ProfilePath,
        [Parameter(Mandatory = $true)][string]$SigningConfigPath
    )
    if (-not (Test-Path -LiteralPath $ProfilePath)) { return $false }
    if (-not (Test-Path -LiteralPath $SigningConfigPath)) { return $false }
    $content = [System.IO.File]::ReadAllText($ProfilePath)
    $array = ([System.IO.File]::ReadAllText($SigningConfigPath)).Trim()
    if (-not $array) { return $false }
    $pattern = '"signingConfigs"\s*:\s*\[[\s\S]*?\]\s*,\s*"products"'
    if ($content -notmatch $pattern) { return $false }
    $evaluator = [System.Text.RegularExpressions.MatchEvaluator] {
        param($match)
        return '"signingConfigs": ' + $array + ",`r`n    " + '"products"'
    }
    $updated = [regex]::Replace($content, $pattern, $evaluator, 1)
    if ($updated -eq $content) { return $false }
    [System.IO.File]::WriteAllText($ProfilePath, $updated, $Utf8NoBom)
    return $true
}

function Resolve-ReleaseHaps {
    param(
        [string]$PackageName = "example-ohos-runner",
        [string]$HapPath
    )
    $signed = $null
    $unsigned = $null
    if ($HapPath) {
        if (-not (Test-Path -LiteralPath $HapPath)) {
            throw "HAP not found: $HapPath"
        }
        if ((Split-Path $HapPath -Leaf) -match "unsigned\.hap$") {
            $unsigned = $HapPath
        } else {
            $signed = $HapPath
        }
    } else {
        $outputDir = Join-Path (Get-RunnerOhosProjectDir -PackageName $PackageName -Release) "entry\build\default\outputs\default"
        $signedCandidate = Join-Path $outputDir "entry-default-signed.hap"
        $unsignedCandidate = Join-Path $outputDir "entry-default-unsigned.hap"
        if (Test-Path -LiteralPath $signedCandidate) { $signed = $signedCandidate }
        if (Test-Path -LiteralPath $unsignedCandidate) { $unsigned = $unsignedCandidate }
    }
    $chosen = if ($signed) { $signed } elseif ($unsigned) { $unsigned } else { $null }
    return [pscustomobject]@{
        signed   = $signed
        unsigned = $unsigned
        chosen   = $chosen
    }
}

function Invoke-ReleaseBuild {
    param(
        [string]$PackageName = "example-ohos-runner",
        [string]$DxPath,
        [string]$SigningDir,
        [string]$OutDir
    )
    $null = New-Item -ItemType Directory -Force -Path $OutDir
    if (-not $DxPath) {
        $localDx = Join-Path $RepoRoot "target\debug\dx.exe"
        $DxPath = if (Test-Path -LiteralPath $localDx) { $localDx } else { "dx" }
    }
    $signingConfig = if ($SigningDir) { Join-Path $SigningDir "signing-config.json5" } else { $null }
    $profilePath = Join-Path (Get-RunnerOhosProjectDir -PackageName $PackageName -Release) "build-profile.json5"
    $setSigning = {
        if ($signingConfig -and (Test-Path -LiteralPath $signingConfig)) {
            return Set-OhosSigningConfig -ProfilePath $profilePath -SigningConfigPath $signingConfig
        }
        return $false
    }
    $null = & $setSigning

    $runBuild = {
        param([string]$Tag)
        $logPath = Join-Path $OutDir ("build-" + $Tag + ".log")
        $dxArgs = @("build", "--platform", "ohos", "--package", $PackageName, "--release")
        $argLine = ($dxArgs | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join " "
        Push-Location $RepoRoot
        try {
            & cmd.exe /d /s /c "`"$DxPath`" $argLine > `"$logPath`" 2>&1"
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
        }
        if ($code -ne 0) {
            throw "dx build --release failed (exit $code); see $logPath"
        }
        return $logPath
    }

    $logPath = & $runBuild "release"
    $haps = Resolve-ReleaseHaps -PackageName $PackageName
    if (-not $haps.signed -and (& $setSigning)) {
        Write-Host ">>> First release build was unsigned; re-running with read-only signing config" -ForegroundColor Cyan
        $logPath = & $runBuild "release-signed"
    }
    return [pscustomobject]@{
        logPath = $logPath
    }
}

function Get-ReleaseLogFindings {
    param([string]$LogText)
    $hits = New-Object System.Collections.Generic.List[string]
    if ($LogText) {
        foreach ($pattern in $ForbiddenLogPatterns) {
            if ($LogText.Contains($pattern)) { $hits.Add($pattern) }
        }
    }
    $firstFrameMs = $null
    if ($LogText) {
        $m = [regex]::Match($LogText, 'first frame (\d+)ms')
        if ($m.Success) { $firstFrameMs = [int]$m.Groups[1].Value }
    }
    return [pscustomobject]@{
        forbiddenHits = $hits.ToArray()
        firstFrameMs  = $firstFrameMs
    }
}

function Write-ReleaseSummary {
    param(
        [Parameter(Mandatory = $true)]$Summary,
        [Parameter(Mandatory = $true)][string]$OutDir,
        [string]$LogText
    )
    $null = New-Item -ItemType Directory -Force -Path $OutDir
    $forbidden = @($Summary.forbiddenHits)
    $errors = @($Summary.errors)
    $ok = [bool](
        $Summary.installed -and
        $Summary.launched -and
        $Summary.pidAlive -and
        ($null -ne $Summary.firstFrameMs) -and
        ($forbidden.Count -eq 0) -and
        $Summary.hookScanOk -and
        ($errors.Count -eq 0)
    )
    $doc = [pscustomobject]@{
        hapPath       = $Summary.hapPath
        bundleId      = $Summary.bundleId
        installed     = [bool]$Summary.installed
        launched      = [bool]$Summary.launched
        pidAlive      = [bool]$Summary.pidAlive
        firstFrameMs  = $Summary.firstFrameMs
        forbiddenHits = $forbidden
        hookScanOk    = [bool]$Summary.hookScanOk
        ok            = $ok
        logPath       = $Summary.logPath
        errors        = $errors
    }
    $logPath = Join-Path $OutDir "hilog.txt"
    if ($PSBoundParameters.ContainsKey("LogText") -or $null -ne $LogText) {
        [System.IO.File]::WriteAllText($logPath, [string]$LogText, $Utf8NoBom)
    }
    $summaryPath = Join-Path $OutDir "release-summary.json"
    [System.IO.File]::WriteAllText($summaryPath, ($doc | ConvertTo-Json -Depth 6), $Utf8NoBom)
    return [pscustomobject]@{ summary = $doc; path = $summaryPath }
}

function Resolve-Hdc {
    $cmd = Get-Command hdc.exe -ErrorAction SilentlyContinue
    if (-not $cmd) { $cmd = Get-Command hdc -ErrorAction SilentlyContinue }
    if ($cmd) { return $cmd.Source }
    if ($env:OHOS_SDK_NATIVE) {
        $toolchains = Join-Path (Split-Path $env:OHOS_SDK_NATIVE -Parent) "toolchains"
        foreach ($name in @("hdc.exe", "hdc")) {
            $candidate = Join-Path $toolchains $name
            if (Test-Path -LiteralPath $candidate) { return $candidate }
        }
    }
    return $null
}

function Invoke-ReleaseInstallSmoke {
    param(
        [Parameter(Mandatory = $true)][string]$Hap,
        [Parameter(Mandatory = $true)][string]$BundleId,
        [Parameter(Mandatory = $true)][string]$AbilityName,
        [string]$Device,
        [Parameter(Mandatory = $true)][string]$OutDir,
        [bool]$HookScanOk
    )
    $null = New-Item -ItemType Directory -Force -Path $OutDir
    $errors = New-Object System.Collections.Generic.List[string]
    $installed = $false
    $launched = $false
    $pidAlive = $false
    $firstFrameMs = $null
    $forbiddenHits = @()
    $logText = ""
    $logPath = Join-Path $OutDir "hilog.txt"
    $summaryPath = Join-Path $OutDir "release-summary.json"

    $hdc = Resolve-Hdc
    if (-not $hdc) {
        $errors.Add("hdc not found (run workspace scripts/env.ps1 first)")
    }
    $serial = $Device
    if (-not $serial -and $hdc) {
        $targets = @(& $hdc list targets | ForEach-Object { $_.ToString().Trim() } | Where-Object { $_ -and ($_ -notmatch '^\[') })
        if ($targets.Count -gt 0) { $serial = $targets[0] }
    }
    if (-not $serial) {
        $errors.Add("no OHOS device connected")
    }

    if ($errors.Count -eq 0) {
        $hdcArgs = @("-t", $serial)
        $installOut = (& $hdc @hdcArgs install -r $Hap | Out-String)
        if (($LASTEXITCODE -ne 0) -or ($installOut -notmatch "success")) {
            $errors.Add("hdc install failed: $($installOut.Trim())")
        } else {
            $installed = $true
        }
    }

    if ($installed) {
        $hdcArgs = @("-t", $serial)
        $null = (& $hdc @hdcArgs shell "hilog -r" | Out-String)
        $null = (& $hdc @hdcArgs shell "aa force-stop $BundleId" | Out-String)
        $startOut = (& $hdc @hdcArgs shell "aa start -a $AbilityName -b $BundleId" | Out-String)
        if (($LASTEXITCODE -eq 0) -and ($startOut -match "success")) {
            $launched = $true
        } else {
            $errors.Add("aa start failed: $($startOut.Trim())")
        }
    }

    if ($launched) {
        Start-Sleep -Seconds 3
        $hdcArgs = @("-t", $serial)
        $pidOut = (& $hdc @hdcArgs shell "pidof $BundleId" | Out-String).Trim()
        if ($pidOut -and ($pidOut -notmatch "^\[")) { $pidAlive = $true }
        $logText = (& $hdc @hdcArgs shell "hilog -x" | Out-String)
        $findings = Get-ReleaseLogFindings -LogText $logText
        $forbiddenHits = @($findings.forbiddenHits)
        $firstFrameMs = $findings.firstFrameMs
        if (-not $pidAlive) { $errors.Add("process not alive after start (pidof $BundleId empty)") }
        if ($null -eq $firstFrameMs) { $errors.Add("missing 'first frame <n>ms' marker in DioxusRunner hilog") }
        foreach ($hit in $forbiddenHits) { $errors.Add("forbidden runtime log marker: $hit") }
    }

    $summary = [pscustomobject]@{
        hapPath       = [System.IO.Path]::GetFullPath($Hap)
        bundleId      = $BundleId
        installed     = $installed
        launched      = $launched
        pidAlive      = $pidAlive
        firstFrameMs  = $firstFrameMs
        forbiddenHits = $forbiddenHits
        hookScanOk    = $HookScanOk
        logPath       = $logPath
        errors        = $errors.ToArray()
    }
    $written = Write-ReleaseSummary -Summary $summary -OutDir $OutDir -LogText $logText
    return [pscustomobject]@{ summary = $written.summary; path = $written.path; ok = $written.summary.ok }
}

function Invoke-SelfTest {
    $failures = New-Object System.Collections.Generic.List[string]
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("dioxus-ohos-releasesmoke-selftest-" + [guid]::NewGuid().ToString("N"))
    $null = New-Item -ItemType Directory -Force -Path $temp
    try {
        $okSummary = [pscustomobject]@{
            hapPath = "x.hap"; bundleId = "b"; installed = $true; launched = $true; pidAlive = $true
            firstFrameMs = 321; forbiddenHits = @(); hookScanOk = $true; logPath = "hilog.txt"; errors = @()
        }
        $res = Write-ReleaseSummary -Summary $okSummary -OutDir (Join-Path $temp "ok") -LogText "I DioxusRunner: first frame 321ms`n"
        if (-not $res.summary.ok) { $failures.Add("valid summary should be ok=true") }

        $noFrame = [pscustomobject]@{
            hapPath = "x.hap"; bundleId = "b"; installed = $true; launched = $true; pidAlive = $true
            firstFrameMs = $null; forbiddenHits = @(); hookScanOk = $true; logPath = "hilog.txt"; errors = @()
        }
        $res = Write-ReleaseSummary -Summary $noFrame -OutDir (Join-Path $temp "noframe") -LogText "nothing"
        if ($res.summary.ok) { $failures.Add("missing first frame should be ok=false") }

        $forbidden = [pscustomobject]@{
            hapPath = "x.hap"; bundleId = "b"; installed = $true; launched = $true; pidAlive = $true
            firstFrameMs = 321; forbiddenHits = @("Error loading shared library"); hookScanOk = $true; logPath = "hilog.txt"; errors = @()
        }
        $res = Write-ReleaseSummary -Summary $forbidden -OutDir (Join-Path $temp "forbidden") -LogText "Error loading shared library libfoo.so"
        if ($res.summary.ok) { $failures.Add("forbidden runtime marker should be ok=false") }

        # A failed hook scan must persist a failing summary and overwrite any
        # stale passing summary in OutDir.
        $hookFailDir = Join-Path $temp "hookfail"
        $res = Write-ReleaseSummary -Summary $okSummary -OutDir $hookFailDir -LogText "I DioxusRunner: first frame 321ms`n"
        if (-not $res.summary.ok) { $failures.Add("stale summary setup should be ok=true") }
        $hookFail = [pscustomobject]@{
            hapPath = "x.hap"; bundleId = "b"; installed = $false; launched = $false; pidAlive = $false
            firstFrameMs = $null; forbiddenHits = @(); hookScanOk = $false; logPath = "hilog.txt"
            errors = @("release hook scan failed; refusing to install")
        }
        $res = Write-ReleaseSummary -Summary $hookFail -OutDir $hookFailDir -LogText ""
        if ($res.summary.ok) { $failures.Add("hook scan failure summary should be ok=false") }
        if ($res.summary.hookScanOk) { $failures.Add("hook scan failure summary should record hookScanOk=false") }
        if (@($res.summary.errors).Count -eq 0) { $failures.Add("hook scan failure summary should record errors") }
        $persisted = Get-Content -LiteralPath $res.path -Raw | ConvertFrom-Json
        if ($persisted.ok -or $persisted.hookScanOk) { $failures.Add("persisted hook scan failure summary must not retain stale PASS") }

        $findings = Get-ReleaseLogFindings -LogText "I DioxusRunner: first frame 123ms`nI DioxusRunner: TEST pass: x`nE foo: Fatal signal 11"
        if ($findings.firstFrameMs -ne 123) { $failures.Add("firstFrameMs expected 123 got $($findings.firstFrameMs)") }
        if (($findings.forbiddenHits -notcontains "Fatal signal") -or ($findings.forbiddenHits -notcontains "TEST pass:")) {
            $failures.Add("forbidden findings missing expected patterns: $($findings.forbiddenHits -join ',')")
        }

        $crossTagText = "I DioxusRunner: first frame 321ms`nE C01500: Fatal signal 11"
        $crossTag = Get-ReleaseLogFindings -LogText $crossTagText
        if ($crossTag.firstFrameMs -ne 321) { $failures.Add("cross-tag firstFrameMs expected 321 got $($crossTag.firstFrameMs)") }
        if ($crossTag.forbiddenHits -notcontains "Fatal signal") {
            $failures.Add("cross-tag crash marker not detected: $($crossTag.forbiddenHits -join ',')")
        }
        $crossSummary = [pscustomobject]@{
            hapPath = "x.hap"; bundleId = "b"; installed = $true; launched = $true; pidAlive = $true
            firstFrameMs = $crossTag.firstFrameMs; forbiddenHits = $crossTag.forbiddenHits; hookScanOk = $true
            logPath = "hilog.txt"; errors = @()
        }
        $res = Write-ReleaseSummary -Summary $crossSummary -OutDir (Join-Path $temp "cross-tag") -LogText $crossTagText
        if ($res.summary.ok) { $failures.Add("cross-tag crash should mark ok=false") }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($failures.Count -gt 0) {
        foreach ($f in $failures) { Write-Host "SELFTEST FAIL: $f" -ForegroundColor Red }
        return $false
    }
    Write-Host "SelfTest passed: release-smoke" -ForegroundColor Green
    return $true
}

if ($SelfTest) {
    if (Invoke-SelfTest) { exit 0 } else { exit 1 }
}

$hookScanOk = $false
$chosen = $null
try {
    $null = New-Item -ItemType Directory -Force -Path $OutDir

    $envScript = Join-Path $WorkspaceRoot "scripts\env.ps1"
    if (Test-Path -LiteralPath $envScript) { . $envScript }
    $abilitySrc = Join-Path $WorkspaceRoot "deps-tauri3\openharmony-ability"
    if (Test-Path -LiteralPath $abilitySrc) { $env:DIOXUS_OHOS_ABILITY_SRC = $abilitySrc }

    if (-not $SkipBuild) {
        $null = Invoke-ReleaseBuild -PackageName $Package -SigningDir $SigningDir -OutDir $OutDir
    }

    $haps = Resolve-ReleaseHaps -PackageName $Package -HapPath $HapPath
    $chosen = $haps.chosen
    $preErrors = New-Object System.Collections.Generic.List[string]
    if (-not $chosen) {
        $preErrors.Add("release HAP not found for package $Package (looked under target/dx/$($Package.Replace('-', '_'))/release/ohos)")
    }

    if ($chosen) {
        $psExe = (Get-Process -Id $PID).Path
        $scanScript = Join-Path $ScriptDir "scan-release-hooks.ps1"
        $scanOutDir = Join-Path $OutDir "hook-scan"
        & $psExe -NoProfile -ExecutionPolicy Bypass -File $scanScript -Hap $chosen -Target $Target -OutDir $scanOutDir
        $hookScanOk = ($LASTEXITCODE -eq 0)
        if (-not $hookScanOk) {
            Write-Host "ERROR: release hook scan failed; refusing to install" -ForegroundColor Red
            $preErrors.Add("release hook scan failed; refusing to install (see hook-scan summary)")
        }
    }

    if ($chosen -and -not $haps.signed) {
        $preErrors.Add("only unsigned HAP found ($chosen); install requires signing material in $SigningDir (read-only) or -HapPath to a signed HAP")
    }

    if ($preErrors.Count -gt 0) {
        $failedSummary = [pscustomobject]@{
            hapPath       = $(if ($chosen) { [System.IO.Path]::GetFullPath($chosen) } else { $null })
            bundleId      = $BundleId
            installed     = $false
            launched      = $false
            pidAlive      = $false
            firstFrameMs  = $null
            forbiddenHits = @()
            hookScanOk    = $hookScanOk
            logPath       = (Join-Path $OutDir "hilog.txt")
            errors        = $preErrors.ToArray()
        }
        $written = Write-ReleaseSummary -Summary $failedSummary -OutDir $OutDir -LogText ""
        foreach ($err in $preErrors) { Write-Host "ERROR: $err" -ForegroundColor Red }
        Write-Host "Summary: $($written.path)"
        exit 1
    }

    Write-Host ">>> Installing and launching release HAP (bundle=$BundleId, ability=$AbilityName)" -ForegroundColor Cyan
    $result = Invoke-ReleaseInstallSmoke -Hap $chosen -BundleId $BundleId -AbilityName $AbilityName -Device $Device -OutDir $OutDir -HookScanOk $hookScanOk
    Write-Host "Summary: $($result.path)"
    if ($result.ok) {
        Write-Host ("Release smoke PASS (firstFrameMs={0})" -f $result.summary.firstFrameMs) -ForegroundColor Green
        exit 0
    }
    foreach ($err in @($result.summary.errors)) { Write-Host "FAIL: $err" -ForegroundColor Red }
    exit 1
} catch {
    $message = $_.Exception.Message
    Write-Host ("ERROR: " + $message) -ForegroundColor Red
    try {
        $catchSummary = [pscustomobject]@{
            hapPath       = $(if ($chosen) { [System.IO.Path]::GetFullPath($chosen) } else { $null })
            bundleId      = $BundleId
            installed     = $false
            launched      = $false
            pidAlive      = $false
            firstFrameMs  = $null
            forbiddenHits = @()
            hookScanOk    = [bool]$hookScanOk
            logPath       = (Join-Path $OutDir "hilog.txt")
            errors        = @("release smoke failed: " + $message)
        }
        $written = Write-ReleaseSummary -Summary $catchSummary -OutDir $OutDir -LogText ""
        Write-Host "Summary: $($written.path)"
    } catch {
        Write-Host ("ERROR: failed to write failure summary: " + $_.Exception.Message) -ForegroundColor Red
    }
    exit 1
}
