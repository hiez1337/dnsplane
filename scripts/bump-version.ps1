<#
.SYNOPSIS
    Updates the DNSPlane version across Cargo.toml, apps/desktop/package.json,
    and apps/desktop/src-tauri/tauri.conf.json.
.EXAMPLE
    .\scripts\bump-version.ps1 -Version 1.2.0
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [string]$Version
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$normalized = $Version.Trim()
if ($normalized.StartsWith('v') -or $normalized.StartsWith('V')) {
    $normalized = $normalized.Substring(1)
}
if ($normalized -notmatch '^\d+\.\d+\.\d+([\-+][0-9A-Za-z.-]+)?$') {
    throw "Invalid semantic version '$Version'. Expected format: X.Y.Z (e.g. 1.2.0)."
}

$repoRoot = Split-Path -Parent $PSScriptRoot
$utf8NoBom = [System.Text.UTF8Encoding]::new($false)

function Update-CargoWorkspaceVersion {
    param(
        [string]$Path,
        [string]$NewVersion
    )

    $raw = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
    $eol = if ($raw.Contains("`r`n")) { "`r`n" } else { "`n" }
    $hasTrailingNewline = $raw.EndsWith("`n")
    $lines = $raw -split "\r?\n"
    if ($hasTrailingNewline -and $lines.Length -gt 0 -and $lines[$lines.Length - 1] -eq '') {
        $lines = $lines[0..($lines.Length - 2)]
    }

    $inWorkspacePkg = $false
    $updated = $false
    $oldVersion = $null

    for ($i = 0; $i -lt $lines.Length; $i++) {
        $line = $lines[$i]
        if ($line -match '^\s*\[workspace\.package\]\s*$') {
            $inWorkspacePkg = $true
            continue
        }
        if ($inWorkspacePkg -and $line -match '^\s*\[') {
            break
        }
        if ($inWorkspacePkg -and $line -match '^(\s*version\s*=\s*")([^"]+)(".*)$') {
            $oldVersion = $Matches[2]
            $lines[$i] = "$($Matches[1])$NewVersion$($Matches[3])"
            $updated = $true
            break
        }
    }

    if (-not $updated) {
        throw "Could not find [workspace.package] version in $Path"
    }

    $output = ($lines -join $eol)
    if ($hasTrailingNewline) {
        $output += $eol
    }
    [System.IO.File]::WriteAllText($Path, $output, $utf8NoBom)
    return $oldVersion
}

function Update-JsonTopLevelVersion {
    param(
        [string]$Path,
        [string]$NewVersion
    )

    $raw = [System.IO.File]::ReadAllText($Path, [System.Text.Encoding]::UTF8)
    $pattern = '(?m)^(\s*"version"\s*:\s*")([^"]+)(")'
    $match = [regex]::Match($raw, $pattern)
    if (-not $match.Success) {
        throw "Could not find top-level `"version`" field in $Path"
    }

    $oldVersion = $match.Groups[2].Value
    $updatedRaw = [regex]::Replace(
        $raw,
        $pattern,
        { param($m) "$($m.Groups[1].Value)$NewVersion$($m.Groups[3].Value)" },
        1
    )

    # Validate resulting JSON parses cleanly and matches NewVersion
    $parsed = $updatedRaw | ConvertFrom-Json
    if ($parsed.version -ne $NewVersion) {
        throw "JSON verification failed for $Path (parsed '$($parsed.version)', expected '$NewVersion')"
    }

    [System.IO.File]::WriteAllText($Path, $updatedRaw, $utf8NoBom)
    return $oldVersion
}

$cargoPath = Join-Path $repoRoot 'Cargo.toml'
$pkgPath = Join-Path $repoRoot 'apps\desktop\package.json'
$tauriPath = Join-Path $repoRoot 'apps\desktop\src-tauri\tauri.conf.json'

$oldCargo = Update-CargoWorkspaceVersion -Path $cargoPath -NewVersion $normalized
$oldPkg = Update-JsonTopLevelVersion -Path $pkgPath -NewVersion $normalized
$oldTauri = Update-JsonTopLevelVersion -Path $tauriPath -NewVersion $normalized

Write-Host "Updated DNSPlane version to ${normalized}:" -ForegroundColor Green
Write-Host "  - Cargo.toml:                          $oldCargo -> $normalized"
Write-Host "  - apps/desktop/package.json:           $oldPkg -> $normalized"
Write-Host "  - apps/desktop/src-tauri/tauri.conf.json: $oldTauri -> $normalized"
Write-Host ""
Write-Host "Next steps before tagging v${normalized}:" -ForegroundColor Yellow
Write-Host "  1. Sync Cargo.lock if needed: cargo update --workspace"
Write-Host "  2. Add a '## [v$normalized] - YYYY-MM-DD' section to CHANGELOG.md"
Write-Host "  3. Run local checks: .\scripts\check.ps1"
Write-Host "  4. After publishing v$normalized, update packaging/scoop/dnsplane.json (version, url, and SHA-256 from SHA256SUMS.txt)"
