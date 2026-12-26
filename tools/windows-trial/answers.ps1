# ---- trial only: answers in place of a person (see tools/windows-trial/drive.ps1)
function Read-Choice([string]$Prompt, [string]$Keys, [string]$EnterKey = '') {
    $a = $EnterKey
    if (-not $a) { if ($Keys.Contains('s')) { $a = 's' } else { $a = $Keys.Substring(0, 1) } }
    Write-Host "$Prompt [trial answers: $a]"
    return $a
}
function Read-Host([string]$Prompt) { Write-Host "$Prompt [trial: empty]"; return '' }
function Pause-Enter([string]$Text = '') { Write-Host "$Text [trial goes on]" }
function Build-Spike($SpikeDef, [int]$N = 1, [int]$Of = 1) {
    $exe = Join-Path $RepoRoot 'target\release\snipdeck-app.exe'
    Write-Host "  Built before this step: $exe"
    return (Test-Path -LiteralPath $exe)
}
# What only a person can judge is never confirmed here: the step then counts as "not sure".
function Ask-YesNo([string]$Question, [bool]$Default = $true) {
    $yes = $Default -and ($Question -ne 'Is that right?')
    Write-Host "  $Question [trial answers: $(if ($yes) { 'yes' } else { 'no' })]"
    return $yes
}
