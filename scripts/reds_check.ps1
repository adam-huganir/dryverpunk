# Compile the redscript HUD against the game's base scripts and Codeware, in a scratch folder
# (the game's own scripts and cache aren't touched). Used by `task reds`. Needs redscript 1.0 or
# newer, which expects the game's own layout: `r6/scripts`, `r6/cache` and `r6/logs`.
#
# On a compile error scc writes it to its log and then opens a modal dialog, which would hang
# the task; so this watches the log, and stops scc once it has reported the result.
param(
    [Parameter(Mandatory)] [string] $GameDir,
    [string] $Out = "target/reds-check"
)
$ErrorActionPreference = "Stop"

Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $Out
$scripts = "$Out/r6/scripts"
New-Item -ItemType Directory -Force -Path "$Out/r6/cache", $scripts | Out-Null
$Out = (Resolve-Path $Out).Path
$scripts = "$Out/r6/scripts"
# The base game's scripts: final.redscripts.bk is the pristine copy once redscript has compiled
# mods (Dryverpunk's HUD among them) into final.redscripts.
$base = "$GameDir/r6/cache/final.redscripts.bk"
if (-not (Test-Path $base)) { $base = "$GameDir/r6/cache/final.redscripts" }
Copy-Item $base "$Out/r6/cache/final.redscripts"
Copy-Item -Recurse "$GameDir/red4ext/plugins/Codeware/Scripts" "$scripts/Codeware"
# Mod Settings, when installed, so the settings page compiles against its real API.
if (Test-Path "$GameDir/red4ext/plugins/mod_settings") {
    New-Item -ItemType Directory -Force -Path "$scripts/mod_settings" | Out-Null
    Copy-Item "$GameDir/red4ext/plugins/mod_settings/*.reds" "$scripts/mod_settings/"
}
Copy-Item -Recurse "redscript/dryverpunk" "$scripts/"

$scc = Start-Process -FilePath "$GameDir/engine/tools/scc.exe" -PassThru -NoNewWindow `
    -ArgumentList "-compile", "`"$scripts`""
$log = "$Out/r6/logs/redscript_rCURRENT.log"
$finished = 'Compilation (successful|failed)'
$deadline = (Get-Date).AddMinutes(2)
while (-not $scc.HasExited -and (Get-Date) -lt $deadline) {
    if ((Test-Path $log) -and (Select-String -Path $log -Pattern $finished -Quiet)) { break }
    Start-Sleep -Milliseconds 250
}
if (-not $scc.HasExited) { Stop-Process -Id $scc.Id -Force }

$text = if (Test-Path $log) { Get-Content $log -Raw } else { "" }
if ($text -match '\[ERROR|error\[') {
    $text.Substring($text.IndexOf($Matches[0]))
    exit 1
}
if ($text -notmatch 'Compilation successful') {
    Write-Output "scc didn't finish (see $log)"
    exit 1
}
# A layout scc doesn't expect compiles nothing and still succeeds.
foreach ($file in Get-ChildItem "redscript/dryverpunk" -Filter "*.reds") {
    if ($text -notmatch "dryverpunk[\\/]$([regex]::Escape($file.Name))") {
        Write-Output "scc didn't compile $($file.Name) (see $log)"
        exit 1
    }
}
# redscript 1.0 rewrites older syntax in the scripts it compiles, after asking the player.
$rewritten = Get-ChildItem "redscript/dryverpunk" -Filter "*.reds" | Where-Object {
    (Get-FileHash $_.FullName).Hash -ne (Get-FileHash "$scripts/dryverpunk/$($_.Name)").Hash
}
if ($rewritten) {
    Write-Output "redscript rewrote old syntax in: $($rewritten.Name -join ', ')"
    exit 1
}
Write-Output "redscript OK"
