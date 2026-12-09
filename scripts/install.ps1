$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
Set-Location $repoRoot
$taskName = 'Computer MCP'
$data = Join-Path $env:LOCALAPPDATA 'ComputerMCP'
$port = 18765
$adminPort = 18766
$dnsName = ((tailscale status --json | ConvertFrom-Json).Self.DNSName).TrimEnd('.')
if (-not $dnsName) { throw 'Tailscale is not connected.' }
New-Item -ItemType Directory -Force -Path $data | Out-Null
$acl = Get-Acl $data
if (-not $acl.AreAccessRulesProtected) {
    $acl.SetAccessRuleProtection($true, $false)
    foreach ($rule in @($acl.Access)) { $acl.RemoveAccessRuleAll($rule) }
    $ids = @([Security.Principal.WindowsIdentity]::GetCurrent().User, [Security.Principal.SecurityIdentifier]::new('S-1-5-18'), [Security.Principal.SecurityIdentifier]::new('S-1-5-32-544'))
    foreach ($sid in $ids) {
        $rule = [Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', 'ContainerInherit,ObjectInherit', 'None', 'Allow')
        $acl.SetAccessRule($rule)
    }
    Set-Acl -Path $data -AclObject $acl
}
$existing = Get-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue
if ($existing) {
    Stop-ScheduledTask -TaskName $taskName -ErrorAction SilentlyContinue
    for ($i=0; $i -lt 30; $i++) {
        if (-not (Get-NetTCPConnection -LocalPort $port,$adminPort -State Listen -ErrorAction SilentlyContinue)) {break}
        Start-Sleep -Seconds 1
    }
}
if (Get-NetTCPConnection -LocalPort $port,$adminPort -State Listen -ErrorAction SilentlyContinue) {throw 'MCP or admin port is in use.'}
cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw 'Rust build failed.' }
$identity = [Security.Principal.WindowsIdentity]::GetCurrent().Name
$principal = New-ScheduledTaskPrincipal -UserId $identity -LogonType Interactive -RunLevel Limited
$action = New-ScheduledTaskAction -Execute (Join-Path $repoRoot 'target\release\computer-mcp.exe') -WorkingDirectory $repoRoot
$trigger = New-ScheduledTaskTrigger -AtLogOn -User $identity
$settings = New-ScheduledTaskSettingsSet -ExecutionTimeLimit ([TimeSpan]::Zero) -RestartCount 3 -RestartInterval (New-TimeSpan -Minutes 1) -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries
Register-ScheduledTask -TaskName $taskName -Action $action -Trigger $trigger -Principal $principal -Settings $settings -Force | Out-Null
Start-ScheduledTask -TaskName $taskName
$health=$null
for ($i=0; $i -lt 30; $i++) {
    try { $health = Invoke-RestMethod "http://127.0.0.1:$port/health" -TimeoutSec 2; if ($health.status -eq 'ok') {break} } catch {}
    Start-Sleep -Seconds 1
}
if ($health.status -ne 'ok') { throw "MCP did not start. Check $data\startup-error.txt." }
uv run --no-project python tests\verify.py
if ($LASTEXITCODE -ne 0) { throw 'Local verification failed: Funnel not enabled.' }
tailscale funnel --bg --https=443 "http://127.0.0.1:$port"
if ($LASTEXITCODE -ne 0) { throw 'Funnel setup failed.' }
Write-Output "MCP URL: https://$dnsName/mcp"
Write-Output "Dashboard: http://127.0.0.1:$adminPort/"
