# Writes the plugin DLL's version (its ProductVersion, set by crates/plugin/build.rs) into the CET
# mod folder as version.lua, so the Lua files carry the same version as the DLL they were
# installed with. Used by `task deploy` and the release workflow; prints the version.
param(
    [Parameter(Mandatory)][string]$Dll,
    [Parameter(Mandatory)][string]$CetDir
)
$ErrorActionPreference = 'Stop'

$version = (Get-Item $Dll).VersionInfo.ProductVersion
if (-not $version) { throw "$Dll has no ProductVersion (built without the version resource?)" }

$lua = "-- Written by scripts/stamp_cet_version.ps1 from dryverpunk_plugin.dll. Don't edit.`nreturn `"$version`"`n"
[System.IO.File]::WriteAllText((Join-Path $CetDir 'version.lua'), $lua)
$version
