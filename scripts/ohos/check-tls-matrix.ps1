<#
.SYNOPSIS
    Verify the OHOS TLS dependency matrix via cargo tree feature output.

.DESCRIPTION
    Implements the p8 TLS matrix checks (design D2):
      - OHOS desktop: tungstenite rustls-tls-webpki-roots + rustls ring, no
        native-tls/openssl-sys
      - OHOS devtools: tungstenite rustls-tls-webpki-roots, no native-tls/openssl-sys
      - host desktop: tungstenite native-tls
      - Android desktop: no tungstenite native-tls / rustls features

.PARAMETER Target
    OHOS target triple. Default: aarch64-unknown-linux-ohos.

.PARAMETER WorkspaceRoot
    Dioxus workspace root. Default: two directories above this script.

.PARAMETER SelfTest
    Run synthetic positive/negative checks and exit.
#>
[CmdletBinding()]
param(
    [string]$Target = "aarch64-unknown-linux-ohos",
    [string]$WorkspaceRoot,
    [switch]$SelfTest
)

$ErrorActionPreference = "Stop"

$ScriptDir = $PSScriptRoot
if (-not $WorkspaceRoot) {
    $WorkspaceRoot = Split-Path (Split-Path $ScriptDir -Parent) -Parent
}

function Test-TreeFeatureExpectations {
    param(
        [string[]]$TreeLines,
        [string[]]$RequiredFeatures = @(),
        [string[]]$ForbiddenFeatures = @(),
        [string[]]$ForbiddenPackages = @(),
        [string]$Name = "tree"
    )
    $errors = New-Object System.Collections.Generic.List[string]
    $text = ($TreeLines -join "`n")

    foreach ($feature in $RequiredFeatures) {
        if (-not $text.Contains($feature)) {
            $errors.Add("${Name}: missing required feature '$feature'")
        }
    }
    foreach ($feature in $ForbiddenFeatures) {
        if ($text.Contains($feature)) {
            $errors.Add("${Name}: forbidden feature present '$feature'")
        }
    }
    foreach ($package in $ForbiddenPackages) {
        if ($text.Contains($package)) {
            $errors.Add("${Name}: forbidden package present '$package'")
        }
    }
    return $errors.ToArray()
}

