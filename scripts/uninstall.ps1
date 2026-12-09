$ErrorActionPreference='Stop'
$task=Get-ScheduledTask -TaskName 'Computer MCP' -ErrorAction SilentlyContinue
if($task){Stop-ScheduledTask -TaskName 'Computer MCP' -ErrorAction SilentlyContinue; Unregister-ScheduledTask -TaskName 'Computer MCP' -Confirm:$false}
tailscale funnel --https=443 off
if($LASTEXITCODE -ne 0){throw 'Funnel removal failed'}
Write-Output 'Autostart and public exposure removed. Source and OAuth data retained.'
