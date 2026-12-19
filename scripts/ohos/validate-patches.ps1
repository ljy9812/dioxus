<#
.SYNOPSIS
    Validate the OHOS patch manifest, workspace freshness, and replayability.

.DESCRIPTION
    Implements p8 design D4 validation:
      Test-PatchManifest   manifest schema, hashes, series consistency, docs
      Test-PatchFreshness working tree/index clean on includedPaths and HEAD
                           matches manifest.sourceCommit on includedPaths
      Test-PatchReplay     detached worktree at upstream tag + git am --3way
                           --empty=drop, then diff against sourceCommit
      Invoke-PatchValidation orchestrates the checks (CheckOnly skips replay)

.PARAMETER CheckOnly
    Run manifest + freshness checks only (skip worktree replay).

.PARAMETER RepoRoot
    Repository root. Default: two directories above this script.

.PARAMETER ManifestPath
    Manifest path. Default: <RepoRoot>/patches/manifest.json.

.PARAMETER SelfTest
    Run built-in negative/positive self tests in a temporary git repository.
#>
[CmdletBinding()]
param(
    [switch]$CheckOnly,
    [string]$RepoRoot,
    [string]$ManifestPath,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
if (-not $RepoRoot) {
    $RepoRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
}
if (Test-Path -LiteralPath $RepoRoot) {
    $RepoRoot = (Resolve-Path -LiteralPath $RepoRoot).Path
}
if (-not $ManifestPath) {
    $ManifestPath = Join-Path $RepoRoot "patches\manifest.json"
} elseif (-not [System.IO.Path]::IsPathRooted($ManifestPath)) {
    $ManifestPath = Join-Path $RepoRoot $ManifestPath
}
$IncludedPathsExpected = @("Cargo.toml", "Cargo.lock", ".gitignore", "packages", "examples")

function Invoke-GitQuiet {
    param(
        [Parameter(Mandatory = $true)][string[]]$GitArgs,
        [string]$WorkDir = $RepoRoot,
        [int[]]$AllowedExitCodes = @(0)
    )
    $oldEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $output = & git -C $WorkDir @GitArgs 2>&1 | ForEach-Object { $_.ToString() }
        $code = $LASTEXITCODE
    } finally {
        $ErrorActionPreference = $oldEap
    }
    return [pscustomobject]@{ code = $code; output = @($output); allowed = ($AllowedExitCodes -contains $code) }
}

function Resolve-Commit {
    param([string]$Repo, [string]$Ref)
    $r = Invoke-GitQuiet -GitArgs @("rev-parse", "--verify", "$Ref^{commit}") -WorkDir $Repo
    if ($r.code -ne 0) { return $null }
    $first = @($r.output) | Select-Object -First 1
    if (-not $first) { return $null }
    return $first.Trim()
}

function Get-Sha256 {
    param([string]$Path)
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}

function Get-PatchesDir {
    param([string]$Manifest)
    return (Split-Path $Manifest -Parent)
}

