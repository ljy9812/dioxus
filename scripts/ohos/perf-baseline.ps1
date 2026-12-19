<#
.SYNOPSIS
    Collect the non-gating OHOS performance baseline metrics.

.DESCRIPTION
    Implements the p8 perf baseline flow (design D6):
      - firstFrameMs from release-smoke hilog (`first frame <n>ms`)
      - IPC roundtrip duration_ms from runner report (core.eval_roundtrip,
        eval.click_roundtrip)
      - asset batch load ms from hello-ohos self-check hilog
    Missing inputs are recorded in `skipped` and exit 0. Inputs that exist but
    cannot be parsed set `ok=false` and record a reason; numbers are never
    fabricated.

.PARAMETER RunnerHilog
    release-smoke hilog.txt path.

.PARAMETER RunnerReport
    runner test-report.json or ndjson path.

.PARAMETER HelloLog
    hello-ohos self-check hilog path.

.PARAMETER OutDir
    Output directory. Default: <repo>\artifacts\perf.

.PARAMETER SelfTest
    Run synthetic checks and exit.
#>
[CmdletBinding()]
param(
    [string]$RunnerHilog,
    [string]$RunnerReport,
    [string]$HelloLog,
    [string]$OutDir,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
$RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
if (-not $OutDir) {
    $OutDir = Join-Path $RepoRoot "artifacts\perf"
}
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)

function Read-FirstFrameMs {
    param([string]$Path)
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) {
        return [pscustomobject]@{ value = $null; reason = "missing first-frame hilog" }
    }
    $text = [System.IO.File]::ReadAllText($Path)
    $m = [regex]::Match($text, 'first frame (\d+)ms')
    if (-not $m.Success) {
        return [pscustomobject]@{ value = $null; reason = "no 'first frame <n>ms' marker found in $Path" }
    }
    return [pscustomobject]@{ value = [int]$m.Groups[1].Value; reason = $null }
}

function Read-IpcRoundtripMs {
    param(
        [string]$Path,
        [string]$TestId = "core.eval_roundtrip"
    )
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) {
        return [pscustomobject]@{ value = $null; reason = "missing runner report" }
    }
    $text = [System.IO.File]::ReadAllText($Path)
    $records = New-Object System.Collections.Generic.List[object]
    $parsed = $false
    try {
        $parsedObj = $text | ConvertFrom-Json -ErrorAction Stop
        if ($parsedObj -is [array]) {
            foreach ($item in $parsedObj) { $records.Add($item) }
        } elseif ($null -ne $parsedObj) {
            if ($parsedObj.PSObject.Properties.Name -contains "tests" -and $parsedObj.tests) {
                foreach ($item in $parsedObj.tests) { $records.Add($item) }
            } else {
                $records.Add($parsedObj)
            }
        }
        $parsed = $true
    } catch {
        $parsed = $false
    }
    if (-not $parsed -or $records.Count -eq 0) {
        foreach ($line in ($text -split "\r?\n")) {
            $trim = $line.Trim()
            if (-not $trim.StartsWith("{")) { continue }
            try { $records.Add(($trim | ConvertFrom-Json -ErrorAction Stop)) } catch { }
        }
    }
    foreach ($record in $records) {
        $id = $null
        if ($record.PSObject.Properties.Name -contains "id") { $id = [string]$record.id }
        if ($id -ne $TestId) { continue }
        if ($record.PSObject.Properties.Name -notcontains "duration_ms") { continue }
        return [pscustomobject]@{ value = [int]$record.duration_ms; reason = $null }
    }
    return [pscustomobject]@{ value = $null; reason = "no record with id '$TestId' and duration_ms in $Path" }
}