function Invoke-TlsTreeQuery {
    param(
        [Parameter(Mandatory = $true)][string]$Name,
        [Parameter(Mandatory = $true)][string]$Package,
        [string[]]$CargoArgs = @()
    )
    $args = @("tree", "-p", $Package) + $CargoArgs
    $output = & cargo @args 2>&1 | ForEach-Object { $_.ToString() }
    $code = $LASTEXITCODE
    if ($code -ne 0) {
        throw "cargo tree failed for ${Name} (exit $code): cargo $($args -join ' ')`n$($output -join "`n")"
    }
    return @($output)
}

function Invoke-TlsMatrix {
    param(
        [string]$Target = "aarch64-unknown-linux-ohos",
        [string]$WorkspaceRoot
    )
    if (-not $WorkspaceRoot) {
        $WorkspaceRoot = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
    }
    $failures = New-Object System.Collections.Generic.List[string]
    $cases = @(
        @{
            Name              = "desktop-ohos"
            Package           = "dioxus-desktop"
            CargoArgs         = @("--target", $Target, "-e", "features")
            RequiredFeatures  = @('tungstenite feature "rustls-tls-webpki-roots"', 'rustls feature "ring"')
            ForbiddenFeatures = @('tungstenite feature "native-tls"')
            ForbiddenPackages = @("openssl-sys v", "native-tls v")
        },
        @{
            Name              = "devtools-ohos"
            Package           = "dioxus-devtools"
            CargoArgs         = @("--target", $Target, "-e", "features")
            RequiredFeatures  = @('tungstenite feature "rustls-tls-webpki-roots"')
            ForbiddenFeatures = @('tungstenite feature "native-tls"')
            ForbiddenPackages = @("openssl-sys v", "native-tls v")
        },
        @{
            Name              = "desktop-host"
            Package           = "dioxus-desktop"
            CargoArgs         = @("-e", "features")
            RequiredFeatures  = @('tungstenite feature "native-tls"')
            ForbiddenFeatures = @()
            ForbiddenPackages = @()
        },
        @{
            Name              = "desktop-android"
            Package           = "dioxus-desktop"
            CargoArgs         = @("--target", "aarch64-linux-android", "-e", "features")
            RequiredFeatures  = @()
            ForbiddenFeatures = @('tungstenite feature "native-tls"', 'tungstenite feature "rustls-tls-webpki-roots"')
            ForbiddenPackages = @()
        }
    )

    Push-Location $WorkspaceRoot
    try {
        foreach ($case in $cases) {
            $lines = @(Invoke-TlsTreeQuery -Name $case.Name -Package $case.Package -CargoArgs $case.CargoArgs)
            $errors = @(Test-TreeFeatureExpectations -TreeLines $lines -RequiredFeatures $case.RequiredFeatures -ForbiddenFeatures $case.ForbiddenFeatures -ForbiddenPackages $case.ForbiddenPackages -Name $case.Name)
            if ($errors.Count -gt 0) {
                foreach ($err in $errors) {
                    Write-Host "FAIL $err" -ForegroundColor Red
                    $failures.Add($err)
                }
            } else {
                Write-Host "PASS $($case.Name)" -ForegroundColor Green
            }
        }
    } finally {
        Pop-Location
    }

    if ($failures.Count -gt 0) {
        return @{ ok = $false; errors = $failures.ToArray() }
    }
    return @{ ok = $true; errors = @() }
}

function Invoke-SelfTest {
    $failures = New-Object System.Collections.Generic.List[string]
    $ohosGood = @(
        'dioxus-desktop v0.7.11',
        '├── tungstenite v0.28.0',
        '│   ├── tungstenite feature "rustls-tls-webpki-roots"',
        '├── rustls v0.23.28',
        '│   ├── rustls feature "ring"',
        '│   └── ring v0.17.14'
    )
    $e = @(Test-TreeFeatureExpectations -TreeLines $ohosGood -RequiredFeatures @('tungstenite feature "rustls-tls-webpki-roots"', 'rustls feature "ring"') -ForbiddenFeatures @('tungstenite feature "native-tls"') -ForbiddenPackages @("openssl-sys v", "native-tls v") -Name "ohos-good")
    if ($e.Count -ne 0) { $failures.Add("ohos-good reported errors: $($e -join '; ')") }

    $ohosPlain = @('dioxus-desktop v0.7.11', '├── tungstenite v0.28.0', '├── rustls v0.23.28', '│   ├── rustls feature "ring"', '│   └── ring v0.17.14')
    $e = @(Test-TreeFeatureExpectations -TreeLines $ohosPlain -RequiredFeatures @('tungstenite feature "rustls-tls-webpki-roots"', 'rustls feature "ring"') -ForbiddenFeatures @('tungstenite feature "native-tls"') -ForbiddenPackages @("openssl-sys v", "native-tls v") -Name "ohos-missing-rustls")
    if ($e.Count -eq 0) { $failures.Add("missing rustls-tls-webpki-roots was accepted") }

    $ohosNative = @($ohosGood + '├── tungstenite feature "native-tls"')
    $e = @(Test-TreeFeatureExpectations -TreeLines $ohosNative -RequiredFeatures @('tungstenite feature "rustls-tls-webpki-roots"', 'rustls feature "ring"') -ForbiddenFeatures @('tungstenite feature "native-tls"') -ForbiddenPackages @("openssl-sys v", "native-tls v") -Name "ohos-native")
    if ($e.Count -eq 0) { $failures.Add("forbidden native-tls feature was accepted") }

    $ohosOpenssl = @($ohosGood + '├── openssl-sys v0.9.104')
    $e = @(Test-TreeFeatureExpectations -TreeLines $ohosOpenssl -RequiredFeatures @('tungstenite feature "rustls-tls-webpki-roots"', 'rustls feature "ring"') -ForbiddenFeatures @('tungstenite feature "native-tls"') -ForbiddenPackages @("openssl-sys v", "native-tls v") -Name "ohos-openssl")
    if ($e.Count -eq 0) { $failures.Add("forbidden openssl-sys package was accepted") }

    $hostGood = @('dioxus-desktop v0.7.11', '├── tungstenite v0.28.0', '│   ├── tungstenite feature "native-tls"')
    $e = @(Test-TreeFeatureExpectations -TreeLines $hostGood -RequiredFeatures @('tungstenite feature "native-tls"') -ForbiddenFeatures @() -ForbiddenPackages @() -Name "host-good")
    if ($e.Count -ne 0) { $failures.Add("host-good reported errors: $($e -join '; ')") }

    $hostPlain = @('dioxus-desktop v0.7.11', '├── tungstenite v0.28.0')
    $e = @(Test-TreeFeatureExpectations -TreeLines $hostPlain -RequiredFeatures @('tungstenite feature "native-tls"') -ForbiddenFeatures @() -ForbiddenPackages @() -Name "host-missing")
    if ($e.Count -eq 0) { $failures.Add("host missing native-tls was accepted") }

    $androidGood = @('dioxus-desktop v0.7.11', '├── tungstenite v0.28.0')
    $e = @(Test-TreeFeatureExpectations -TreeLines $androidGood -RequiredFeatures @() -ForbiddenFeatures @('tungstenite feature "native-tls"', 'tungstenite feature "rustls-tls-webpki-roots"') -ForbiddenPackages @() -Name "android-good")
    if ($e.Count -ne 0) { $failures.Add("android-good reported errors: $($e -join '; ')") }

    $androidRustls = @('dioxus-desktop v0.7.11', '├── tungstenite v0.28.0', '│   ├── tungstenite feature "rustls-tls-webpki-roots"')
    $e = @(Test-TreeFeatureExpectations -TreeLines $androidRustls -RequiredFeatures @() -ForbiddenFeatures @('tungstenite feature "native-tls"', 'tungstenite feature "rustls-tls-webpki-roots"') -ForbiddenPackages @() -Name "android-rustls")
    if ($e.Count -eq 0) { $failures.Add("android rustls feature was accepted") }

    $devtoolsGood = @('dioxus-devtools v0.7.11', '├── tungstenite v0.28.0', '│   ├── tungstenite feature "rustls-tls-webpki-roots"')
    $e = @(Test-TreeFeatureExpectations -TreeLines $devtoolsGood -RequiredFeatures @('tungstenite feature "rustls-tls-webpki-roots"') -ForbiddenFeatures @('tungstenite feature "native-tls"') -ForbiddenPackages @("openssl-sys v", "native-tls v") -Name "devtools-good")
    if ($e.Count -ne 0) { $failures.Add("devtools-good reported errors: $($e -join '; ')") }

    $devtoolsNative = @($devtoolsGood + '├── tungstenite feature "native-tls"')
    $e = @(Test-TreeFeatureExpectations -TreeLines $devtoolsNative -RequiredFeatures @('tungstenite feature "rustls-tls-webpki-roots"') -ForbiddenFeatures @('tungstenite feature "native-tls"') -ForbiddenPackages @("openssl-sys v", "native-tls v") -Name "devtools-native")
    if ($e.Count -eq 0) { $failures.Add("devtools native-tls feature was accepted") }

    if ($failures.Count -gt 0) {
        foreach ($f in $failures) { Write-Host "SELFTEST FAIL: $f" -ForegroundColor Red }
        return $false
    }
    Write-Host "SelfTest passed: check-tls-matrix" -ForegroundColor Green
    return $true
}

if ($SelfTest) {
    if (Invoke-SelfTest) { exit 0 } else { exit 1 }
}

try {
    $result = Invoke-TlsMatrix -Target $Target -WorkspaceRoot $WorkspaceRoot
    if (-not $result.ok) {
        exit 1
    }
    Write-Host "TLS matrix passed for target $Target" -ForegroundColor Green
    exit 0
} catch {
    Write-Host ("ERROR: " + $_.Exception.Message) -ForegroundColor Red
    exit 1
}
