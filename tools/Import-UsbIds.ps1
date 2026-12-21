# Offline only. Provide a local usb.ids from https://github.com/usbids/usbids.
param([Parameter(Mandatory=$true)][string]$Path)
$ErrorActionPreference = 'Stop'
$selected = $false
$rows = foreach ($line in [IO.File]::ReadLines((Resolve-Path -LiteralPath $Path).Path)) {
    if ($line -match '^046d  Logitech') { $selected = $true; continue }
    if (!$selected) { continue }
    if ($line -match '^[0-9a-f]{4}  ') { break }
    if ($line -match '^\t([0-9a-f]{4})  +(.+)$') {
        $Matches[1].ToLowerInvariant() + "`t" + $Matches[2].Trim()
    }
}
if ($rows.Count -lt 400) { throw 'Incomplete USB ID table' }
$target = Join-Path $PSScriptRoot '../data/logitech-usb.tsv'
[IO.File]::WriteAllText($target, ($rows -join "`n") + "`n", [Text.UTF8Encoding]::new($false))
Write-Output "Imported $($rows.Count) USB identifiers. Review the diff, source version and license before committing."
