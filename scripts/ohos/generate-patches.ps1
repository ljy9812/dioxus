<#
.SYNOPSIS
    Generate the OHOS patch series and manifest from a committed source ref.

.DESCRIPTION
    Implements the p8 patch generation flow (design D4):
      - refuses dirty working tree / index on includedPaths (commit first)
      - rebuilds patches/<version>/ with `git format-patch --no-signature
        --full-index` limited to includedPaths
      - writes patches/manifest.json with SHA256 + subjects
      - -Check verifies the existing manifest/series/workspace are current
        without writing files

.PARAMETER UpstreamTag
    Upstream dioxus tag. Default: v0.7.11.

.PARAMETER SourceRef
    Committed source ref (must resolve to a commit). Default: HEAD.

.PARAMETER SeriesDir
    Patch series directory. Default: patches/<tag without v>.

.PARAMETER ManifestPath
    Manifest path. Default: patches/manifest.json.

.PARAMETER Check
    Only verify that the generated artifacts are current.

.PARAMETER RepoRoot
    Repository root. Default: two directories above this script.
#>
[CmdletBinding()]
param(
    [string]$UpstreamTag = "v0.7.11",
    [string]$SourceRef = "HEAD",
    [string]$SeriesDir,
    [string]$ManifestPath,
    [switch]$Check,
    [string]$RepoRoot
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
if (-not $RepoRoot) {
    $RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
}
$RepoRoot = (Resolve-Path -LiteralPath $RepoRoot).Path
$Utf8NoBom = New-Object System.Text.UTF8Encoding($false)
$IncludedPaths = @("Cargo.toml", "Cargo.lock", ".gitignore", "packages", "examples")
$UnsupportedFeatures = @("rwh_04", "rwh_05")
$UpstreamDocs = @("patches/upstream/tao-wry-ability.md", "patches/upstream/rwh-04-05.md")

if (-not $SeriesDir) {
    $seriesVersion = $UpstreamTag -replace '^v', ''
    $SeriesDir = Join-Path $RepoRoot ("patches\" + $seriesVersion)
} elseif (-not [System.IO.Path]::IsPathRooted($SeriesDir)) {
    $SeriesDir = Join-Path $RepoRoot $SeriesDir
}
if (-not $ManifestPath) {
    $ManifestPath = Join-Path $RepoRoot "patches\manifest.json"
} elseif (-not [System.IO.Path]::IsPathRooted($ManifestPath)) {
    $ManifestPath = Join-Path $RepoRoot $ManifestPath
}

function Get-RepoRelativePath {
    param([string]$Path, [string]$Base)
    $fullPath = [System.IO.Path]::GetFullPath($Path)
    $fullBase = [System.IO.Path]::GetFullPath($Base).TrimEnd('\', '/')
    if ($fullPath.StartsWith($fullBase, [System.StringComparison]::OrdinalIgnoreCase)) {
        $rel = $fullPath.Substring($fullBase.Length).TrimStart('\', '/')
        return ($rel -replace '\\', '/')
    }
    return ($fullPath -replace '\\', '/')
}

function Invoke-Git {
    param(
        [Parameter(Mandatory = $true)][string[]]$GitArgs,
        [int[]]$AllowedExitCodes = @(0),
        [switch]$Quiet
    )
    $output = & git -C $RepoRoot @GitArgs 2>&1 | ForEach-Object { $_.ToString() }
    $code = $LASTEXITCODE
    if ($AllowedExitCodes -notcontains $code) {
        throw "git $($GitArgs -join ' ') failed (exit $code): $($output -join "`n")"
    }
    if ($Quiet) {
        return [pscustomobject]@{ code = $code; output = @($output) }
    }
    return @($output)
}

function Resolve-Commit {
    param([Parameter(Mandatory = $true)][string]$Ref)
    $output = & git -C $RepoRoot rev-parse --verify "$Ref^{commit}" 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "cannot resolve $Ref to a commit: $($output -join ' ')"
    }
    return ($output | Select-Object -First 1).ToString().Trim()
}

function Test-IncludedPathsClean {
    param([string]$Hint = "Working tree has uncommitted changes in includedPaths; commit first and re-run generate-patches.ps1")
    $dirty = $false
    $details = New-Object System.Collections.Generic.List[string]
    $wd = Invoke-Git -GitArgs (@("diff", "--quiet", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1) -Quiet
    if ($wd.code -ne 0) {
        $dirty = $true
        $details.Add("working tree diff vs HEAD is non-empty")
    }
    $idx = Invoke-Git -GitArgs (@("diff", "--quiet", "--cached", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1) -Quiet
    if ($idx.code -ne 0) {
        $dirty = $true
        $details.Add("index diff vs HEAD is non-empty")
    }
    $untracked = Invoke-Git -GitArgs (@("status", "--porcelain", "--untracked-files=all", "--") + $IncludedPaths) -Quiet
    $untrackedLines = @($untracked.output | Where-Object { $_ -and ([string]$_).Trim() })
    if ($untrackedLines.Count -gt 0) {
        $dirty = $true
        $details.Add("untracked files exist in includedPaths: $($untrackedLines -join '; ')")
    }
    if ($dirty) {
        $stat = Invoke-Git -GitArgs (@("diff", "--stat", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1)
        throw "$Hint`n$($details -join '; ')`n$($stat -join "`n")"
    }
}

function Get-PatchSubject {
    param([Parameter(Mandatory = $true)][string]$PatchPath)
    $lines = [System.IO.File]::ReadAllLines($PatchPath)
    $subject = $null
    foreach ($line in $lines) {
        if ($line -match '^Subject:\s*(.*)$') {
            $subject = $Matches[1].Trim()
            break
        }
    }
    if (-not $subject) { return "" }
    $subject = $subject -replace '^\[PATCH[^\]]*\]\s*', ''
    return $subject
}

function Get-PatchSha256 {
    param([Parameter(Mandatory = $true)][string]$PatchPath)
    return (Get-FileHash -LiteralPath $PatchPath -Algorithm SHA256).Hash.ToLowerInvariant()
}

function New-PatchSeries {
    param(
        [string]$RepoRoot,
        [string]$UpstreamTag = "v0.7.11",
        [string]$SourceRef = "HEAD",
        [string]$SeriesDir,
        [string[]]$IncludedPaths = $IncludedPaths
    )
    if (-not $RepoRoot) {
        $RepoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
    }
    if (-not $SeriesDir) {
        $seriesVersion = $UpstreamTag -replace '^v', ''
        $SeriesDir = Join-Path $RepoRoot ("patches\" + $seriesVersion)
    } elseif (-not [System.IO.Path]::IsPathRooted($SeriesDir)) {
        $SeriesDir = Join-Path $RepoRoot $SeriesDir
    }

    $null = & git -C $RepoRoot rev-parse --verify "$UpstreamTag^{commit}" 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "Upstream tag not found: $UpstreamTag"
    }
    $null = & git -C $RepoRoot rev-parse --verify "$SourceRef^{commit}" 2>&1
    if ($LASTEXITCODE -ne 0) {
        throw "SourceRef is not a committed ref: $SourceRef"
    }

    # Dirty includedPaths must fail before touching the series directory.
    $dirtyCheck = Invoke-Git -GitArgs (@("diff", "--quiet", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1) -Quiet
    if ($dirtyCheck.code -ne 0) {
        $stat = Invoke-Git -GitArgs (@("diff", "--stat", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1)
        throw "Working tree has uncommitted changes in includedPaths; commit first and re-run generate-patches.ps1`n$($stat -join "`n")"
    }
    $cachedCheck = Invoke-Git -GitArgs (@("diff", "--quiet", "--cached", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1) -Quiet
    if ($cachedCheck.code -ne 0) {
        $stat = Invoke-Git -GitArgs (@("diff", "--cached", "--stat", "HEAD", "--") + $IncludedPaths) -AllowedExitCodes @(0, 1)
        throw "Index has staged changes in includedPaths; commit or unstage first`n$($stat -join "`n")"
    }
    $untrackedCheck = Invoke-Git -GitArgs (@("status", "--porcelain", "--untracked-files=all", "--") + $IncludedPaths) -Quiet
    $untrackedLines = @($untrackedCheck.output | Where-Object { $_ -and ([string]$_).Trim() })
    if ($untrackedLines.Count -gt 0) {
        throw "Untracked files exist in includedPaths; commit or remove first`n$($untrackedLines -join "`n")"
    }

    if (Test-Path -LiteralPath $SeriesDir) {
        $existing = @(Get-ChildItem -LiteralPath $SeriesDir -Force)
        if ($existing.Count -gt 0) {
            $nonPatch = @($existing | Where-Object { $_.PSIsContainer -or ($_.Name -notmatch '\.patch$') })
            if ($nonPatch.Count -gt 0) {
                throw "Refusing to delete non-patch directory contents in ${SeriesDir}: $((@($nonPatch | ForEach-Object { $_.Name })) -join ', ')"
            }
        }
        Remove-Item -LiteralPath $SeriesDir -Recurse -Force
    }
    $null = New-Item -ItemType Directory -Force -Path $SeriesDir

    $formatArgs = @("format-patch", "--no-signature", "--full-index", "--output-directory", $SeriesDir, "$UpstreamTag..$SourceRef", "--") + $IncludedPaths
    $out = Invoke-Git -GitArgs $formatArgs
    $patches = @(Get-ChildItem -LiteralPath $SeriesDir -File -Filter "*.patch" | Sort-Object Name | ForEach-Object { $_.FullName })
    if ($patches.Count -eq 0) {
        throw "git format-patch produced no patches for $UpstreamTag..$SourceRef"
    }
    $null = $out
    return $patches
}

function Write-PatchManifest {
    param(
        [string]$RepoRoot,
        [string]$UpstreamTag = "v0.7.11",
        [string]$SourceRef = "HEAD",
        [string]$SeriesDir,
        [string]$ManifestPath,
        [string[]]$PatchFiles
    )
    if (-not $RepoRoot) {
        $RepoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
    }
    if (-not $SeriesDir) {
        $seriesVersion = $UpstreamTag -replace '^v', ''
        $SeriesDir = Join-Path $RepoRoot ("patches\" + $seriesVersion)
    } elseif (-not [System.IO.Path]::IsPathRooted($SeriesDir)) {
        $SeriesDir = Join-Path $RepoRoot $SeriesDir
    }
    if (-not $ManifestPath) {
        $ManifestPath = Join-Path $RepoRoot "patches\manifest.json"
    } elseif (-not [System.IO.Path]::IsPathRooted($ManifestPath)) {
        $ManifestPath = Join-Path $RepoRoot $ManifestPath
    }

    $upstreamCommit = Resolve-Commit -Ref $UpstreamTag
    $sourceCommit = Resolve-Commit -Ref $SourceRef
    if (-not $PatchFiles) {
        $PatchFiles = @(Get-ChildItem -LiteralPath $SeriesDir -File -Filter "*.patch" | Sort-Object Name | ForEach-Object { $_.FullName })
    }
    $PatchFiles = @($PatchFiles | Sort-Object { Split-Path $_ -Leaf })

    $patchEntries = New-Object System.Collections.Generic.List[object]
    foreach ($patchPath in $PatchFiles) {
        $patchEntries.Add([ordered]@{
            file   = Split-Path $patchPath -Leaf
            sha256 = Get-PatchSha256 -PatchPath $patchPath
            subject = Get-PatchSubject -PatchPath $patchPath
        })
    }

    $seriesRel = Get-RepoRelativePath -Path $SeriesDir -Base $RepoRoot
    $matrix = New-Object System.Collections.Generic.List[object]
    $matrix.Add([ordered]@{ version = $UpstreamTag; status = "supported"; seriesDir = $seriesRel })
    if ($UpstreamTag -ne "v0.7.10") {
        $matrix.Add([ordered]@{ version = "v0.7.10"; status = "unsupported"; reason = "无对应验证基线" })
    }
    if ($UpstreamTag -ne "v0.8.0") {
        $matrix.Add([ordered]@{ version = "v0.8.0"; status = "unsupported"; reason = "需按 README 重放流程重新生成" })
    }

    $manifest = [ordered]@{
        schemaVersion      = 1
        branch             = "ours/ohos/$UpstreamTag"
        upstream           = [ordered]@{ tag = $UpstreamTag; commit = $upstreamCommit }
        sourceCommit       = $sourceCommit
        includedPaths      = $IncludedPaths
        seriesDir          = $seriesRel
        patches            = $patchEntries.ToArray()
        upstreamMatrix     = $matrix.ToArray()
        unsupportedFeatures = $UnsupportedFeatures
        upstreamDocs       = $UpstreamDocs
    }
    $manifestDir = Split-Path $ManifestPath -Parent
    if ($manifestDir) { $null = New-Item -ItemType Directory -Force -Path $manifestDir }
    [System.IO.File]::WriteAllText($ManifestPath, (($manifest | ConvertTo-Json -Depth 8) + "`n"), $Utf8NoBom)
    return $manifest
}

function Invoke-PatchGeneration {
    param(
        [string]$UpstreamTag = "v0.7.11",
        [string]$SourceRef = "HEAD",
        [string]$SeriesDir,
        [string]$ManifestPath,
        [switch]$Check,
        [string]$RepoRoot
    )
    if (-not $RepoRoot) {
        $RepoRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
    }
    if (-not $SeriesDir) {
        $seriesVersion = $UpstreamTag -replace '^v', ''
        $SeriesDir = Join-Path $RepoRoot ("patches\" + $seriesVersion)
    } elseif (-not [System.IO.Path]::IsPathRooted($SeriesDir)) {
        $SeriesDir = Join-Path $RepoRoot $SeriesDir
    }
    if (-not $ManifestPath) {
        $ManifestPath = Join-Path $RepoRoot "patches\manifest.json"
    } elseif (-not [System.IO.Path]::IsPathRooted($ManifestPath)) {
        $ManifestPath = Join-Path $RepoRoot $ManifestPath
    }

    if ($Check) {
        $differences = New-Object System.Collections.Generic.List[string]
        $dirty = $false
        $wd = & git -C $RepoRoot diff --quiet HEAD -- @IncludedPaths
        if ($LASTEXITCODE -ne 0) { $dirty = $true }
        $cached = & git -C $RepoRoot diff --quiet --cached HEAD -- @IncludedPaths
        if ($LASTEXITCODE -ne 0) { $dirty = $true }
        $untracked = @(& git -C $RepoRoot status --porcelain --untracked-files=all -- @IncludedPaths | Where-Object { $_ -and ([string]$_).Trim() })
        if ($untracked.Count -gt 0) { $dirty = $true }
        if ($dirty) { $differences.Add("working tree, index, or untracked files have uncommitted includedPaths changes") }

        if (-not (Test-Path -LiteralPath $ManifestPath)) {
            $differences.Add("manifest missing: $ManifestPath")
        } else {
            try {
                $manifest = Get-Content -Raw -LiteralPath $ManifestPath | ConvertFrom-Json
                $resolvedSource = Resolve-Commit -Ref $SourceRef
                if ([string]$manifest.sourceCommit -ne $resolvedSource) {
                    $differences.Add("sourceCommit $($manifest.sourceCommit) != resolved $resolvedSource")
                }
                $resolvedTag = Resolve-Commit -Ref $UpstreamTag
                if ([string]$manifest.upstream.commit -ne $resolvedTag) {
                    $differences.Add("upstream.commit $($manifest.upstream.commit) != resolved $resolvedTag")
                }
                $actualPatches = @()
                if (Test-Path -LiteralPath $SeriesDir) {
                    $actualPatches = @(Get-ChildItem -LiteralPath $SeriesDir -File -Filter "*.patch" | Sort-Object Name)
                }
                $expectedEntries = @($manifest.patches)
                if ($actualPatches.Count -ne $expectedEntries.Count) {
                    $differences.Add("patch count mismatch: series has $($actualPatches.Count), manifest has $($expectedEntries.Count)")
                } else {
                    for ($i = 0; $i -lt $expectedEntries.Count; $i++) {
                        $actual = $actualPatches[$i]
                        $entry = $expectedEntries[$i]
                        if ($actual.Name -ne [string]$entry.file) {
                            $differences.Add("patch name mismatch at $i`: series $($actual.Name) != manifest $($entry.file)")
                            continue
                        }
                        $sha = Get-PatchSha256 -PatchPath $actual.FullName
                        if ($sha -ne [string]$entry.sha256) {
                            $differences.Add("patch sha256 mismatch for $($actual.Name)")
                        }
                    }
                }
                $seriesRel = Get-RepoRelativePath -Path $SeriesDir -Base $RepoRoot
                if ([string]$manifest.seriesDir -ne $seriesRel) {
                    $differences.Add("seriesDir mismatch: manifest $($manifest.seriesDir) != $seriesRel")
                }
            } catch {
                $differences.Add("manifest unreadable: $($_.Exception.Message)")
            }
        }
        return [pscustomobject]@{ ok = ($differences.Count -eq 0); differences = $differences.ToArray(); manifestPath = $ManifestPath; seriesDir = $SeriesDir }
    }

    $patches = @(New-PatchSeries -RepoRoot $RepoRoot -UpstreamTag $UpstreamTag -SourceRef $SourceRef -SeriesDir $SeriesDir)
    $manifest = Write-PatchManifest -RepoRoot $RepoRoot -UpstreamTag $UpstreamTag -SourceRef $SourceRef -SeriesDir $SeriesDir -ManifestPath $ManifestPath -PatchFiles $patches
    return [pscustomobject]@{
        ok          = $true
        manifestPath = $ManifestPath
        seriesDir   = $SeriesDir
        patchCount  = $patches.Count
        manifest    = $manifest
    }
}

try {
    $result = Invoke-PatchGeneration -UpstreamTag $UpstreamTag -SourceRef $SourceRef -SeriesDir $SeriesDir -ManifestPath $ManifestPath -Check:$Check -RepoRoot $RepoRoot
    if (-not $result.ok) {
        foreach ($diff in $result.differences) { Write-Host "DIFF: $diff" -ForegroundColor Red }
        Write-Host "Patch artifacts are not current; re-run generate-patches.ps1 after committing." -ForegroundColor Red
        exit 1
    }
    if ($Check) {
        Write-Host "Patch artifacts are up to date: $($result.manifestPath)" -ForegroundColor Green
    } else {
        Write-Host "Generated $($result.patchCount) patches in $($result.seriesDir); manifest: $($result.manifestPath)" -ForegroundColor Green
    }
    exit 0
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message) -ForegroundColor Red
    exit 1
}
