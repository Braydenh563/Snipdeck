# Copies tools\launcher into a release zip's folder, leaving out what tools\launcher\zip-exclude.txt lists.
#   pwsh scripts\copy-launcher.ps1 dist\<name>\tools\launcher
# Run from the repository root. scripts\test_launcher_zip.py pins which files this leaves in.
param([Parameter(Mandatory = $true)][string]$Dest)
$ErrorActionPreference = 'Stop'
$src = (Resolve-Path 'tools\launcher').Path
$skip = @(Get-Content -LiteralPath (Join-Path $src 'zip-exclude.txt') | ForEach-Object { $_.Trim() } | Where-Object { $_ -and -not $_.StartsWith('#') })
$copied = 0
foreach ($file in Get-ChildItem -LiteralPath $src -Recurse -File -Force) {
    $rel = $file.FullName.Substring($src.Length + 1).Replace('\', '/')
    $left = $false
    foreach ($pattern in $skip) { if ($rel -like $pattern) { $left = $true; break } }
    if ($left) { continue }
    $to = Join-Path $Dest ($rel.Replace('/', '\'))
    New-Item -ItemType Directory -Force -Path (Split-Path $to) | Out-Null
    Copy-Item -LiteralPath $file.FullName -Destination $to
    $copied++
}
if ($copied -eq 0) { throw 'no launcher files were copied' }
if (-not (Test-Path -LiteralPath (Join-Path $Dest 'snipdeck.ps1'))) { throw 'snipdeck.ps1 is missing from the copied launcher' }
if (Test-Path -LiteralPath (Join-Path $Dest 'tests')) { throw 'the launcher tests folder must not be in the zip' }