function Test-PatchManifest {
    param(
        [string]$RepoRoot = $RepoRoot,
        [string]$ManifestPath = $ManifestPath
    )
    $errors = New-Object System.Collections.Generic.List[string]

    if (-not (Test-Path -LiteralPath $ManifestPath)) {
        $errors.Add("manifest missing: $ManifestPath")
        return $errors.ToArray()
    }
    $manifest = $null
    try {
        $manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath $ManifestPath | ConvertFrom-Json
    } catch {
        $errors.Add("manifest JSON parse failed: $($_.Exception.Message)")
        return $errors.ToArray()
    }
    if ($null -eq $manifest) {
        $errors.Add("manifest is empty")
        return $errors.ToArray()
    }

    $schemaVersion = $manifest.schemaVersion
    if ($null -eq $schemaVersion -or [int]$schemaVersion -ne 1) {
        $errors.Add("schemaVersion must be 1 (got '$schemaVersion')")
    }

    $branch = [string]$manifest.branch
    if ($branch -notmatch '^ours/ohos/v\d+\.\d+\.\d+$') {
        $errors.Add("branch must match ours/ohos/vX.Y.Z (got '$branch')")
    }

    $upstreamTag = ""
    $upstreamCommit = ""
    if ($null -eq $manifest.upstream) {
        $errors.Add("upstream object missing")
    } else {
        $upstreamTag = [string]$manifest.upstream.tag
        $upstreamCommit = [string]$manifest.upstream.commit
        if (-not $upstreamTag) {
            $errors.Add("upstream.tag missing")
        } else {
            $resolvedTag = Resolve-Commit -Repo $RepoRoot -Ref $upstreamTag
            if (-not $resolvedTag) {
                $errors.Add("upstream tag not found in repo: $upstreamTag")
            } elseif ($resolvedTag -ne $upstreamCommit) {
                $errors.Add("upstream.commit '$upstreamCommit' != git rev-parse $upstreamTag = '$resolvedTag'")
            }
        }
        if (-not $upstreamCommit) {
            $errors.Add("upstream.commit missing")
        }
    }

    $sourceCommit = [string]$manifest.sourceCommit
    if ($sourceCommit -notmatch '^[0-9a-f]{40}$') {
        $errors.Add("sourceCommit must be a 40-char lowercase sha (got '$sourceCommit')")
    } else {
        $resolvedSource = Resolve-Commit -Repo $RepoRoot -Ref $sourceCommit
        if (-not $resolvedSource) {
            $errors.Add("sourceCommit does not exist in repo: $sourceCommit")
        }
    }

    $included = @()
    if ($null -ne $manifest.includedPaths) {
        $included = @($manifest.includedPaths | ForEach-Object { [string]$_ })
    }
    if (($included -join '|') -ne ($IncludedPathsExpected -join '|')) {
        $errors.Add("includedPaths must be exactly [$($IncludedPathsExpected -join ', ')] (got [$($included -join ', ')])")
    }

    $seriesRel = [string]$manifest.seriesDir
    if (-not $seriesRel) {
        $errors.Add("seriesDir missing")
    }
    $seriesDir = $null
    if ($seriesRel) {
        if ([System.IO.Path]::IsPathRooted($seriesRel)) {
            $seriesDir = $seriesRel
        } else {
            $seriesDir = Join-Path $RepoRoot ($seriesRel -replace '/', '\')
        }
        if (-not (Test-Path -LiteralPath $seriesDir -PathType Container)) {
            $errors.Add("seriesDir does not exist: $seriesRel")
        }
    }

    $patchEntries = @()
    if ($null -eq $manifest.patches) {
        $errors.Add("patches missing")
    } else {
        $patchEntries = @($manifest.patches)
    }
    if ($patchEntries.Count -eq 0) {
        $errors.Add("patches must be non-empty")
    } else {
        $manifestNames = New-Object System.Collections.Generic.List[string]
        for ($i = 0; $i -lt $patchEntries.Count; $i++) {
            $entry = $patchEntries[$i]
            $file = [string]$entry.file
            $sha = [string]$entry.sha256
            $subject = [string]$entry.subject
            $manifestNames.Add($file)
            $expectedPrefix = ('{0:D4}-' -f ($i + 1))
            if (-not $file.StartsWith($expectedPrefix)) {
                $errors.Add("patches[$i].file '$file' does not start with $expectedPrefix (ascending contiguous numbering required)")
            }
            if ($sha -notmatch '^[0-9a-f]{64}$') {
                $errors.Add("patches[$i].sha256 must be 64 lowercase hex chars (got '$sha')")
            }
            if (-not $subject) {
                $errors.Add("patches[$i].subject is empty for $file")
            }
            if ($seriesDir) {
                $patchPath = Join-Path $seriesDir $file
                if (-not (Test-Path -LiteralPath $patchPath -PathType Leaf)) {
                    $errors.Add("patch file missing in series dir: $file")
                } else {
                    $actualSha = Get-Sha256 -Path $patchPath
                    if ($actualSha -ne $sha) {
                        $errors.Add("sha256 mismatch for ${file}: manifest=$sha actual=$actualSha")
                    }
                }
            }
        }
        $sortedManifest = @($manifestNames | Sort-Object)
        if (($manifestNames -join '|') -ne ($sortedManifest -join '|')) {
            $errors.Add("patches order is not ascending by file name")
        }
        if ($seriesDir -and (Test-Path -LiteralPath $seriesDir -PathType Container)) {
            $actualFiles = @(Get-ChildItem -LiteralPath $seriesDir -File -Filter "*.patch" | Sort-Object Name | ForEach-Object { $_.Name })
            if (($actualFiles -join '|') -ne ($sortedManifest -join '|')) {
                $errors.Add("series directory patch files do not match manifest (manifest=[$($sortedManifest -join ', ')] actual=[$($actualFiles -join ', ')])")
            }
        }
    }

    $matrix = @()
    if ($null -eq $manifest.upstreamMatrix) {
        $errors.Add("upstreamMatrix missing")
    } else {
        $matrix = @($manifest.upstreamMatrix)
    }
    foreach ($row in $matrix) {
        if (-not [string]$row.status) {
            $errors.Add("upstreamMatrix row '$($row.version)' missing status")
        }
    }
    $findMatrix = {
        param([scriptblock]$Predicate)
        foreach ($row in $matrix) {
            if (& $Predicate ([string]$row.version)) { return $row }
        }
        return $null
    }
    $v711 = & $findMatrix { param($v) $v -eq "v0.7.11" }
    if ($null -eq $v711 -or [string]$v711.status -ne "supported") {
        $errors.Add("upstreamMatrix must contain v0.7.11 with status supported")
    }
    $v710 = & $findMatrix { param($v) $v -eq "v0.7.10" }
    if ($null -eq $v710 -or [string]$v710.status -ne "unsupported") {
        $errors.Add("upstreamMatrix must contain v0.7.10 with status unsupported")
    }
    $v80 = & $findMatrix { param($v) $v -eq "v0.8.0" -or $v -like "v0.8*" }
    if ($null -eq $v80 -or [string]$v80.status -ne "unsupported") {
        $errors.Add("upstreamMatrix must contain v0.8.0 (or v0.8.x) with status unsupported")
    }

    $features = @()
    if ($null -ne $manifest.unsupportedFeatures) {
        $features = @($manifest.unsupportedFeatures | ForEach-Object { [string]$_ })
    }
    if ($features -notcontains "rwh_04") {
        $errors.Add("unsupportedFeatures must contain rwh_04")
    }
    if ($features -notcontains "rwh_05") {
        $errors.Add("unsupportedFeatures must contain rwh_05")
    }

    $docs = @()
    if ($null -eq $manifest.upstreamDocs -or @($manifest.upstreamDocs).Count -eq 0) {
        $errors.Add("upstreamDocs missing or empty")
    } else {
        $docs = @($manifest.upstreamDocs | ForEach-Object { [string]$_ })
        foreach ($doc in $docs) {
            $docPath = if ([System.IO.Path]::IsPathRooted($doc)) { $doc } else { Join-Path $RepoRoot ($doc -replace '/', '\') }
            if (-not (Test-Path -LiteralPath $docPath -PathType Leaf)) {
                $errors.Add("upstreamDocs file missing: $doc")
            }
        }
    }

    $patchesDir = Get-PatchesDir -Manifest $ManifestPath
    foreach ($required in @("README.md", "UPSTREAM_MATRIX.md")) {
        $requiredPath = Join-Path $patchesDir $required
        if (-not (Test-Path -LiteralPath $requiredPath -PathType Leaf)) {
            $errors.Add("patches/$required missing")
        }
    }

    return $errors.ToArray()
}

function Test-PatchFreshness {
    param(
        [string]$RepoRoot = $RepoRoot,
        [string]$ManifestPath = $ManifestPath
    )
    $errors = New-Object System.Collections.Generic.List[string]
    if (-not (Test-Path -LiteralPath $ManifestPath)) {
        $errors.Add("manifest missing: $ManifestPath")
        return $errors.ToArray()
    }
    $manifest = $null
    try {
        $manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath $ManifestPath | ConvertFrom-Json
    } catch {
        $errors.Add("manifest JSON parse failed: $($_.Exception.Message)")
        return $errors.ToArray()
    }
    $paths = @(@($manifest.includedPaths) | ForEach-Object { [string]$_ })
    if ($paths.Count -eq 0) { $paths = $IncludedPathsExpected }

    $wd = Invoke-GitQuiet -GitArgs (@("diff", "--quiet", "HEAD", "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0, 1)
    if ($wd.code -eq 1) {
        $stat = Invoke-GitQuiet -GitArgs (@("diff", "--stat", "HEAD", "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0, 1)
        $errors.Add("working tree has uncommitted includedPaths changes:`n$(@($stat.output) -join "`n")")
    } elseif ($wd.code -ne 0) {
        $errors.Add("git diff failed in ${RepoRoot}: $(@($wd.output) -join ' ')")
    }
    $cached = Invoke-GitQuiet -GitArgs (@("diff", "--quiet", "--cached", "HEAD", "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0, 1)
    if ($cached.code -eq 1) {
        $stat = Invoke-GitQuiet -GitArgs (@("diff", "--cached", "--stat", "HEAD", "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0, 1)
        $errors.Add("index has staged includedPaths changes:`n$(@($stat.output) -join "`n")")
    } elseif ($cached.code -ne 0) {
        $errors.Add("git diff --cached failed in ${RepoRoot}: $(@($cached.output) -join ' ')")
    }
    $untracked = Invoke-GitQuiet -GitArgs (@("status", "--porcelain", "--untracked-files=all", "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0)
    $untrackedLines = @($untracked.output | Where-Object { $_ -and ([string]$_).Trim() })
    if ($untracked.code -ne 0) {
        $errors.Add("git status failed in ${RepoRoot}: $(@($untracked.output) -join ' ')")
    } elseif ($untrackedLines.Count -gt 0) {
        $errors.Add("untracked files exist in includedPaths:`n$($untrackedLines -join "`n")")
    }
    $sourceCommit = [string]$manifest.sourceCommit
    if (-not $sourceCommit) {
        $errors.Add("manifest.sourceCommit missing")
    } else {
        $srcDiff = Invoke-GitQuiet -GitArgs (@("diff", "--quiet", "HEAD", $sourceCommit, "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0, 1)
        if ($srcDiff.code -eq 1) {
            $stat = Invoke-GitQuiet -GitArgs (@("diff", "--stat", "HEAD", $sourceCommit, "--") + $paths) -WorkDir $RepoRoot -AllowedExitCodes @(0, 1)
            $errors.Add("workspace differs from manifest.sourceCommit $sourceCommit on includedPaths (stale manifest):`n$(@($stat.output) -join "`n")")
        } elseif ($srcDiff.code -ne 0) {
            $errors.Add("git diff HEAD <sourceCommit> failed: $(@($srcDiff.output) -join ' ')")
        }
    }
    return $errors.ToArray()
}

function Test-PatchReplay {
    param(
        [string]$RepoRoot = $RepoRoot,
        [string]$ManifestPath = $ManifestPath
    )
    $errors = New-Object System.Collections.Generic.List[string]
    if (-not (Test-Path -LiteralPath $ManifestPath)) {
        $errors.Add("manifest missing: $ManifestPath")
        return $errors.ToArray()
    }
    $manifest = $null
    try {
        $manifest = Get-Content -Raw -Encoding UTF8 -LiteralPath $ManifestPath | ConvertFrom-Json
    } catch {
        $errors.Add("manifest JSON parse failed: $($_.Exception.Message)")
        return $errors.ToArray()
    }
    $upstreamTag = [string]$manifest.upstream.tag
    $sourceCommit = [string]$manifest.sourceCommit
    $paths = @(@($manifest.includedPaths) | ForEach-Object { [string]$_ })
    if ($paths.Count -eq 0) { $paths = $IncludedPathsExpected }
    $seriesRel = [string]$manifest.seriesDir
    $seriesDir = if ([System.IO.Path]::IsPathRooted($seriesRel)) { $seriesRel } else { Join-Path $RepoRoot ($seriesRel -replace '/', '\') }
    $patchFiles = @()
    if ($null -ne $manifest.patches) {
        foreach ($entry in @($manifest.patches)) {
            $patchFiles += (Join-Path $seriesDir ([string]$entry.file))
        }
    }
    if ($patchFiles.Count -eq 0) {
        $errors.Add("manifest has no patches to replay")
        return $errors.ToArray()
    }
    foreach ($p in $patchFiles) {
        if (-not (Test-Path -LiteralPath $p -PathType Leaf)) {
            $errors.Add("patch file missing for replay: $p")
        }
    }
    if ($errors.Count -gt 0) { return $errors.ToArray() }

    $tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("ohos-patch-replay-" + [guid]::NewGuid().ToString("N"))
    $added = $false
    $ok = $false
    try {
        $add = Invoke-GitQuiet -GitArgs @("worktree", "add", "--detach", $tmp, $upstreamTag) -WorkDir $RepoRoot
        if ($add.code -ne 0) {
            $errors.Add("git worktree add at $upstreamTag failed: $(@($add.output) -join ' ')")
            return $errors.ToArray()
        }
        $added = $true

        $oldAuthorName = $env:GIT_AUTHOR_NAME
        $oldAuthorEmail = $env:GIT_AUTHOR_EMAIL
        $oldCommitterName = $env:GIT_COMMITTER_NAME
        $oldCommitterEmail = $env:GIT_COMMITTER_EMAIL
        $env:GIT_AUTHOR_NAME = "OHOS Patch Validation"
        $env:GIT_AUTHOR_EMAIL = "ohos-patch-validation@example.invalid"
        $env:GIT_COMMITTER_NAME = "OHOS Patch Validation"
        $env:GIT_COMMITTER_EMAIL = "ohos-patch-validation@example.invalid"
        try {
            $amArgs = @("am", "--3way", "--empty=drop") + $patchFiles
            $am = Invoke-GitQuiet -GitArgs $amArgs -WorkDir $tmp -AllowedExitCodes @(0)
            if ($am.code -ne 0) {
                $errors.Add("git am --3way --empty=drop failed in kept worktree ${tmp}:`n$(@($am.output) -join "`n")")
                $current = Invoke-GitQuiet -GitArgs @("am", "--show-current-patch") -WorkDir $tmp -AllowedExitCodes @(0)
                Write-Host "--- git am --show-current-patch (failed patch in $tmp) ---" -ForegroundColor Yellow
                Write-Host (@($current.output) -join "`n")
                return $errors.ToArray()
            }
        } finally {
            $env:GIT_AUTHOR_NAME = $oldAuthorName
            $env:GIT_AUTHOR_EMAIL = $oldAuthorEmail
            $env:GIT_COMMITTER_NAME = $oldCommitterName
            $env:GIT_COMMITTER_EMAIL = $oldCommitterEmail
        }

        $diff = Invoke-GitQuiet -GitArgs (@("diff", "--quiet", "HEAD", $sourceCommit, "--") + $paths) -WorkDir $tmp -AllowedExitCodes @(0, 1)
        if ($diff.code -eq 1) {
            $stat = Invoke-GitQuiet -GitArgs (@("diff", "--stat", "HEAD", $sourceCommit, "--") + $paths) -WorkDir $tmp -AllowedExitCodes @(0, 1)
            $errors.Add("replayed tree differs from sourceCommit $sourceCommit on includedPaths:`n$(@($stat.output) -join "`n")")
        } elseif ($diff.code -ne 0) {
            $errors.Add("replayed git diff failed: $(@($diff.output) -join ' ')")
        }
        $ok = ($errors.Count -eq 0)
        return $errors.ToArray()
    } finally {
        if ($added -and $ok) {
            $remove = Invoke-GitQuiet -GitArgs @("worktree", "remove", "--force", $tmp) -WorkDir $RepoRoot -AllowedExitCodes @(0)
            if ($remove.code -ne 0) {
                Write-Host "WARNING: failed to remove replay worktree ${tmp}: $(@($remove.output) -join ' ')" -ForegroundColor Yellow
            }
        } elseif ($added) {
            Write-Host "Replay worktree kept for diagnosis: $tmp" -ForegroundColor Yellow
        }
    }
}

function Invoke-PatchValidation {
    param(
        [switch]$CheckOnly,
        [string]$RepoRoot = $RepoRoot,
        [string]$ManifestPath = $ManifestPath
    )
    $result = [ordered]@{
        ok              = $false
        manifestErrors  = @()
        freshnessErrors = @()
        replayErrors    = @()
        errors          = @()
    }
    $result.manifestErrors = @(Test-PatchManifest -RepoRoot $RepoRoot -ManifestPath $ManifestPath)
    $result.freshnessErrors = @(Test-PatchFreshness -RepoRoot $RepoRoot -ManifestPath $ManifestPath)
    if (-not $CheckOnly) {
        $result.replayErrors = @(Test-PatchReplay -RepoRoot $RepoRoot -ManifestPath $ManifestPath)
    }
    $all = @()
    $all += @($result.manifestErrors)
    $all += @($result.freshnessErrors)
    $all += @($result.replayErrors)
    $result.errors = $all
    $result.ok = ($all.Count -eq 0)
    return [pscustomobject]$result
}

function Invoke-SelfTest {
    $tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("ohos-validate-selftest-" + [guid]::NewGuid().ToString("N"))
    $oldEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $null = New-Item -ItemType Directory -Force -Path $tempRoot
        & git -C $tempRoot init -q 2>&1 | Out-Null
        & git -C $tempRoot config user.email "selftest@example.invalid" 2>&1 | Out-Null
        & git -C $tempRoot config user.name "OHOS SelfTest" 2>&1 | Out-Null
        & git -C $tempRoot config core.autocrlf false 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "git init failed" }
        foreach ($f in @("Cargo.toml", "Cargo.lock", ".gitignore")) {
            [System.IO.File]::WriteAllText((Join-Path $tempRoot $f), "selftest $f`n", (New-Object System.Text.UTF8Encoding($false)))
        }
        $null = New-Item -ItemType Directory -Force -Path (Join-Path $tempRoot "packages")
        $null = New-Item -ItemType Directory -Force -Path (Join-Path $tempRoot "examples")
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "packages\a.txt"), "a`n", (New-Object System.Text.UTF8Encoding($false)))
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "examples\b.txt"), "b`n", (New-Object System.Text.UTF8Encoding($false)))
        $null = New-Item -ItemType Directory -Force -Path (Join-Path $tempRoot "patches\v0.7.11")
        $null = New-Item -ItemType Directory -Force -Path (Join-Path $tempRoot "patches\upstream")
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "patches\README.md"), "# readme`n", (New-Object System.Text.UTF8Encoding($false)))
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "patches\UPSTREAM_MATRIX.md"), "# matrix`n", (New-Object System.Text.UTF8Encoding($false)))
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "patches\upstream\tao-wry-ability.md"), "# tao`n", (New-Object System.Text.UTF8Encoding($false)))
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "patches\upstream\rwh-04-05.md"), "# rwh`n", (New-Object System.Text.UTF8Encoding($false)))
        $patchName = "0001-demo.patch"
        $patchPath = Join-Path $tempRoot ("patches\v0.7.11\" + $patchName)
        [System.IO.File]::WriteAllText($patchPath, "From 0000000000000000000000000000000000000000 Mon Sep 17 00:00:00 2001`nSubject: [PATCH] demo`n`n---`n", (New-Object System.Text.UTF8Encoding($false)))

        & git -C $tempRoot add -A 2>&1 | Out-Null
        & git -C $tempRoot commit -q -m "selftest base" 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "git commit failed" }
        & git -C $tempRoot tag v0.7.11 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "git tag failed" }
        $commit = (& git -C $tempRoot rev-parse HEAD).Trim().ToString()

        $manifestPath = Join-Path $tempRoot "patches\manifest.json"
        $manifest = [ordered]@{
            schemaVersion      = 1
            branch             = "ours/ohos/v0.7.11"
            upstream           = [ordered]@{ tag = "v0.7.11"; commit = $commit }
            sourceCommit       = $commit
            includedPaths      = $IncludedPathsExpected
            seriesDir          = "patches/v0.7.11"
            patches            = @([ordered]@{ file = $patchName; sha256 = (Get-Sha256 -Path $patchPath); subject = "demo" })
            upstreamMatrix     = @(
                [ordered]@{ version = "v0.7.11"; status = "supported"; seriesDir = "patches/v0.7.11" },
                [ordered]@{ version = "v0.7.10"; status = "unsupported"; reason = "no verified baseline" },
                [ordered]@{ version = "v0.8.0"; status = "unsupported"; reason = "replay and regenerate" }
            )
            unsupportedFeatures = @("rwh_04", "rwh_05")
            upstreamDocs       = @("patches/upstream/tao-wry-ability.md", "patches/upstream/rwh-04-05.md")
        }
        [System.IO.File]::WriteAllText($manifestPath, (($manifest | ConvertTo-Json -Depth 8) + "`n"), (New-Object System.Text.UTF8Encoding($false)))

        function Save-Manifest { param($m) [System.IO.File]::WriteAllText($manifestPath, (($m | ConvertTo-Json -Depth 8) + "`n"), (New-Object System.Text.UTF8Encoding($false))) }
        function Reset-Manifest {
            $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
            $m.schemaVersion = 1
            $m.branch = "ours/ohos/v0.7.11"
            $m.upstream.tag = "v0.7.11"
            $m.upstream.commit = $commit
            $m.sourceCommit = $commit
            $m.patches = @([pscustomobject]@{ file = $patchName; sha256 = (Get-Sha256 -Path $patchPath); subject = "demo" })
            $m.unsupportedFeatures = @("rwh_04", "rwh_05")
            $m.upstreamDocs = @("patches/upstream/tao-wry-ability.md", "patches/upstream/rwh-04-05.md")
            Save-Manifest $m
        }

        $base = @(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath)
        if ($base.Count -ne 0) { throw "selftest baseline manifest errors: $($base -join '; ')" }

        # Tampered sha256
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.patches[0].sha256 = ("0" * 64)
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected sha mismatch error" }
        Reset-Manifest

        # Missing patch file
        Remove-Item -LiteralPath $patchPath
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected missing patch error" }
        [System.IO.File]::WriteAllText($patchPath, "From 0000000000000000000000000000000000000000 Mon Sep 17 00:00:00 2001`nSubject: [PATCH] demo`n`n---`n", (New-Object System.Text.UTF8Encoding($false)))
        Reset-Manifest

        # Extra patch file
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "patches\v0.7.11\0002-extra.patch"), "x`n", (New-Object System.Text.UTF8Encoding($false)))
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected extra patch error" }
        Remove-Item -LiteralPath (Join-Path $tempRoot "patches\v0.7.11\0002-extra.patch")

        # Missing rwh_04
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.unsupportedFeatures = @("rwh_05")
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected missing rwh_04 error" }
        Reset-Manifest

        # Missing rwh_05
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.unsupportedFeatures = @("rwh_04")
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected missing rwh_05 error" }
        Reset-Manifest

        # Missing upstreamDocs
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.upstreamDocs = @()
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected missing upstreamDocs error" }
        Reset-Manifest

        # Invalid branch
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.branch = "ohos/v0.7.11"
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected invalid branch error" }
        Reset-Manifest

        # Stale/nonexistent sourceCommit
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.sourceCommit = ("0" * 40)
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected stale sourceCommit error" }
        Reset-Manifest

        # Missing README
        Rename-Item -LiteralPath (Join-Path $tempRoot "patches\README.md") -NewName "README.bak"
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected missing README error" }
        Rename-Item -LiteralPath (Join-Path $tempRoot "patches\README.bak") -NewName "README.md"

        # Missing UPSTREAM_MATRIX
        Rename-Item -LiteralPath (Join-Path $tempRoot "patches\UPSTREAM_MATRIX.md") -NewName "UPSTREAM_MATRIX.bak"
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected missing UPSTREAM_MATRIX error" }
        Rename-Item -LiteralPath (Join-Path $tempRoot "patches\UPSTREAM_MATRIX.bak") -NewName "UPSTREAM_MATRIX.md"

        # Wrong schemaVersion
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.schemaVersion = 2
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected schemaVersion error" }
        Reset-Manifest

        # Wrong upstream.commit
        $m = Get-Content -Raw -Encoding UTF8 -LiteralPath $manifestPath | ConvertFrom-Json
        $m.upstream.commit = ("1" * 40)
        Save-Manifest $m
        if (@(Test-PatchManifest -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected upstream commit error" }
        Reset-Manifest

        # Freshness clean
        $freshErrors = @(Test-PatchFreshness -RepoRoot $tempRoot -ManifestPath $manifestPath)
        if ($freshErrors.Count -ne 0) { throw "expected clean freshness: $($freshErrors -join '; ')" }
        # Freshness dirty working tree
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "packages\a.txt"), "dirty`n", (New-Object System.Text.UTF8Encoding($false)))
        if (@(Test-PatchFreshness -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected dirty freshness error" }
        & git -C $tempRoot checkout -- packages/a.txt 2>&1 | Out-Null

        # Freshness untracked file inside includedPaths
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "packages\untracked.txt"), "x`n", (New-Object System.Text.UTF8Encoding($false)))
        if (@(Test-PatchFreshness -RepoRoot $tempRoot -ManifestPath $manifestPath).Count -eq 0) { throw "expected untracked freshness error" }
        Remove-Item -LiteralPath (Join-Path $tempRoot "packages\untracked.txt") -Force

        # Replay positive: produce a real patch series on top of the tag and
        # verify git am --3way reproduces sourceCommit and cleans its worktree.
        [System.IO.File]::WriteAllText((Join-Path $tempRoot "packages\a.txt"), "replay change`n", (New-Object System.Text.UTF8Encoding($false)))
        & git -C $tempRoot add packages/a.txt 2>&1 | Out-Null
        & git -C $tempRoot commit -q -m "replay change" 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "replay commit failed" }
        $replayCommit = (& git -C $tempRoot rev-parse HEAD).Trim().ToString()
        $replaySeriesRel = "patches/v0.7.11-replay"
        $replaySeries = Join-Path $tempRoot ($replaySeriesRel -replace '/', '\')
        $null = New-Item -ItemType Directory -Force -Path $replaySeries
        $null = & git -C $tempRoot format-patch --no-signature --full-index --output-directory $replaySeries "v0.7.11..HEAD" -- @IncludedPathsExpected 2>&1
        if ($LASTEXITCODE -ne 0) { throw "replay format-patch failed" }
        $replayPatch = @(Get-ChildItem -LiteralPath $replaySeries -File -Filter "*.patch" | Sort-Object Name | Select-Object -First 1)
        if ($replayPatch.Count -ne 1) { throw "replay format-patch produced no patch" }
        $replayManifest = [ordered]@{
            schemaVersion      = 1
            branch             = "ours/ohos/v0.7.11"
            upstream           = [ordered]@{ tag = "v0.7.11"; commit = $commit }
            sourceCommit       = $replayCommit
            includedPaths      = $IncludedPathsExpected
            seriesDir          = $replaySeriesRel
            patches            = @([ordered]@{ file = $replayPatch[0].Name; sha256 = (Get-Sha256 -Path $replayPatch[0].FullName); subject = "replay change" })
            upstreamMatrix     = @(
                [ordered]@{ version = "v0.7.11"; status = "supported"; seriesDir = $replaySeriesRel },
                [ordered]@{ version = "v0.7.10"; status = "unsupported"; reason = "no verified baseline" },
                [ordered]@{ version = "v0.8.0"; status = "unsupported"; reason = "replay and regenerate" }
            )
            unsupportedFeatures = @("rwh_04", "rwh_05")
            upstreamDocs       = @("patches/upstream/tao-wry-ability.md", "patches/upstream/rwh-04-05.md")
        }
        $replayManifestPath = Join-Path $tempRoot "patches\manifest-replay.json"
        [System.IO.File]::WriteAllText($replayManifestPath, (($replayManifest | ConvertTo-Json -Depth 8) + "`n"), (New-Object System.Text.UTF8Encoding($false)))
        $replayErrors = @(Test-PatchReplay -RepoRoot $tempRoot -ManifestPath $replayManifestPath)
        if ($replayErrors.Count -ne 0) { throw "replay positive failed: $($replayErrors -join '; ')" }
        $worktrees = @(& git -C $tempRoot worktree list --porcelain | Where-Object { $_ -like "worktree *" })
        if ($worktrees.Count -ne 1) { throw "replay worktree was not cleaned up (found $($worktrees.Count))" }

        # Replay negative: a broken patch must fail and keep its failing worktree
        # for diagnosis; remove that worktree explicitly afterwards.
        [System.IO.File]::WriteAllText($replayPatch[0].FullName, "not a valid patch`n", (New-Object System.Text.UTF8Encoding($false)))
        $badReplayErrors = @(Test-PatchReplay -RepoRoot $tempRoot -ManifestPath $replayManifestPath)
        if ($badReplayErrors.Count -eq 0) { throw "expected replay failure for broken patch" }
        $keptMatch = [regex]::Match(($badReplayErrors -join "`n"), 'kept worktree ([^:\r\n]+)')
        if ($keptMatch.Success) {
            $kept = $keptMatch.Groups[1].Value.Trim()
            $null = & git -C $tempRoot worktree remove --force $kept 2>&1
            if (Test-Path -LiteralPath $kept) { Remove-Item -LiteralPath $kept -Recurse -Force -ErrorAction SilentlyContinue }
        }

        Write-Host "SelfTest passed: validate-patches" -ForegroundColor Green
        return $true
    } finally {
        $ErrorActionPreference = "Continue"
        if (Test-Path -LiteralPath $tempRoot) {
            $mainNorm = [System.IO.Path]::GetFullPath($tempRoot).TrimEnd('\', '/')
            $wtLines = @(& git -C $tempRoot worktree list --porcelain 2>$null | Where-Object { $_ -like "worktree *" })
            foreach ($line in $wtLines) {
                $wtPath = $line.Substring("worktree ".Length).Trim()
                $wtNorm = try { [System.IO.Path]::GetFullPath($wtPath).TrimEnd('\', '/') } catch { $wtPath }
                if ($wtNorm -ne $mainNorm) {
                    $null = & git -C $tempRoot worktree remove --force $wtPath 2>&1
                    if (Test-Path -LiteralPath $wtPath) { Remove-Item -LiteralPath $wtPath -Recurse -Force -ErrorAction SilentlyContinue }
                }
            }
            & git -C $tempRoot worktree prune 2>&1 | Out-Null
            Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
        }
        $ErrorActionPreference = $oldEap
    }
}

if ($SelfTest) {
    try {
        $null = Invoke-SelfTest
        exit 0
    } catch {
        Write-Host ("SelfTest FAILED: " + $_.Exception.Message) -ForegroundColor Red
        exit 1
    }
}

$result = Invoke-PatchValidation -CheckOnly:$CheckOnly -RepoRoot $RepoRoot -ManifestPath $ManifestPath
if ($result.ok) {
    Write-Host ("Patch validation passed" + $(if ($CheckOnly) { " (manifest + freshness)" } else { " (manifest + freshness + replay)" }) + ": $ManifestPath") -ForegroundColor Green
    exit 0
}
foreach ($e in @($result.manifestErrors)) { Write-Host "MANIFEST ERROR: $e" -ForegroundColor Red }
foreach ($e in @($result.freshnessErrors)) { Write-Host "FRESHNESS ERROR: $e" -ForegroundColor Red }
foreach ($e in @($result.replayErrors)) { Write-Host "REPLAY ERROR: $e" -ForegroundColor Red }
exit 1
