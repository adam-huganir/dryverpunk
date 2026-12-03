# Compile the redscript HUD against the game's base scripts and Codeware, in a scratch folder
# (the game's own cache isn't touched). Used by `task reds`.
#
# On a compile error scc writes it to its log and then opens a modal dialog, which would hang
# the task; so this watches the log, stops scc on the first error and prints the errors.
param(
    [Parameter(Mandatory)] [string] $GameDir,
    [string] $Out = "target/reds-check"
)
$ErrorActionPreference = "Stop"

Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $Out
New-Item -ItemType Directory -Force -Path "$Out/cache", "$Out/scripts" | Out-Null
# The base game's scripts: final.redscripts.bk is the pristine copy once redscript has compiled
# mods (Dryverpunk's HUD among them) into final.redscripts.
$base = "$GameDir/r6/cache/final.redscripts.bk"
if (-not (Test-Path $base)) { $base = "$GameDir/r6/cache/final.redscripts" }
Copy-Item $base "$Out/cache/final.redscripts"
Copy-Item -Recurse "$GameDir/red4ext/plugins/Codeware/Scripts" "$Out/scripts/Codeware"
# Mod Settings, when installed, so the settings page compiles against its real API.
if (Test-Path "$GameDir/red4ext/plugins/mod_settings") {
    New-Item -ItemType Directory -Force -Path "$Out/scripts/mod_settings" | Out-Null
    Copy-Item "$GameDir/red4ext/plugins/mod_settings/*.reds" "$Out/scripts/mod_settings/"
}
Copy-Item -Recurse "redscript/dryverpunk" "$Out/scripts/"

$scc = Start-Process -FilePath "$GameDir/engine/tools/scc.exe" -PassThru -NoNewWindow `
    -ArgumentList "-compile", "`"$Out/scripts`"", "-customCacheDir", "`"$Out/cache`""
$log = "$Out/logs/redscript_rCURRENT.log"
$deadline = (Get-Date).AddMinutes(2)
while (-not $scc.HasExited -and (Get-Date) -lt $deadline) {
    if ((Test-Path $log) -and (Select-String -Path $log -Pattern '\[ERROR' -Quiet)) { break }
    Start-Sleep -Milliseconds 250
}
if (-not $scc.HasExited) { Stop-Process -Id $scc.Id -Force }

$text = if (Test-Path $log) { Get-Content $log -Raw } else { "" }
if ($text -match '\[ERROR') {
    $text.Substring($text.IndexOf('[ERROR'))
    exit 1
}
if ($text -notmatch 'Compilation complete') {
    Write-Output "scc didn't finish (see $log)"
    exit 1
}
Write-Output "redscript OK"
