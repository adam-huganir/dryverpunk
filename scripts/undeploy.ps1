# Removes what `task deploy` put in the game folder (task undeploy; docs/contributing/development.md).
#
# By default it removes the code: the plugin DLL and PDB, the redscript, and every .lua in the
# CET mod folder (also ones a newer deploy no longer copies, like the old settings.lua). The
# data the mod wrote next to it (recordings, memory scans, wheel presets, dumps, logs) stays,
# and so does the folder holding it. With -All the whole CET mod folder goes too.
param(
    [Parameter(Mandatory)][string]$GameDir,
    [switch]$All
)
$ErrorActionPreference = 'Stop'

if (Get-Process -Name Cyberpunk2077 -ErrorAction SilentlyContinue) {
    throw 'Cyberpunk 2077 is running: close it first (the plugin DLL is locked while it runs).'
}

$pluginDir = Join-Path $GameDir 'red4ext/plugins/dryverpunk'
$redsDir = Join-Path $GameDir 'r6/scripts/dryverpunk'
$cetDir = Join-Path $GameDir 'bin/x64/plugins/cyber_engine_tweaks/mods/dryverpunk'

function Remove-Deployed([string]$Path) {
    if (Test-Path -LiteralPath $Path) {
        Remove-Item -LiteralPath $Path -Recurse -Force
        Write-Host "removed $Path"
    }
}

Remove-Deployed $pluginDir
Remove-Deployed $redsDir

if ($All) {
    Remove-Deployed $cetDir
} elseif (Test-Path -LiteralPath $cetDir) {
    Get-ChildItem -LiteralPath $cetDir -Filter '*.lua' -File | ForEach-Object { Remove-Deployed $_.FullName }
    $left = Get-ChildItem -LiteralPath $cetDir -File
    if ($left) {
        $mb = [math]::Round(($left | Measure-Object Length -Sum).Sum / 1MB, 1)
        Write-Host "kept $($left.Count) data files ($mb MB) in $cetDir; task undeploy ALL=true removes them"
    } else {
        Remove-Deployed $cetDir
    }
}
