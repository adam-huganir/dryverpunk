# Flip debug and debug_telemetry_dump defaults to true in a deployed copy of settings.reds
# when deploying a debug build (leaving the checked-in redscript/dryverpunk/settings.reds untouched).
param(
    [Parameter(Mandatory)] [string] $RedsDir,
    [Parameter(Mandatory)] [string] $Profile
)
$ErrorActionPreference = "Stop"

if ($Profile -ne "debug") { exit 0 }

$path = Join-Path $RedsDir "settings.reds"
$content = Get-Content -Path $path -Raw -Encoding utf8
$content = $content.Replace("public let debug: Bool = false;", "public let debug: Bool = true;")
$content = $content.Replace("public let debug_telemetry_dump: Bool = false;", "public let debug_telemetry_dump: Bool = true;")
Set-Content -Path $path -Value $content -NoNewline -Encoding utf8
