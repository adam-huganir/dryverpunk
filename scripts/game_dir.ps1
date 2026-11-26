# Prints the Cyberpunk 2077 install folder (forward slashes), found the way Steam
# tools usually do it: Steam's path from the registry, then the library in
# steamapps/libraryfolders.vdf that holds the game's app manifest (app 1091500),
# then the manifest's installdir. Prints nothing, with a warning on stderr, when
# Steam or the game isn't found, so tasks that don't need the game still run.

$appId = '1091500'

$steam = (Get-ItemProperty 'HKCU:\Software\Valve\Steam' -ErrorAction SilentlyContinue).SteamPath
if (-not $steam) {
    [Console]::Error.WriteLine('game_dir: Steam not found in the registry; pass GAME_DIR=...')
    exit 0
}

$vdf = Join-Path $steam 'steamapps/libraryfolders.vdf'
$libraries = @($steam)
if (Test-Path $vdf) {
    $libraries += Select-String -Path $vdf -Pattern '^\s*"path"\s+"(.+)"' |
        ForEach-Object { $_.Matches[0].Groups[1].Value -replace '\\\\', '\' }
}

foreach ($library in $libraries) {
    $manifest = Join-Path $library "steamapps/appmanifest_$appId.acf"
    if (-not (Test-Path $manifest)) { continue }
    $installDir = (Select-String -Path $manifest -Pattern '^\s*"installdir"\s+"(.+)"').Matches[0].Groups[1].Value
    (Join-Path $library "steamapps/common/$installDir") -replace '\\', '/'
    exit 0
}

[Console]::Error.WriteLine("game_dir: Steam app $appId not found in any Steam library; pass GAME_DIR=...")