function Read-AssetBatchMs {
    param(
        [string]$Path,
        [ValidateSet("single", "concurrent")]
        [string]$Kind = "single"
    )
    if (-not $Path -or -not (Test-Path -LiteralPath $Path)) {
        return [pscustomobject]@{ value = $null; reason = "missing hello log" }
    }
    $text = [System.IO.File]::ReadAllText($Path)
    $m = [regex]::Match($text, ('"?' + $Kind + '"?\s*:\s*\{[^}]*"ms"\s*:\s*(\d+)'))
    if (-not $m.Success) {
        $m = [regex]::Match($text, ('"' + $Kind + '"\s*:\s*\{[^}]*"ms"\s*:\s*(\d+)'))
    }
    if (-not $m.Success) {
        return [pscustomobject]@{ value = $null; reason = "no '$Kind' ms found in $Path" }
    }
    return [pscustomobject]@{ value = [int]$m.Groups[1].Value; reason = $null }
}

function Write-PerfSummary {
    param(
        [string]$RunnerHilog,
        [string]$RunnerReport,
        [string]$HelloLog,
        [string]$OutDir
    )
    if (-not $OutDir) { $OutDir = Join-Path $RepoRoot "artifacts\perf" }
    $null = New-Item -ItemType Directory -Force -Path $OutDir

    $skipped = New-Object System.Collections.Generic.List[string]
    $reasons = New-Object System.Collections.Generic.List[string]

    $firstFrame = $null
    if (-not $RunnerHilog -or -not (Test-Path -LiteralPath $RunnerHilog)) {
        $skipped.Add("firstFrameMs")
    } else {
        $res = Read-FirstFrameMs -Path $RunnerHilog
        $firstFrame = $res.value
        if ($null -eq $firstFrame) { $reasons.Add("firstFrameMs: $($res.reason)") }
    }

    $evalRoundtrip = $null
    $clickRoundtrip = $null
    if (-not $RunnerReport -or -not (Test-Path -LiteralPath $RunnerReport)) {
        $skipped.Add("ipc")
    } else {
        $res = Read-IpcRoundtripMs -Path $RunnerReport -TestId "core.eval_roundtrip"
        $evalRoundtrip = $res.value
        if ($null -eq $evalRoundtrip) { $reasons.Add("evalRoundtripMs: $($res.reason)") }
        $res = Read-IpcRoundtripMs -Path $RunnerReport -TestId "eval.click_roundtrip"
        $clickRoundtrip = $res.value
        if ($null -eq $clickRoundtrip) { $reasons.Add("clickRoundtripMs: $($res.reason)") }
    }

    $singleMs = $null
    $concurrentMs = $null
    if (-not $HelloLog -or -not (Test-Path -LiteralPath $HelloLog)) {
        $skipped.Add("assets")
    } else {
        $res = Read-AssetBatchMs -Path $HelloLog -Kind "single"
        $singleMs = $res.value
        if ($null -eq $singleMs) { $reasons.Add("singleMs: $($res.reason)") }
        $res = Read-AssetBatchMs -Path $HelloLog -Kind "concurrent"
        $concurrentMs = $res.value
        if ($null -eq $concurrentMs) { $reasons.Add("concurrentMs: $($res.reason)") }
    }

    $summary = [pscustomobject]@{
        firstFrameMs = $firstFrame
        ipc          = [pscustomobject]@{
            evalRoundtripMs = $evalRoundtrip
            clickRoundtripMs = $clickRoundtrip
        }
        assets       = [pscustomobject]@{
            singleMs     = $singleMs
            concurrentMs = $concurrentMs
        }
        skipped      = $skipped.ToArray()
        reasons      = $reasons.ToArray()
        ok           = ($reasons.Count -eq 0)
    }

    $jsonPath = Join-Path $OutDir "perf-summary.json"
    [System.IO.File]::WriteAllText($jsonPath, ($summary | ConvertTo-Json -Depth 6), $Utf8NoBom)
    return [pscustomobject]@{ summary = $summary; path = $jsonPath }
}

function Get-PerfExitCode {
    param($Summary)
    if ($Summary.ok) { return 0 }
    return 1
}

