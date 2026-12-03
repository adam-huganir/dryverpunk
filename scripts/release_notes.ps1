# Generates a GitHub release title, markdown release body, and concise Nexus Mods changelog
# from CHANGELOG.md (if a section matches the tag), an annotated tag message (if present),
# and the git commit log since the previous v* tag.
param(
    [Parameter(Mandatory)][string]$Tag,
    [string]$Repo = 'adam-huganir/dryverpunk',
    [string]$ChangelogPath = 'CHANGELOG.md',
    [string]$TitleOut,
    [string]$BodyOut,
    [string]$NexusOut
)
$ErrorActionPreference = 'Stop'

$version = $Tag -replace '^v', ''

function Invoke-Git {
    param([string[]]$GitArgs)
    $out = & git @GitArgs 2>$null
    if ($LASTEXITCODE -ne 0) { return , [string[]]@() }
    return , [string[]]@($out)
}

# Resolve range end (the tag itself if it exists, otherwise HEAD for local preview)
# and the previous v* tag before it.
$tagExists = $false
& git rev-parse --verify --quiet "refs/tags/$Tag" 2>$null | Out-Null
if ($LASTEXITCODE -eq 0) { $tagExists = $true }

$rangeEnd = if ($tagExists) { $Tag } else { 'HEAD' }
$prevTag = $null
if ($tagExists) {
    $prevLines = Invoke-Git @('describe', '--tags', '--abbrev=0', '--match', 'v*', "$Tag^")
    if ($prevLines.Count -gt 0 -and $prevLines[0]) { $prevTag = $prevLines[0].Trim() }
} else {
    $prevLines = Invoke-Git @('describe', '--tags', '--abbrev=0', '--match', 'v*', 'HEAD')
    if ($prevLines.Count -gt 0 -and $prevLines[0] -and $prevLines[0].Trim() -ne $Tag) {
        $prevTag = $prevLines[0].Trim()
    }
}

$range = if ($prevTag) { "$prevTag..$rangeEnd" } else { $rangeEnd }

# Collect first-parent commits so squash-merged PRs and direct commits both appear cleanly.
$rawCommits = Invoke-Git @('log', '--first-parent', '--format=%h%x09%s', $range)
$commits = @()
foreach ($line in $rawCommits) {
    if (-not $line) { continue }
    $parts = $line -split "`t", 2
    if ($parts.Count -eq 2) {
        $commits += [pscustomobject]@{
            Hash    = $parts[0].Trim()
            Subject = $parts[1].Trim()
        }
    }
}

# Parse matching section from CHANGELOG.md (e.g. "## v0.1.0-alpha.3 — Subtitle (2026-12-01)").
$changelogSubtitle = $null
$changelogBody = $null
if (Test-Path $ChangelogPath) {
    $lines = Get-Content -Path $ChangelogPath -Encoding utf8
    $escapedVer = [regex]::Escape($version)
    $headingPattern = "^##\s+\[?v?$escapedVer\]?(?:\s*(?:—|–|-|:)\s*(?<rest>.+?))?\s*$"
    $startIdx = -1
    for ($i = 0; $i -lt $lines.Count; $i++) {
        if ($lines[$i] -match $headingPattern) {
            $startIdx = $i + 1
            if ($Matches['rest']) {
                $candidate = ($Matches['rest'] -replace '\s*\(\d{4}-\d{2}-\d{2}\)\s*$', '').Trim()
                if ($candidate -and ($candidate -notmatch '^\d{4}-\d{2}-\d{2}$')) {
                    $changelogSubtitle = $candidate
                }
            }
            break
        }
    }
    if ($startIdx -ge 0) {
        $section = New-Object System.Collections.Generic.List[string]
        for ($i = $startIdx; $i -lt $lines.Count; $i++) {
            if ($lines[$i] -match '^##\s+') { break }
            $section.Add($lines[$i])
        }
        $joined = ($section -join "`n").Trim()
        if ($joined) { $changelogBody = $joined }
    }
}

# Check for an annotated tag message.
$tagSubject = $null
$tagBody = $null
if ($tagExists) {
    $objType = (Invoke-Git @('cat-file', '-t', "refs/tags/$Tag")) -join ''
    if ($objType.Trim() -eq 'tag') {
        $subj = ((Invoke-Git @('tag', '-l', '--format=%(contents:subject)', $Tag)) -join "`n").Trim()
        if ($subj -and $subj -ne $Tag -and $subj -ne $version) {
            $tagSubject = $subj
        }
        $body = ((Invoke-Git @('tag', '-l', '--format=%(contents:body)', $Tag)) -join "`n").Trim()
        if ($body) { $tagBody = $body }
    }
}

