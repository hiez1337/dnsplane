# Run from an elevated PowerShell 7 session on a disposable Windows machine.
param([Parameter(Mandatory)][string]$Executable, [switch]$DisposableMachine)

$ErrorActionPreference = 'Stop'
$Executable = (Resolve-Path -LiteralPath $Executable).Path
$principal = [Security.Principal.WindowsPrincipal]::new([Security.Principal.WindowsIdentity]::GetCurrent())
if (!$DisposableMachine -or !$principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    throw 'This test installs DNSPlaneService and restores a test NRPT rule. Use an elevated disposable machine.'
}
if (Get-Service -Name DNSPlaneService -ErrorAction SilentlyContinue) {
    throw 'This test needs a machine without an existing DNSPlaneService installation.'
}

function Invoke-DnsPlane {
    $outputLines = & $Executable @args --json
    if ($LASTEXITCODE -ne 0) { throw "dnsplane $args exited with $LASTEXITCODE" }
    ($outputLines -join [Environment]::NewLine) | ConvertFrom-Json
}

# Use the same ID in both stores so resolving the wrong store gives a measurable failure.
$backupId = "ci-$([guid]::NewGuid())"
$ruleId = [guid]::NewGuid().ToString('B')
$rulePath = "HKLM:\SYSTEM\CurrentControlSet\Services\Dnscache\Parameters\DnsPolicyConfig\$ruleId"
$serviceProfile = Join-Path $env:SystemRoot 'System32/config/systemprofile/AppData/Local'
$serviceBackup = Join-Path $serviceProfile "DNSPlane/backups/$backupId.json"
$userBackup = Join-Path $env:LOCALAPPDATA "DNSPlane/backups/$backupId.json"

function Write-TestBackup([string]$Path, [string]$Source) {
    $snapshot = @{
        id = $backupId
        label = $Source
        createdAt = [DateTime]::UtcNow.ToString('o')
        adapters = @()
        nrptRules = @(@{
            name = $ruleId
            namespace = @(".$Source.dnsplane-ci.invalid")
            genericDnsServers = @('192.0.2.53')
            comment = $Source
            isFlagged = $false
            flagReasons = @()
        })
    }
    $snapshot | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $Path -Encoding utf8NoBOM
}

try {
    $null = Invoke-DnsPlane service install
    $deadline = [DateTime]::UtcNow.AddSeconds(20)
    do {
        $status = Invoke-DnsPlane service status
        if ($status.running -and $status.pipeReachable) { break }
        Start-Sleep -Milliseconds 250
    } while ([DateTime]::UtcNow -lt $deadline)
    if (!$status.running -or !$status.pipeReachable) {
        throw "Service failed to become ready: $($status | ConvertTo-Json -Compress)"
    }
    $service = Get-CimInstance Win32_Service -Filter "Name='DNSPlaneService'"
    $process = Get-CimInstance Win32_Process -Filter "ProcessId=$($service.ProcessId)"
    $owner = Invoke-CimMethod -InputObject $process -MethodName GetOwnerSid
    if ($owner.ReturnValue -ne 0 -or $owner.Sid -ne 'S-1-5-18') {
        throw 'The running service must have the LocalSystem SID.'
    }
    Write-Host 'Verified that the running service is LocalSystem and its named pipe is reachable.'

    Write-TestBackup $serviceBackup 'service'
    Write-TestBackup $userBackup 'user'
    $listed = @(Invoke-DnsPlane backups list)
    foreach ($source in 'service', 'user') {
        $id = if ($source -eq 'service') { "service:$backupId" } else { $backupId }
        $matched = @($listed | Where-Object { $_.id -ceq $id -and $_.label -ceq $source })
        if ($matched.Count -ne 1) { throw "Missing or ambiguous $source backup $id" }
        $outcome = Invoke-DnsPlane backups restore --id $id --restore-nrpt
        if (!$outcome.success -or $outcome.backupId -cne $backupId) { throw "$source restore failed" }
        $rule = Get-ItemProperty -LiteralPath $rulePath
        if ($rule.Comment -cne $source -or ($rule.Name -join ',') -cne ".$source.dnsplane-ci.invalid" -or
            $rule.GenericDNSServers -ne '192.0.2.53') {
            throw "Restoring $id did not write the expected NRPT rule to HKLM."
        }
        Write-Host "Verified $source backup selection and NRPT restore in HKLM."
    }
} finally {
    try {
        if (Get-Service -Name DNSPlaneService -ErrorAction SilentlyContinue) {
            $null = Invoke-DnsPlane service uninstall
        }
    } finally {
        foreach ($path in $rulePath, $serviceBackup, $userBackup) {
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path -ErrorAction Stop }
        }
    }
}