function Invoke-SelfTest {
    $failures = New-Object System.Collections.Generic.List[string]
    $temp = Join-Path ([System.IO.Path]::GetTempPath()) ("dioxus-ohos-perf-selftest-" + [guid]::NewGuid().ToString("N"))
    $null = New-Item -ItemType Directory -Force -Path $temp
    try {
        $hilog = Join-Path $temp "hilog.txt"
        [System.IO.File]::WriteAllText($hilog, "I DioxusRunner: first frame 321ms`n")
        $res = Read-FirstFrameMs -Path $hilog
        if ($res.value -ne 321) { $failures.Add("first frame expected 321 got $($res.value)") }

        $report = Join-Path $temp "test-report.json"
        [System.IO.File]::WriteAllText($report, "{`"id`":`"core.eval_roundtrip`",`"duration_ms`":12}`n{`"id`":`"eval.click_roundtrip`",`"duration_ms`":34}`n")
        $res = Read-IpcRoundtripMs -Path $report -TestId "core.eval_roundtrip"
        if ($res.value -ne 12) { $failures.Add("eval_roundtrip expected 12 got $($res.value)") }
        $res = Read-IpcRoundtripMs -Path $report -TestId "eval.click_roundtrip"
        if ($res.value -ne 34) { $failures.Add("click_roundtrip expected 34 got $($res.value)") }

        $hello = Join-Path $temp "hello.log"
        [System.IO.File]::WriteAllText($hello, 'I Dioxus: asset[auto]: ok {"single":{"bytes":10,"ms":45},"concurrent":{"bytes":20,"ms":67}}' + "`n")
        $res = Read-AssetBatchMs -Path $hello -Kind "single"
        if ($res.value -ne 45) { $failures.Add("single expected 45 got $($res.value)") }
        $res = Read-AssetBatchMs -Path $hello -Kind "concurrent"
        if ($res.value -ne 67) { $failures.Add("concurrent expected 67 got $($res.value)") }

        $outDir = Join-Path $temp "out-missing"
        $res = Write-PerfSummary -RunnerHilog (Join-Path $temp "nope1") -RunnerReport (Join-Path $temp "nope2") -HelloLog (Join-Path $temp "nope3") -OutDir $outDir
        if (-not $res.summary.ok) { $failures.Add("missing inputs should not mark ok=false") }
        if (@($res.summary.skipped).Count -ne 3) { $failures.Add("missing inputs skipped count expected 3 got $(@($res.summary.skipped).Count)") }
        if ($null -ne $res.summary.firstFrameMs) { $failures.Add("missing input fabricated firstFrameMs") }

        $badDir = Join-Path $temp "out-bad"
        $badHilog = Join-Path $temp "bad-hilog.txt"
        [System.IO.File]::WriteAllText($badHilog, "no marker here`n")
        $res = Write-PerfSummary -RunnerHilog $badHilog -RunnerReport $report -HelloLog $hello -OutDir $badDir
        if ($res.summary.ok) { $failures.Add("unparseable input should mark ok=false") }
        if (@($res.summary.reasons).Count -eq 0) { $failures.Add("unparseable input did not record reason") }

        $okCode = Get-PerfExitCode -Summary ([pscustomobject]@{ ok = $true })
        if ($okCode -ne 0) { $failures.Add("Get-PerfExitCode(ok=true) expected 0 got $okCode") }
        $failCode = Get-PerfExitCode -Summary ([pscustomobject]@{ ok = $false })
        if ($failCode -ne 1) { $failures.Add("Get-PerfExitCode(ok=false) expected 1 got $failCode") }
    } finally {
        Remove-Item -LiteralPath $temp -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($failures.Count -gt 0) {
        foreach ($f in $failures) { Write-Host "SELFTEST FAIL: $f" -ForegroundColor Red }
        return $false
    }
    Write-Host "SelfTest passed: perf-baseline" -ForegroundColor Green
    return $true
}

if ($SelfTest) {
    if (Invoke-SelfTest) { exit 0 } else { exit 1 }
}

try {
    $result = Write-PerfSummary -RunnerHilog $RunnerHilog -RunnerReport $RunnerReport -HelloLog $HelloLog -OutDir $OutDir
    Write-Host ("Perf summary (ok={0}, skipped={1}): {2}" -f $result.summary.ok, (@($result.summary.skipped) -join ','), $result.path)
    exit (Get-PerfExitCode -Summary $result.summary)
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message) -ForegroundColor Red
    exit 1
}