# Build release title: prefer CHANGELOG subtitle, then annotated tag subject, then top commit subject.
$subtitle = $changelogSubtitle
if (-not $subtitle) { $subtitle = $tagSubject }
if (-not $subtitle -and $commits.Count -gt 0) {
    $pick = $commits | Where-Object { $_.Subject -notmatch '^(Version|Bump|Release)\b' } | Select-Object -First 1
    if (-not $pick) { $pick = $commits[0] }
    $s = $pick.Subject -replace '\s*\(#\d+\)\s*$', ''
    if ($s.Length -gt 72) { $s = $s.Substring(0, 69).TrimEnd() + '...' }
    $subtitle = $s
}
$title = if ($subtitle) { "Dryverpunk $Tag — $subtitle" } else { "Dryverpunk $Tag" }

$commitBullets = @($commits | ForEach-Object { "- $($_.Subject) (``$($_.Hash)``)" })

# Build GitHub release body.
$bodyParts = New-Object System.Collections.Generic.List[string]

if ($Tag -match '-') {
    $bodyParts.Add("> **Early alpha prerelease** for **Cyberpunk 2077 2.5** (``3.0.88.46235``). Built and tested on a Logitech G923; driving only (combat is not addressed). Released for bug reports, feature requests, and wheel compatibility feedback.")
}

if ($changelogBody) {
    # Promote ### subheadings under "## vX.Y.Z" in CHANGELOG.md to ## for the release page.
    $promoted = $changelogBody -replace '(?m)^### ', '## '
    $bodyParts.Add($promoted)
} elseif ($tagBody) {
    $bodyParts.Add("## Highlights`n`n$tagBody")
}

if ($commitBullets.Count -gt 0) {
    $commitHeading = if ($prevTag) {
        if ($changelogBody -or $tagBody) { "## Commits since $prevTag" } else { "## Changes since $prevTag" }
    } else {
        if ($changelogBody -or $tagBody) { "## Commits" } else { "## Changes" }
    }
    $bodyParts.Add("$commitHeading`n`n" + ($commitBullets -join "`n"))
}

$installBlock = @"
## Install
Extract ``dryverpunk-$Tag.zip`` into your Cyberpunk 2077 root folder. ``dryverpunk_plugin-$Tag.pdb`` contains optional debug symbols for crash reports.

**Requirements:** Cyberpunk 2077 **2.5** (``3.0.88.46235``), [RED4ext](https://github.com/WopsS/RED4ext), [Cyber Engine Tweaks](https://github.com/maximegmd/CyberEngineTweaks), [redscript](https://github.com/jac3km4/redscript), [Codeware](https://github.com/psiberx/cp2077-codeware), and [Mod Settings](https://github.com/jackhumbert/mod_settings).
"@
$bodyParts.Add($installBlock.Trim())

$footerLines = New-Object System.Collections.Generic.List[string]
if ($prevTag) {
    $footerLines.Add("**Full Changelog:** https://github.com/$Repo/compare/$prevTag...$Tag")
}
$footerLines.Add("**Docs Wiki:** https://adam-huganir.github.io/dryverpunk/")
$bodyParts.Add($footerLines -join "`n")

$fullBody = ($bodyParts -join "`n`n") + "`n"

# Build concise changelog for Nexus Mods (highlights/commits + compare link, without GitHub install block).
$nexusParts = New-Object System.Collections.Generic.List[string]
if ($changelogBody) {
    $nexusParts.Add($changelogBody)
} elseif ($tagBody) {
    $nexusParts.Add($tagBody)
} elseif ($commitBullets.Count -gt 0) {
    $nexusParts.Add($commitBullets -join "`n")
}
if ($prevTag) {
    $nexusParts.Add("Full changelog: https://github.com/$Repo/compare/$prevTag...$Tag")
}
$nexusBody = ($nexusParts -join "`n`n") + "`n"

$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
if ($TitleOut) { [System.IO.File]::WriteAllText($TitleOut, $title, $utf8NoBom) }
if ($BodyOut)  { [System.IO.File]::WriteAllText($BodyOut, $fullBody, $utf8NoBom) }
if ($NexusOut) { [System.IO.File]::WriteAllText($NexusOut, $nexusBody, $utf8NoBom) }

if (-not $TitleOut -and -not $BodyOut -and -not $NexusOut) {
    Write-Output "TITLE: $title"
    Write-Output ""
    Write-Output $fullBody
}
