# Makes Kairo's backup update-signing key, once. Double-click
# "Make Backup Key.cmd" to run it.
#
# Every installed Kairo trusts two keys for its updates: the one that signs
# releases (packaging\keys\kairo.key) and this backup. If kairo.key is ever
# lost, releases can be signed with the backup and every copy still updates.
# Without a backup, losing kairo.key means everyone reinstalls by hand.
#
# It writes:
#   packaging\keys\kairo-backup.key  the secret half: move it OFF this
#                                    computer (a USB stick, a password
#                                    manager). Never commit it.
#   packaging\keys\stable-backup.pub the public half, which the next build
#                                    puts in Kairo. Commit this one.
$ErrorActionPreference = 'Stop'
$keys = Join-Path $PSScriptRoot 'packaging\keys'
$secret = Join-Path $keys 'kairo-backup.key'
$public = Join-Path $keys 'stable-backup.pub'

if (Test-Path $secret) {
    throw "There's already a backup key at $secret. Delete it first only if you really mean to replace it."
}
$primary = Join-Path $keys 'stable.pub'
if ((Test-Path $public) -and (Test-Path $primary) -and
    ((Get-Content $public -Raw) -eq (Get-Content $primary -Raw))) {
    throw "stable-backup.pub is the same key as stable.pub; something is off. Ask before going on."
}

function Find-Minisign {
    $c = Get-Command minisign -ErrorAction SilentlyContinue
    if ($c) { return $c.Source }
    @("$env:LOCALAPPDATA\Microsoft\WinGet\Links\minisign.exe",
      "$env:ProgramFiles\minisign\minisign.exe") | Where-Object { Test-Path $_ } | Select-Object -First 1
}
$minisign = Find-Minisign
if (-not $minisign) {
    Write-Host 'Installing minisign, which makes the key...'
    winget install --id jedisct1.minisign -e --scope user --accept-source-agreements --accept-package-agreements | Out-Null
    $minisign = Find-Minisign
    if (-not $minisign) { throw "minisign didn't install. Install it with: winget install jedisct1.minisign" }
}

# A fresh pair, written beside the old public key first so nothing is lost
# if this stops halfway; -W leaves the secret unencrypted, like kairo.key.
$newPublic = "$public.new"
& $minisign -G -W -f -p $newPublic -s $secret
if ($LASTEXITCODE -ne 0 -or -not (Test-Path $newPublic)) { throw 'minisign could not make the key.' }
Move-Item -Force $newPublic $public

Write-Host ''
Write-Host 'Done. Two things now:'
Write-Host "  1. Move $secret OFF this computer: a USB stick or a password manager."
Write-Host '     Keep it apart from kairo.key, so one lost drive never takes both.'
Write-Host '  2. Build and publish the next version as usual. From then on, every copy'
Write-Host '     that installs it trusts this backup key too.'
explorer.exe $keys
