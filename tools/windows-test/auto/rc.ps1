<#
  1.0 check automations (tests/release-check.json). Each Invoke-Rc* function is named by an "auto" field and
  returns @{ status; evidence; screenshots; manualCheck } through Resolve-AutoChecks / New-AutoResult.
  The rule is the same as for the other parts: "pass" or "fail" only on clear evidence; anything unclear is
  "unsure" and the person gets the normal manual screen. Nothing here had run on Windows when it was written.
  The app is found by its window titles and by the names it gives a screen reader, never by pixel positions.
  Uses helpers from lib.ps1, primitives.ps1 and s1.ps1 (the scratch Notepad).
  ASCII only, Windows PowerShell 5.1 compatible.
#>

$script:RcChord = 'Ctrl+Shift+Y'
$script:RcPassword = 'test-password-1'
# The items of release\check.snipdeck (crates/snipdeck-portable/tests/release_check_file.rs keeps the two the same).
$script:RcText = @{
    'Check one' = 'Text of check one: 4821.'
    'Check two' = 'Text of Check Two: 7350.'
    'Check command' = 'echo done>snipdeck-rc-check.txt'
    'Check secret' = 'made-up secret 9164'
}
$script:RcTrigger = ';rc'
$script:RcPanelRect = $null

# ---------------------------------------------------------------- the test libraries

function Get-RcDataArgs([string]$Lib) { return @('--data-dir', "spikes-results\$Lib\Snipdeck") }
function Get-RcLibDir($Ctx, [string]$Lib) { return (Join-Path (Join-Path (Join-Path $Ctx.RepoRoot 'spikes-results') $Lib) 'Snipdeck') }

function Get-RcBackupNames($Ctx, [string]$Lib) {
    $dir = Join-Path (Get-RcLibDir $Ctx $Lib) 'backups'
    return @(Get-ChildItem -LiteralPath $dir -Filter 'snipdeck-backup-*.snipdeck' -ErrorAction SilentlyContinue | ForEach-Object { $_.Name })
}

function Copy-RcBackup($Ctx, [string]$FromLib, [string]$Name, [string]$ToLib) {
    $dir = Join-Path (Get-RcLibDir $Ctx $ToLib) 'backups'
    if (-not (Test-Path -LiteralPath $dir)) { $null = New-Item -ItemType Directory -Path $dir -Force }
    Copy-Item -LiteralPath (Join-Path (Join-Path (Get-RcLibDir $Ctx $FromLib) 'backups') $Name) -Destination $dir -Force
}

# Holds a library file open the way another program would: nobody else may read or write it.
function Open-RcHold($Ctx, [string]$Lib) {
    $dir = Get-RcLibDir $Ctx $Lib
    if (-not (Test-Path -LiteralPath $dir)) { $null = New-Item -ItemType Directory -Path $dir -Force }
    $file = Join-Path $dir 'snipdeck.db'
    [IO.File]::WriteAllText($file, 'held by the 1.0 check')
    return [IO.File]::Open($file, [IO.FileMode]::Open, [IO.FileAccess]::ReadWrite, [IO.FileShare]::None)
}

function Close-RcHold($Hold) { if ($Hold) { $Hold.Dispose() } }

# $true: the held file is as it was and nothing was set aside or started in its place.
function Test-RcHeldLibraryKept($Ctx, [string]$Lib) {
    $dir = Get-RcLibDir $Ctx $Lib
    if ([IO.File]::ReadAllText((Join-Path $dir 'snipdeck.db')) -cne 'held by the 1.0 check') { return $false }
    return (@(Get-ChildItem -LiteralPath $dir -Filter '*damaged*' -ErrorAction SilentlyContinue).Count -eq 0)
}

# A file the terminal step writes or the Explorer step reads.
function Test-RcFile([string]$Path) { return [bool](Test-Path -LiteralPath $Path) }
function Remove-RcFile([string]$Path) { Remove-Item -LiteralPath $Path -Force -ErrorAction SilentlyContinue }
function Set-RcFile([string]$Path, [string]$Text) { [IO.File]::WriteAllText($Path, $Text) }
function Get-RcExePath($Ctx) { return [IO.Path]::GetFullPath((Join-Path (Join-Path $Ctx.RepoRoot $Ctx.Spike.dir) "target\release\$($Ctx.Spike.exe).exe")) }
# $true: the command line names this copy of the app. Windows may keep the "\.\" the wizard started it with.
function Test-RcCommandOf([string]$Line, [string]$Exe) { return ($Line.Replace('\.\', '\').IndexOf($Exe, [StringComparison]::OrdinalIgnoreCase) -ge 0) }

# ---------------------------------------------------------------- the app's windows

function Assert-RcApp($Ctx) { if (-not (Test-AutoAppRunning $Ctx)) { throw 'the test app is not running' } }

# The Panel: titled exactly "Snipdeck". A message ("toast") and the suggestion hint share the title and are small.
function Get-RcPanel($Ctx) {
    foreach ($w in @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id)) {
        if ($w.Title -cne 'Snipdeck') { continue }
        $s = Get-AutoDpiScale $w.Hwnd
        if (($w.Rect.R - $w.Rect.L) -lt 200 * $s -or ($w.Rect.B - $w.Rect.T) -lt 200 * $s) { continue }
        $script:RcPanelRect = $w.Rect
        return $w
    }
    return $null
}

function Wait-RcPanel($Ctx, [bool]$Visible, [int]$TimeoutMs = 2500) {
    $n = [Math]::Max(1, [int]($TimeoutMs / 150))
    for ($i = 0; $i -lt $n; $i++) {
        if ([bool](Get-RcPanel $Ctx) -eq $Visible) { return $true }
        Wait-Auto 150
    }
    return $false
}

function Set-RcPanel($Ctx, [bool]$Visible) {
    if ([bool](Get-RcPanel $Ctx) -eq $Visible) { return $true }
    Send-AutoKeys @($script:RcChord)
    return (Wait-RcPanel $Ctx $Visible)
}

# Every element of every window of the app whose name is like $Like, as @{ Name; Type; Rect; Value; Hwnd }.
function Get-RcElements($Ctx, [string]$Like, [string]$Type = '', [string]$Window = '') {
    foreach ($w in @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id)) {
        if ($Window -and $w.Title -notlike $Window) { continue }
        foreach ($e in @(Get-AutoUiaElements $w.Hwnd 800)) {
            if (-not $e -or -not $e.Name -or $e.Name -notlike $Like) { continue }
            if ($Type -and $e.Type -ne $Type) { continue }
            @{ Name = $e.Name; Type = $e.Type; Rect = $e.Rect; Value = $e.Value; Hwnd = [long]$w.Hwnd }
        }
    }
}

# The first such element, or $null after the time. An app tells Windows its names only once it is asked: hence the retries.
function Wait-RcElement($Ctx, [string]$Like, [string]$Type = '', [int]$TimeoutMs = 4000, [string]$Window = '') {
    $n = [Math]::Max(1, [int]($TimeoutMs / 250))
    for ($i = 0; $i -lt $n; $i++) {
        $hit = @(Get-RcElements $Ctx $Like $Type $Window)
        if ($hit.Count -gt 0) { return $hit[0] }
        Wait-Auto 250
    }
    return $null
}

# A mouse click in the middle of an element, only when that spot is inside its window. An ordinary window comes to the front first.
function Invoke-RcClick($Ctx, $Element, [string[]]$Hold = @(), [switch]$Right) {
    $w = Get-AutoWindowInfo $Element.Hwnd
    if (-not $w -or -not $Element.Rect) { return $false }
    if ($w.Title -cne 'Snipdeck') { $null = Set-AutoForeground $Element.Hwnd; Wait-Auto 200 }
    $c = Get-AutoRectCenter $Element.Rect
    if (-not (Test-AutoPointInRect $c.X $c.Y $w.Rect)) { return $false }
    if ($Right) { Invoke-AutoRightClick $c.X $c.Y } else { $null = Invoke-AutoClick $c.X $c.Y $Hold }
    return $true
}

# Presses a button, switch or row by its name, as a screen reader would; a click when the element takes no press.
function Invoke-RcPress($Ctx, [string]$Like, [string]$Type = '', [int]$TimeoutMs = 4000, [string]$Window = '') {
    $e = Wait-RcElement $Ctx $Like $Type $TimeoutMs $Window
    if (-not $e) { return $false }
    if (Invoke-AutoUiaPress $e.Hwnd $Like $Type) { Wait-Auto 250; return $true }
    return (Invoke-RcClick $Ctx $e)
}

function Assert-RcPress($Ctx, [string]$Like, [string]$Type = '', [int]$TimeoutMs = 4000, [string]$Window = '') {
    if (-not (Invoke-RcPress $Ctx $Like $Type $TimeoutMs $Window)) { throw "could not press '$Like' in Snipdeck" }
}

# Opens a menu or a drop-down list with a click and picks one row in it.
function Select-RcRow($Ctx, $Opener, [string]$Row) {
    if (-not $Opener -or -not (Invoke-RcClick $Ctx $Opener)) { return $false }
    return (Invoke-RcPress $Ctx $Row 'ListItem' 3000)
}

# Clicks a text field, empties it and types with real keys.
function Set-RcField($Ctx, [string]$Like, [string]$Text, [string]$Window = '') {
    $e = Wait-RcElement $Ctx $Like 'Edit' 4000 $Window
    if (-not $e) { throw "no field '$Like' in Snipdeck" }
    if (-not (Invoke-RcClick $Ctx $e)) { throw "the field '$Like' is out of sight" }
    $fg = Get-AutoForeground
    if (-not $fg -or [long]$fg.Hwnd -ne [long]$e.Hwnd) { throw "Snipdeck's window did not take the keyboard (front window: '$($fg.Title)')" }
    Send-AutoKeys @('Ctrl+A', 'Delete')
    Send-AutoTyped $Text
    Wait-Auto 300
}

# ---------------------------------------------------------------- Settings and Main

# A second start of the same test library shows a hidden Panel, or the Main window when the Panel is up. Settings is a
# button in Main. A Panel that was hidden is hidden again, so that it does not lie over what gets clicked next.
function Open-RcSettings($Ctx) {
    $w = @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Settings')
    if ($w.Count -gt 0) { return }
    if (@(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike '* - Snipdeck').Count -eq 0) {
        $had = [bool](Get-RcPanel $Ctx)
        # Two starts at most. A docked Panel folded to its tab counts as up for Snipdeck but is not seen by Get-RcPanel:
        # then the first start opens Main already.
        $main = $false
        for ($i = 0; $i -lt 2 -and -not $main; $i++) {
            $shown = [bool](Get-RcPanel $Ctx)
            Start-AutoAppAgain $Ctx $Ctx.App.norm.argList
            for ($t = 0; $t -lt 50 -and -not $main; $t++) {
                $main = @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike '* - Snipdeck').Count -gt 0
                if (-not $main -and -not $shown -and (Get-RcPanel $Ctx)) { break }
                if (-not $main) { Wait-Auto 200 }
            }
        }
        if (-not $main) { throw 'the Main window did not open' }
        if (-not $had -and (Get-RcPanel $Ctx)) { $null = Set-RcPanel $Ctx $false }
    }
    Assert-RcPress $Ctx 'Settings' 'Button' 6000 '* - Snipdeck'
    if (-not (Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Settings' -TimeoutMs 6000)) { throw 'Settings did not open' }
}

# Finds one setting with the search field at the top of Settings, so that nothing has to be scrolled.
function Show-RcSetting($Ctx, [string]$Query) {
    Open-RcSettings $Ctx
    Set-RcField $Ctx 'Search settings' $Query 'Settings'
    Wait-Auto 400
}

# Closes Settings and Main (the app goes on in the tray), so that they do not lie over Notepad.
function Close-RcWindows($Ctx) {
    foreach ($like in 'Settings', '* - Snipdeck') {
        foreach ($w in @(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike $like)) { Close-AutoWindow $w.Hwnd; Wait-Auto 300 }
    }
}

# ---------------------------------------------------------------- the Panel and its items

# The scratch Notepad in front, clear of the Panel, holding only $Prefix.
function Enter-RcNotepad($Ctx, [string]$Prefix = '') {
    $np = Open-S1Notepad $Ctx
    $null = Get-RcPanel $Ctx
    $null = Set-AutoForeground $np.Hwnd
    Wait-Auto 250
    $rect = $script:RcPanelRect
    if (-not $rect) { $rect = @{ L = -32000; T = -32000; R = -31999; B = -31999 } }
    return (Reset-S1Notepad $Ctx @{ Hwnd = $np.Hwnd; Rect = $rect } $Prefix)
}

function Read-RcNotepad($Np) { return (ConvertTo-AutoNormText (Read-S1Text $Np)) }

# Waits until Notepad's text differs from $Was, then until it has been the same for a second: on a slow
# machine Notepad shows the code half erased for longer than one look. $null: it cannot be read.
function Wait-RcNotepad($Np, [string]$Was, [int]$TimeoutMs = 4000) {
    $n = [Math]::Max(1, [int]($TimeoutMs / 200))
    $now = $null
    for ($i = 0; $i -lt $n; $i++) {
        $now = Read-RcNotepad $Np
        if ($null -ne $now -and $now -cne $Was) { break }
        Wait-Auto 200
    }
    $same = 0
    for ($i = 0; $i -lt 24 -and $same -lt 4; $i++) {
        Wait-Auto 250
        $next = Read-RcNotepad $Np
        if ($next -ceq $now) { $same++ } else { $same = 0 }
        $now = $next
    }
    return $now
}

function Wait-RcClipboard([scriptblock]$Is, [int]$TimeoutMs = 2500) {
    $n = [Math]::Max(1, [int]($TimeoutMs / 150))
    for ($i = 0; $i -lt $n; $i++) {
        if (& $Is (ConvertTo-AutoNormText (Get-AutoClipboard))) { return $true }
        Wait-Auto 150
    }
    return $false
}

# An item's row in the Panel: its name is the title, or the title and a preview.
function Find-RcItem($Ctx, [string]$Name, [int]$TimeoutMs = 3000) {
    $n = [Math]::Max(1, [int]($TimeoutMs / 250))
    for ($i = 0; $i -lt $n; $i++) {
        foreach ($e in @(Get-RcElements $Ctx "$Name*" 'ListItem' 'Snipdeck')) { if ($e.Name -ceq $Name -or $e.Name -clike "$Name, *") { return $e } }
        Wait-Auto 250
    }
    return $null
}

# The Panel, showing, on the board "Checks" of the prepared backup.
function Show-RcChecks($Ctx) {
    if (-not (Set-RcPanel $Ctx $true)) { throw "the Panel did not open with $($script:RcChord)" }
    # A message at the bottom of the Panel can lie over the last rows, and would take their click.
    $null = Invoke-RcPress $Ctx 'Dismiss' 'Button' 250 'Snipdeck'
    if (Find-RcItem $Ctx 'Check one' 1500) { return $true }
    $board = Wait-RcElement $Ctx 'Board: *' 'Button' 3000 'Snipdeck'
    $null = Select-RcRow $Ctx $board 'Checks'
    return [bool](Find-RcItem $Ctx 'Check one' 3000)
}

# Clicks an item in the Panel over whatever window is in front.
function Invoke-RcUseItem($Ctx, [string]$Name, [string[]]$Hold = @()) {
    if (-not (Show-RcChecks $Ctx)) { throw 'the Panel does not show the items of the prepared backup (step 2 restores them)' }
    $e = Find-RcItem $Ctx $Name
    if (-not $e) { throw "no item '$Name' in the Panel" }
    if (-not (Invoke-RcClick $Ctx $e $Hold)) { throw "the row of '$Name' is out of sight" }
}

# Marks "Check secret" as sensitive. A row that still shows the secret's text is not sensitive yet.
function Set-RcSecretSensitive($Ctx) {
    if (-not (Show-RcChecks $Ctx)) { throw 'the Panel does not show the items of the prepared backup (step 2 restores them)' }
    $e = Find-RcItem $Ctx 'Check secret'
    if (-not $e) { throw "no item 'Check secret' in the Panel" }
    if ($e.Name -clike "*$($script:RcText['Check secret'])*") {
        $null = Invoke-RcClick $Ctx $e @() -Right
        Assert-RcPress $Ctx 'Sensitive' 'ListItem' 3000
        for ($i = 0; $i -lt 12; $i++) {
            $e = Find-RcItem $Ctx 'Check secret' 1000
            if ($e -and $e.Name -cnotlike "*$($script:RcText['Check secret'])*") { return }
            Wait-Auto 250
        }
        throw "'Check secret' could not be made sensitive"
    }
}

# How often $Part is in $Text (exact letters).
function Measure-RcTimes([string]$Text, [string]$Part) { return ([regex]::Matches($Text, [regex]::Escape($Part))).Count }

# One item pasted into Notepad after $Prefix: right once, wrong when it is there twice or the text before it changed.
function New-RcPasteCheck([string]$Name, $Text, [string]$Prefix, [string]$Item) {
    $want = $script:RcText[$Item]
    if ($null -eq $Text) { return New-AutoCheck $Name $null 'the text cannot be read' }
    if ($Text -ceq ($Prefix + $want)) { return New-AutoCheck $Name $true }
    $hard = ((Measure-RcTimes $Text $want) -gt 1 -or -not $Text.StartsWith($Prefix, [StringComparison]::Ordinal))
    return New-AutoCheck $Name $false "read $(Format-AutoShort $Text)" $hard
}

# ---------------------------------------------------------------- 1: the shortcut

function Invoke-RcHotkey($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff "1.0 check, step 1: press $($script:RcChord) twice and watch the Panel come and go"
    $null = Wait-RcPanel $Ctx $true 4000
    $np = Enter-RcNotepad $Ctx
    # It shows itself at the start, without the keyboard: away with it first.
    if (-not (Set-RcPanel $Ctx $false)) { return Resolve-AutoChecks @(New-AutoCheck "$($script:RcChord) hides the Panel" $false) }
    $null = Set-AutoForeground $np.Hwnd
    Wait-Auto 250
    Send-AutoKeys @($script:RcChord)
    $shown = Wait-RcPanel $Ctx $true
    $checks = @(New-AutoCheck "$($script:RcChord) shows the Panel" $shown)
    if ($shown) {
        Wait-Auto 300
        $fg = Get-AutoForeground
        $has = $null
        if ($fg) { $has = ([long]$fg.Hwnd -eq [long](Get-RcPanel $Ctx).Hwnd) }
        $checks += New-AutoCheck 'it has the keyboard, so you can type to search' $has "front window: '$($fg.Title)'" ($fg -and [long]$fg.Hwnd -eq [long]$np.Hwnd)
        Send-AutoKeys @($script:RcChord)
        $checks += New-AutoCheck 'the second press hides it' (Wait-RcPanel $Ctx $false)
        Wait-Auto 300
        $fg = Get-AutoForeground
        $back = $null
        if ($fg) { $back = ([long]$fg.Hwnd -eq [long]$np.Hwnd) }
        $checks += New-AutoCheck 'Notepad has the keyboard again' $back "front window: '$($fg.Title)'" ($fg -and $fg.Pid -eq $Ctx.App.proc.Id)
    }
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 2, 17, 18: restoring

# One press of Restore on the backup of $Date. Returns 'password' (its window is open), 'restored', 'nothing' or 'timeout'.
function Invoke-RcRestoreRound($Ctx, [string]$Date) {
    Show-RcSetting $Ctx 'Backup folder'
    Assert-RcPress $Ctx "Restore the backup of $Date" 'Button' 6000 'Settings'
    $confirmed = $false
    for ($i = 0; $i -lt 60; $i++) {
        if (@(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Unlock this backup*').Count -gt 0) { return 'password' }
        if (-not $confirmed) {
            if (@(Get-RcElements $Ctx 'Nothing to restore*' '' 'Settings').Count -gt 0) { return 'nothing' }
            if (Invoke-AutoUiaPress (@(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Settings')[0]).Hwnd 'Restore' 'Button') { $confirmed = $true }
        } elseif (@(Get-RcElements $Ctx 'Restored *').Count -gt 0) { return 'restored' }
        Wait-Auto 250
    }
    return 'timeout'
}

function Invoke-RcRestore($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 2: restore the prepared backup from Settings and read the Panel'
    $round = Invoke-RcRestoreRound $Ctx '2026-01-01'
    Close-RcWindows $Ctx
    $null = Enter-RcNotepad $Ctx
    $shown = Show-RcChecks $Ctx
    $checks = @(New-AutoCheck 'Settings says that items were restored' ($round -eq 'restored') "result: $round" $false $false)
    foreach ($name in 'Check one', 'Check two', 'Check command', 'Check secret') {
        $there = [bool]($shown -and (Find-RcItem $Ctx $name 1500))
        # "Restored", and then an item that is not there: what a person would lose.
        $checks += New-AutoCheck "$name is in the Panel" $there '' ([bool]($shown -and $round -eq 'restored'))
    }
    if ($shown) { Set-RcSecretSensitive $Ctx }
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 3 to 8: pasting and the clipboard

function Invoke-RcPaste($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 3: click Check one in the Panel and read Notepad and the clipboard'
    $np = Enter-RcNotepad $Ctx 'abc '
    Set-AutoClipboard 'BEFORE'
    Invoke-RcUseItem $Ctx 'Check one'
    $text = Wait-RcNotepad $np 'abc '
    $checks = @(New-RcPasteCheck 'the text is there once' $text 'abc ' 'Check one')
    $checks += New-AutoCheck 'the Panel hides' (Wait-RcPanel $Ctx $false)
    $back = Wait-RcClipboard { param($t) $t -ceq 'BEFORE' }
    $clip = ConvertTo-AutoNormText (Get-AutoClipboard)
    $checks += New-AutoCheck 'the clipboard holds BEFORE again' $back "it holds $(Format-AutoShort $clip)" ($clip -ceq $script:RcText['Check one'])
    return Resolve-AutoChecks $checks
}

function Invoke-RcShiftCopy($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 4: Shift+click Check one and read Notepad and the clipboard'
    $np = Enter-RcNotepad $Ctx 'abc'
    Set-AutoClipboard 'BEFORE'
    Invoke-RcUseItem $Ctx 'Check one' @('Shift')
    $copied = Wait-RcClipboard { param($t) $t -ceq $script:RcText['Check one'] }
    Wait-Auto 800
    $text = Read-RcNotepad $np
    $same = $null
    if ($null -ne $text) { $same = ($text -ceq 'abc') }
    $checks = @(New-AutoCheck 'nothing is typed' $same "read $(Format-AutoShort $text)" $true)
    $checks += New-AutoCheck 'the clipboard holds the item' $copied "it holds $(Format-AutoShort (Get-AutoClipboard))"
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

# The test page: its window title repeats what its box holds, as "rc-page [text] - Browser".
function Get-RcPage {
    foreach ($w in @(Get-AutoWindows -TitleLike 'rc-page*')) { return $w }
    return $null
}

function Read-RcPage {
    $w = Get-RcPage
    if ($w -and $w.Title -match '^rc-page \[(.*?)\]') { return $Matches[1] }
    return $null
}

# The test page in front with the cursor in its box, opened in the owner's own browser the first time.
function Enter-RcPage($Ctx, [switch]$Clear) {
    $w = Get-RcPage
    if (-not $w) {
        $p = Start-AutoProcess (Join-Path (Join-Path $Here 'release') 'browser-check.html')
        if (-not $p.Ok) { throw "could not open the test page: $($p.Reason)" }
        $w = Wait-AutoWindow -TitleLike 'rc-page*' -TimeoutMs 20000
        if (-not $w) { throw 'the test page did not open in a browser' }
        Wait-Auto 1500
    }
    $null = Set-AutoForeground $w.Hwnd
    Wait-Auto 400
    $avoid = @()
    $panel = Get-RcPanel $Ctx
    if ($panel) { $avoid = @($panel.Rect) }
    $pt = Get-AutoPointOutside (Get-AutoClientRect $w.Hwnd) $avoid
    if (-not $pt) { throw 'no free spot to click into the test page' }
    $null = Invoke-AutoClick $pt.X $pt.Y
    Wait-Auto 300
    $fg = Get-AutoForeground
    if (-not $fg -or $fg.Title -notlike 'rc-page*') { throw "the test page did not come to the front (front window: '$($fg.Title)')" }
    if ($Clear) {
        Send-AutoKeys @('Ctrl+A', 'Delete')
        Wait-Auto 400
        if ((Read-RcPage) -cne '') { throw 'could not empty the box of the test page' }
    }
}

function Wait-RcPageText([int]$TimeoutMs = 4000) {
    $n = [Math]::Max(1, [int]($TimeoutMs / 200))
    for ($i = 0; $i -lt $n; $i++) { if (Read-RcPage) { break }; Wait-Auto 200 }
    Wait-Auto 700
    return (Read-RcPage)
}

function Invoke-RcBrowser($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 5: paste Check one into a test page in your browser'
    Enter-RcPage $Ctx -Clear
    Invoke-RcUseItem $Ctx 'Check one'
    $checks = @(New-RcPasteCheck 'the text is in the box once' (Wait-RcPageText) '' 'Check one')
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

function Invoke-RcTerminal($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 6: paste a command into Command Prompt and see that it waits for Enter'
    $dir = Split-Path -Parent (New-AutoScratchFile $Ctx 'rc-terminal')
    $made = Join-Path $dir 'snipdeck-rc-check.txt'
    Remove-RcFile $made
    $p = Start-AutoProcess 'cmd.exe' @("/k title snipdeck-rc-cmd&cd /d `"$dir`"")
    if (-not $p.Ok) { throw "could not start Command Prompt: $($p.Reason)" }
    $w = Wait-AutoWindow -TitleLike '*snipdeck-rc-cmd*' -TimeoutMs 10000
    if (-not $w) { throw 'the Command Prompt window did not appear' }
    Wait-Auto 500
    if (-not (Set-AutoForeground $w.Hwnd) -or -not (Wait-AutoForeground $w.Hwnd 2000)) { throw 'Command Prompt did not come to the front' }
    $checks = @()
    try {
        Invoke-RcUseItem $Ctx 'Check command'
        Wait-Auto 1800
        $early = Test-RcFile $made
        $checks += New-AutoCheck 'the command waits for Enter' (-not $early) $(if ($early) { 'it ran by itself' } else { '' }) $true
        if (-not $early) {
            if (-not (Wait-AutoForeground $w.Hwnd 1500)) { throw 'Command Prompt is no longer in front' }
            Send-AutoKeys @('Enter')
            $ran = $false
            for ($i = 0; $i -lt 15 -and -not $ran; $i++) { Wait-Auto 200; $ran = Test-RcFile $made }
            $checks += New-AutoCheck 'it runs after Enter' $ran
        }
    } finally {
        Close-AutoWindow $w.Hwnd
        Remove-RcFile $made
    }
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

function Invoke-RcRichClipboard($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 7: copy bold text, paste Check one, and look whether the bold is still on the clipboard'
    $np = Enter-RcNotepad $Ctx 'abc '
    Set-AutoClipboardAs 'rich' 'Rich words 5512'
    Wait-Auto 600
    if ((Get-AutoClipboardRtf) -notlike '*\b *') { throw 'the formatted text could not be put on the clipboard' }
    Invoke-RcUseItem $Ctx 'Check one'
    $checks = @(New-RcPasteCheck 'the item is pasted' (Wait-RcNotepad $np 'abc ') 'abc ' 'Check one')
    $back = Wait-RcClipboard { param($t) $t -ceq 'Rich words 5512' }
    $checks += New-AutoCheck 'the words are back on the clipboard' $back "it holds $(Format-AutoShort (Get-AutoClipboard))"
    if ($back) {
        Wait-Auto 300
        $checks += New-AutoCheck 'they are still bold' ((Get-AutoClipboardRtf) -like '*\b *Rich words 5512*') '' $true
    }
    return Resolve-AutoChecks $checks
}

# Closing the window a paste would go to. Windows then puts another window in front, and which one is up to Windows:
# when it is Notepad, the Panel names Notepad and the text may go there. Anything else must stay as it was.
function Invoke-RcTargetGone($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 8: close the window a paste would go to, then click Check one'
    $np = Enter-RcNotepad $Ctx
    $w = Start-AutoTextWindow 'snipdeck-rc-target'
    if (-not $w) { throw 'the small test window did not appear' }
    if (-not (Set-AutoForeground $w.Hwnd) -or -not (Wait-AutoForeground $w.Hwnd 2000)) { throw 'the small test window did not come to the front' }
    Set-AutoClipboard 'BEFORE'
    if (-not (Show-RcChecks $Ctx)) { throw 'the Panel does not show the items of the prepared backup (step 2 restores them)' }
    $row = Find-RcItem $Ctx 'Check one'
    Close-AutoWindow $w.Hwnd
    Wait-Auto 900
    $fg = Get-AutoForeground
    $toNotepad = ($fg -and [long]$fg.Hwnd -eq [long]$np.Hwnd)
    if ($fg -and -not $toNotepad -and $fg.Pid -ne $Ctx.App.proc.Id -and -not (Test-RcDesktop $fg)) {
        $null = Set-RcPanel $Ctx $false
        return New-AutoResult 'unsure' "Windows put another window in front ('$($fg.Title)'), so nothing was clicked"
    }
    $null = Invoke-RcClick $Ctx $row
    Wait-Auto 1500
    $text = Read-RcNotepad $np
    $copied = ((ConvertTo-AutoNormText (Get-AutoClipboard)) -ceq $script:RcText['Check one'])
    $null = Set-RcPanel $Ctx $false
    if ($null -eq $text) { return New-AutoResult 'unsure' "Notepad's text cannot be read" }
    if ($toNotepad -and $text -ceq $script:RcText['Check one']) { return New-AutoResult 'pass' 'Windows put Notepad in front, the Panel then named Notepad, and the text went there once' }
    $checks = @(New-AutoCheck 'nothing is typed in the other window' ($text -ceq '') "read $(Format-AutoShort $text)" $true)
    $checks += New-AutoCheck 'the clipboard holds the item' $copied
    return Resolve-AutoChecks $checks
}

function Test-RcDesktop($W) { return (@('Progman', 'WorkerW', 'Shell_TrayWnd') -contains $W.Class) }

# ---------------------------------------------------------------- 9 to 11: triggers

# Types the trigger after $Prefix with real keys, holds $Key straight after, and returns Notepad's text.
function Invoke-RcTypeTrigger($Ctx, [string]$Prefix, [string]$Key = '') {
    $np = Enter-RcNotepad $Ctx $Prefix
    Send-AutoTyped $script:RcTrigger $Key 700
    $text = Wait-RcNotepad $np ($Prefix + $script:RcTrigger)
    $menu = $false
    if ($Key -eq 'Alt') { $g = Get-AutoGuiInfo $np.Hwnd; if ($g -and $g.InMenuMode) { $menu = $true; Send-AutoKeys @('Esc') } }
    return @{ Text = $text; Menu = $menu }
}

function New-RcTriggerCheck([string]$Name, $Text, [string]$Prefix) {
    $c = New-RcPasteCheck $Name $Text $Prefix 'Check two'
    # The trigger still there, whole, is a trigger that did not fire. Anything else is text that went wrong.
    if ($c.Ok -eq $false) { $c.Hard = ($Text -cne ($Prefix + $script:RcTrigger)) }
    return $c
}

function Invoke-RcTriggerHeld($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff "1.0 check, step 9: type $($script:RcTrigger) in Notepad, then again with Ctrl, Shift and Alt held straight after it"
    $null = Set-RcPanel $Ctx $false
    $checks = @()
    foreach ($key in '', 'Ctrl', 'Shift', 'Alt') {
        $r = Invoke-RcTypeTrigger $Ctx 'word ' $key
        $with = 'alone'
        if ($key) { $with = "with $key held" }
        $checks += New-RcTriggerCheck "$($script:RcTrigger) $with" $r.Text 'word '
        if ($key -eq 'Alt') { $checks += New-AutoCheck 'no menu opens' (-not $r.Menu) }
    }
    return Resolve-AutoChecks $checks
}

function Invoke-RcTriggerCaps($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff "1.0 check, step 10: hold Caps Lock for 2 seconds, turn its light off and type $($script:RcTrigger)"
    $null = Set-RcPanel $Ctx $false
    $was = Get-AutoCapsLock
    try {
        $null = Enter-RcNotepad $Ctx
        Send-AutoHold 'CapsLock' 2000
        Set-AutoCapsLock $false
        if (Get-AutoCapsLock) { throw 'Caps Lock could not be turned off' }
        $r = Invoke-RcTypeTrigger $Ctx 'word '
        return Resolve-AutoChecks @(New-RcTriggerCheck "$($script:RcTrigger) after a long Caps Lock" $r.Text 'word ')
    } finally { Set-AutoCapsLock $was }
}

function Invoke-RcHint($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 11: type ;r in Notepad, wait for the hint and press Tab'
    $null = Set-RcPanel $Ctx $false
    $np = Enter-RcNotepad $Ctx
    $start = $script:RcTrigger.Substring(0, 2)
    Send-AutoTyped $start
    $hint = Wait-RcElement $Ctx '*press Tab to insert*' '' 3000
    $names = $null
    if ($hint) { $names = ($hint.Name -clike 'Check two:*') }
    $checks = @(New-AutoCheck 'the hint names Check two' $names $(if ($hint) { $hint.Name } else { 'no hint was seen' }))
    if ($hint) {
        Send-AutoKeys @('Tab')
        $text = Wait-RcNotepad $np $start
        $checks += New-RcPasteCheck 'Tab inserts it' $text '' 'Check two'
        if ($text -clike "*`t*") { $checks[-1].Hard = $true }
        Send-AutoKeys @('Enter', 'Tab')
        Wait-Auto 400
        $after = Read-RcNotepad $np
        $checks += New-AutoCheck 'the next Tab is an ordinary tab' ($after -ceq "$text`n`t") "read $(Format-AutoShort $after 90)"
    }
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 12 to 14: secrets on the clipboard

# The test library clears a sensitive copy after 10 seconds. The secret still there after 15 is a clear failure.
function New-RcClearedCheck([string]$Name) {
    Wait-Auto 15000
    $clip = ConvertTo-AutoNormText (Get-AutoClipboard)
    $left = ($clip -ceq $script:RcText['Check secret'])
    return New-AutoCheck $Name (-not $left) $(if ($left) { 'it is still there' } else { '' }) $true
}

function Copy-RcSecret($Ctx) {
    Invoke-RcUseItem $Ctx 'Check secret' @('Shift')
    if (-not (Wait-RcClipboard { param($t) $t -ceq $script:RcText['Check secret'] })) { throw 'the secret was not copied, so nothing can be said about clearing it' }
}

function Invoke-RcSecretClears($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 12: copy Check secret, paste Check one straight after, and look at the clipboard 15 seconds later'
    $np = Enter-RcNotepad $Ctx
    Set-RcSecretSensitive $Ctx
    Copy-RcSecret $Ctx
    Invoke-RcUseItem $Ctx 'Check one'
    $checks = @(New-RcPasteCheck 'the paste in between works' (Wait-RcNotepad $np '') '' 'Check one')
    $checks += New-RcClearedCheck 'the secret is gone from the clipboard'
    return Resolve-AutoChecks $checks
}

# Types a word nobody else uses, selects it and presses the capture shortcut.
function Invoke-RcCaptureWord($Ctx, [string]$Word) {
    $null = Enter-RcNotepad $Ctx $Word
    Send-AutoKeys @('Ctrl+A', 'Ctrl+Alt+C')
    Wait-Auto 1200
}

# Takes the captured item away again with Ctrl+Z in the Panel, so that the list is as it was. A longer list would push
# "Check secret" under "+ New item" at the bottom edge, for the steps after this one too.
function New-RcUndoCheck($Ctx, [string]$Word) {
    # Shown by its shortcut, the Panel has the keyboard.
    $null = Set-RcPanel $Ctx $false
    $null = Set-RcPanel $Ctx $true
    Wait-Auto 300
    $fg = Get-AutoForeground
    $gone = $false
    if ($fg -and $fg.Pid -eq $Ctx.App.proc.Id) {
        Send-AutoKeys @('Ctrl+Z')
        for ($i = 0; $i -lt 12 -and -not $gone; $i++) { Wait-Auto 250; $gone = -not (Find-RcItem $Ctx $Word 250) }
    }
    return New-AutoCheck 'Ctrl+Z in the Panel takes the new item away again' $gone
}

function Invoke-RcCapture($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 13: capture a word with Ctrl+Alt+C, and look at the clipboard before and after'
    $id = Get-Date -Format 'HHmmss'
    $null = Enter-RcNotepad $Ctx
    if (-not (Show-RcChecks $Ctx)) { throw 'the Panel does not show the items of the prepared backup (step 2 restores them)' }
    $null = Set-RcPanel $Ctx $false
    Set-AutoClipboard 'BEFORE'
    Invoke-RcCaptureWord $Ctx "capword$id"
    $back = Wait-RcClipboard { param($t) $t -ceq 'BEFORE' }
    $clip = ConvertTo-AutoNormText (Get-AutoClipboard)
    $checks = @(New-AutoCheck 'the clipboard holds BEFORE again' $back "it holds $(Format-AutoShort $clip)" ($clip -ceq "capword$id"))
    $null = Set-RcPanel $Ctx $true
    $new = [bool](Find-RcItem $Ctx "capword$id")
    $checks += New-AutoCheck 'the word is a new item' $new
    if ($new) { $checks += New-RcUndoCheck $Ctx "capword$id" }
    Set-RcSecretSensitive $Ctx
    Copy-RcSecret $Ctx
    $null = Set-RcPanel $Ctx $false
    Invoke-RcCaptureWord $Ctx "second$id"
    $checks += New-RcClearedCheck 'after a capture the secret still goes'
    $null = Set-RcPanel $Ctx $true
    if (Find-RcItem $Ctx "second$id") { $checks += New-RcUndoCheck $Ctx "second$id" }
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

function Invoke-RcRecentPrivate($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 14: make one marked copy and one ordinary copy, then read Recent'
    $id = Get-Date -Format 'HHmmss'
    $null = Enter-RcNotepad $Ctx
    Set-AutoClipboardAs 'private' "hidden$id"
    Wait-Auto 1500
    Set-AutoClipboardAs 'plain' "ordinary$id"
    Wait-Auto 1500
    if (-not (Set-RcPanel $Ctx $true)) { throw 'the Panel did not open' }
    $tab = Wait-RcElement $Ctx 'Recent' '' 4000 'Snipdeck'
    if (-not $tab) { throw 'no Recent in the Panel' }
    $null = Invoke-RcClick $Ctx $tab
    $seen = [bool](Wait-RcElement $Ctx "*ordinary$id*" '' 4000 'Snipdeck')
    $leak = (@(Get-RcElements $Ctx "*hidden$id*").Count -gt 0)
    $checks = @(New-AutoCheck 'the ordinary copy is in Recent' $seen)
    # Not seen says something only once the list was read.
    $hidden = $null
    if ($leak) { $hidden = $false } elseif ($seen) { $hidden = $true }
    $checks += New-AutoCheck 'the marked copy is not' $hidden '' $true
    $tab = Wait-RcElement $Ctx 'Recent' '' 2000 'Snipdeck'
    if ($tab) { $null = Invoke-RcClick $Ctx $tab }
    $null = Show-RcChecks $Ctx
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 15: the docked Panel

function Set-RcDock($Ctx, [string]$Where) {
    Show-RcSetting $Ctx 'Dock to'
    $box = Wait-RcElement $Ctx 'Dock to' 'ComboBox' 4000 'Settings'
    if (-not (Select-RcRow $Ctx $box $Where)) { throw "could not choose '$Where' in Settings" }
    Wait-Auto 500
}

function Invoke-RcDock($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 15: dock the Panel at the right edge and measure it'
    Set-RcDock $Ctx 'Right edge'
    if (-not (Set-RcPanel $Ctx $true)) { throw 'the Panel did not open' }
    $rect = $null
    for ($i = 0; $i -lt 12; $i++) {
        Wait-Auto 400
        $p = Get-RcPanel $Ctx
        if (-not $p) { continue }
        $now = Get-AutoFrameRect $p.Hwnd
        if ($rect -and $now.L -eq $rect.L -and $now.T -eq $rect.T -and $now.R -eq $rect.R -and $now.B -eq $rect.B) { break }
        $rect = $now
    }
    if (-not $rect) { throw 'the Panel went away' }
    $p = Get-RcPanel $Ctx
    if (-not $p) { throw 'the Panel went away' }
    $work = Get-AutoWorkArea $p.Hwnd
    $tol = [int](12 * (Get-AutoDpiScale $p.Hwnd))
    $inside = ($rect.L -ge $work.L - $tol -and $rect.T -ge $work.T - $tol -and $rect.R -le $work.R + $tol -and $rect.B -le $work.B + $tol)
    $where = "Panel $($rect.L),$($rect.T)-$($rect.R),$($rect.B); free area $($work.L),$($work.T)-$($work.R),$($work.B)"
    $checks = @(New-AutoCheck 'no part is under the taskbar or off the screen' $inside $where $true)
    $checks += New-AutoCheck 'it is at the right edge' ([Math]::Abs($rect.R - $work.R) -le 2 * $tol)
    Set-RcDock $Ctx 'Floating'
    Close-RcWindows $Ctx
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 16 to 18: the password

# Types a password into the unlock window. Returns 'refused', 'open' (it went away) or 'unclear'.
function Invoke-RcUnlock($Ctx, [string]$Password, [bool]$Fresh = $true) {
    Set-RcField $Ctx 'Master password' $Password 'Unlock *'
    Assert-RcPress $Ctx 'Unlock' 'Button' 3000 'Unlock *'
    for ($i = 0; $i -lt 40; $i++) {
        Wait-Auto 250
        if (@(Get-AutoWindows -ProcessId $Ctx.App.proc.Id -TitleLike 'Unlock *').Count -eq 0) { return 'open' }
        # An earlier refusal may still be on show: it counts only for the first try.
        if ($Fresh -and @(Get-RcElements $Ctx 'That password is not right*' '' 'Unlock *').Count -gt 0) { return 'refused' }
    }
    return 'unclear'
}

function New-RcPasswordChecks($Ctx) {
    $wrong = Invoke-RcUnlock $Ctx 'wrong-password'
    New-AutoCheck 'a wrong password is refused' ($wrong -eq 'refused') $wrong ($wrong -eq 'open')
    if ($wrong -ne 'open') {
        $right = Invoke-RcUnlock $Ctx $script:RcPassword $false
        New-AutoCheck 'the right password opens it' ($right -eq 'open') $right
    }
}

function Invoke-RcLock($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 16: set a password, lock, and ask for Check secret'
    $np = Enter-RcNotepad $Ctx
    Set-RcSecretSensitive $Ctx
    $null = Set-RcPanel $Ctx $false
    Show-RcSetting $Ctx 'Master password'
    if (-not (Wait-RcElement $Ctx 'Change?' 'Button' 1500 'Settings')) {
        Assert-RcPress $Ctx 'Set password?' 'Button' 4000 'Settings'
        Set-RcField $Ctx 'New password' $script:RcPassword
        Set-RcField $Ctx 'Repeat the new password' $script:RcPassword
        Assert-RcPress $Ctx 'Set password' 'Button'
    }
    if (-not (Wait-RcElement $Ctx 'Lock now' 'Button' 10000 'Settings')) { throw 'the password was not set' }
    Assert-RcPress $Ctx 'Lock now' 'Button' 2000 'Settings'
    $checks = @(New-AutoCheck 'Settings says that it is locked' ([bool](Wait-RcElement $Ctx 'Unlock?' 'Button' 4000 'Settings')) '' $false $false)
    Close-RcWindows $Ctx
    $np = Enter-RcNotepad $Ctx
    Set-AutoClipboard 'BEFORE'
    Invoke-RcUseItem $Ctx 'Check secret'
    $asked = [bool](Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Unlock *' -TimeoutMs 5000)
    $secret = $script:RcText['Check secret']
    $out = ("$(Read-RcNotepad $np)".Contains($secret) -or (Get-AutoClipboard) -ceq $secret)
    $checks += New-AutoCheck 'the locked secret is not given out' (-not $out) '' $true
    $checks += New-AutoCheck 'the password is asked for' $asked
    if ($asked) {
        $checks += @(New-RcPasswordChecks $Ctx)
        $checks += New-AutoCheck 'the Panel is back by itself' (Wait-RcPanel $Ctx $true 5000)
    }
    $null = Set-RcPanel $Ctx $false
    return Resolve-AutoChecks $checks
}

# The newest file that "Back up now" made, with the date as Settings writes it. An automatic backup has no time in its name.
function Find-RcManualBackup([string[]]$Names) {
    foreach ($name in @($Names | Sort-Object -Descending)) {
        if ($name -match '^snipdeck-backup-(\d{4})(\d\d)(\d\d)-(\d\d)(\d\d)(\d\d)(_|\.)') {
            return @{ Name = $name; Date = '{0}-{1}-{2} {3}:{4}:{5}' -f $Matches[1], $Matches[2], $Matches[3], $Matches[4], $Matches[5], $Matches[6] }
        }
    }
    return $null
}

# "Back up now" in the first library. Returns the new file's name and the date Settings shows for it.
function New-RcBackup($Ctx) {
    $before = @(Get-RcBackupNames $Ctx 'rc-a')
    Show-RcSetting $Ctx 'Backup folder'
    Assert-RcPress $Ctx 'Back up now' 'Button' 6000 'Settings'
    for ($i = 0; $i -lt 60; $i++) {
        Wait-Auto 250
        $new = Find-RcManualBackup @(Get-RcBackupNames $Ctx 'rc-a' | Where-Object { $before -notcontains $_ })
        if ($new) { Wait-Auto 1500; return $new }   # the row and the file are both complete by then
    }
    throw 'no new backup file was written'
}

function Get-RcRestoredChecks($Ctx, [bool]$WithSecret) {
    Close-RcWindows $Ctx
    $null = Enter-RcNotepad $Ctx
    $shown = Show-RcChecks $Ctx
    New-AutoCheck 'Check one is there' $shown
    if ($shown) {
        $secret = [bool](Find-RcItem $Ctx 'Check secret' 2000)
        if ($WithSecret) { New-AutoCheck 'Check secret is there' $secret '' $true }
        else { New-AutoCheck 'Check secret is not there' (-not $secret) '' $true }
    }
    $null = Set-RcPanel $Ctx $false
}

function Invoke-RcPasswordBackup($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 17: make a backup with a password and restore it in a second, empty library'
    $file = New-RcBackup $Ctx
    foreach ($lib in 'rc-b', 'rc-c') { Copy-RcBackup $Ctx 'rc-a' $file.Name $lib }
    Start-AutoApp $Ctx (Get-RcDataArgs 'rc-b')
    Assert-RcApp $Ctx
    $round = Invoke-RcRestoreRound $Ctx $file.Date
    $checks = @(New-AutoCheck 'it asks for the password of the backup' ($round -eq 'password') "result: $round")
    if ($round -eq 'password') {
        $checks += @(New-RcPasswordChecks $Ctx)
        Wait-Auto 1000
        $round = Invoke-RcRestoreRound $Ctx $file.Date
        $checks += New-AutoCheck 'the second Restore goes through' ($round -eq 'restored') "result: $round"
        if ($round -eq 'restored') { $checks += @(Get-RcRestoredChecks $Ctx $true) }
    }
    return Resolve-AutoChecks $checks
}

function Invoke-RcPasswordCancel($Ctx) {
    Assert-RcApp $Ctx
    $file = Find-RcManualBackup (Get-RcBackupNames $Ctx 'rc-c')
    if (-not $file) { return New-AutoResult 'unsure' 'the backup of the step before this one is missing: do that step first' }
    Enter-AutoHandsOff '1.0 check, step 18: restore the same backup in a third library, without its password'
    $round = Invoke-RcRestoreRound $Ctx $file.Date
    $checks = @(New-AutoCheck 'it asks for the password of the backup' ($round -eq 'password') "result: $round")
    if ($round -eq 'password') {
        Assert-RcPress $Ctx 'Cancel' 'Button' 3000 'Unlock *'
        $checks += New-AutoCheck 'it says that nothing was restored' ([bool](Wait-RcElement $Ctx 'Nothing was restored*' '' 5000))
        $round = Invoke-RcRestoreRound $Ctx $file.Date
        $checks += New-AutoCheck 'the second Restore goes through' ($round -eq 'restored') "result: $round"
        if ($round -eq 'restored') {
            $checks += New-AutoCheck 'it says that 1 sensitive item was left out' ([bool](Wait-RcElement $Ctx '*1 sensitive item was left out*' '' 4000))
            $checks += @(Get-RcRestoredChecks $Ctx $false)
        }
    }
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 19: a library that cannot be opened

function Invoke-RcStartFailure($Ctx) {
    Enter-AutoHandsOff '1.0 check, step 19: hold a test library open, start Snipdeck on it and read the window'
    $hold = Open-RcHold $Ctx 'rc-d'
    $checks = @()
    try {
        Start-AutoApp $Ctx (Get-RcDataArgs 'rc-d')
        $w = $null
        if (Test-AutoAppRunning $Ctx) { $w = Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Snipdeck couldn?t start' -TimeoutMs 15000 }
        $checks += New-AutoCheck 'the window comes up' ([bool]$w)
        if ($w) {
            $checks += New-AutoCheck 'it says that the library could not be opened' ([bool](Wait-RcElement $Ctx 'Snipdeck couldn?t open your library*' '' 4000))
            $field = Wait-RcElement $Ctx 'Your data folder' 'Edit' 2000
            $named = $null
            if ($field) { $named = ("$($field.Value)" -like '*rc-d*') }
            $checks += New-AutoCheck 'it names the folder' $named $(if ($field) { $field.Value } else { 'the field was not found' })
            Assert-RcPress $Ctx 'Quit' 'Button'
            $gone = $false
            for ($i = 0; $i -lt 25 -and -not $gone; $i++) { Wait-Auto 200; $gone = -not (Test-AutoAppRunning $Ctx) }
            $checks += New-AutoCheck 'Quit ends it' $gone
        }
    } finally { Close-RcHold $hold }
    $checks += New-AutoCheck 'the library was not replaced' (Test-RcHeldLibraryKept $Ctx 'rc-d') '' $true
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 20 and 22: entries in Windows

# Presses a switch in Settings until what it writes in Windows is $On (at most twice: it may have stood the other way).
function Set-RcSwitch($Ctx, [string]$Name, [bool]$On, [scriptblock]$Read) {
    for ($try = 0; $try -lt 2; $try++) {
        for ($i = 0; $i -lt 12; $i++) {
            if ([bool](& $Read) -eq $On) { return $true }
            if ($i -eq 0) { Assert-RcPress $Ctx $Name '' 4000 'Settings' }
            Wait-Auto 250
        }
    }
    return ([bool](& $Read) -eq $On)
}

function Invoke-RcAutostart($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 20: turn Start with Windows on and off and read the start-up entry'
    $exe = Get-RcExePath $Ctx
    try {
        Clear-AutoOwnEntries
        Show-RcSetting $Ctx 'Start with Windows'
        $on = Set-RcSwitch $Ctx 'Start with Windows' $true { Get-AutoRunEntry }
        $entry = Get-AutoRunEntry
        $checks = @(New-AutoCheck 'on writes the start-up entry' $on)
        if ($on) {
            $checks += New-AutoCheck 'the entry starts this copy' (Test-RcCommandOf $entry $exe) "it is $(Format-AutoShort $entry 120)"
            $off = Set-RcSwitch $Ctx 'Start with Windows' $false { Get-AutoRunEntry }
            $checks += New-AutoCheck 'off removes it' $off '' $true
        }
    } finally { $null = Restore-AutoOwnEntries -Keep }
    Close-RcWindows $Ctx
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 21: the Picker remembers per program

function Open-RcPicker($Ctx) {
    Send-AutoKeys @('Ctrl+Shift+Space')
    $w = Wait-AutoWindow -ProcessId $Ctx.App.proc.Id -TitleLike 'Snipdeck: search items' -TimeoutMs 4000
    if (-not $w) { throw 'the Picker did not open' }
    if (-not (Wait-AutoForeground $w.Hwnd 2000)) { throw 'the Picker did not take the keyboard' }
    Wait-Auto 500
}

function Get-RcPickerFirst($Ctx) {
    Open-RcPicker $Ctx
    $e = Wait-RcElement $Ctx '*' 'ListItem' 3000 'Snipdeck: search items'
    Send-AutoKeys @('Esc')
    Wait-Auto 500
    if ($e) { return $e.Name }
    return ''
}

function Invoke-RcPickerItem($Ctx, [string]$Name) {
    Open-RcPicker $Ctx
    Send-AutoTyped $Name.ToLowerInvariant()
    Wait-Auto 700
    Send-AutoKeys @('Enter')
}

function Invoke-RcPickerPerApp($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 21: use Check one in Notepad and Check two in the test page through the Picker, then open it again'
    $null = Set-RcPanel $Ctx $false
    $np = Enter-RcNotepad $Ctx
    Invoke-RcPickerItem $Ctx 'Check one'
    $checks = @(New-RcPasteCheck 'the Picker pastes into Notepad' (Wait-RcNotepad $np '') '' 'Check one')
    Enter-RcPage $Ctx -Clear
    Invoke-RcPickerItem $Ctx 'Check two'
    $checks += New-RcPasteCheck 'and into the test page' (Wait-RcPageText) '' 'Check two'
    $null = Enter-RcNotepad $Ctx
    $first = Get-RcPickerFirst $Ctx
    $checks += New-AutoCheck 'over Notepad it starts with Check one' ($first -clike 'Check one*') "first: $(Format-AutoShort $first)" ($first -clike 'Check two*')
    Enter-RcPage $Ctx
    $first = Get-RcPickerFirst $Ctx
    $checks += New-AutoCheck 'over the test page it starts with Check two' ($first -clike 'Check two*') "first: $(Format-AutoShort $first)" ($first -clike 'Check one*')
    return Resolve-AutoChecks $checks
}

# ---------------------------------------------------------------- 22: a file from Explorer

function Invoke-RcExplorer($Ctx) {
    Assert-RcApp $Ctx
    Enter-AutoHandsOff '1.0 check, step 22: turn on the Explorer entry and save a file with its command'
    $id = Get-Date -Format 'HHmmss'
    $file = Join-Path (Split-Path -Parent (New-AutoScratchFile $Ctx 'rc-explorer')) "rc-explorer-$id.txt"
    $words = "Saved from Explorer $id"
    Set-RcFile $file $words
    $entry = 'Show Snipdeck in the Explorer right-click menu'
    $exe = Get-RcExePath $Ctx
    try {
        Clear-AutoOwnEntries
        $null = Enter-RcNotepad $Ctx
        $null = Show-RcChecks $Ctx
        $null = Set-RcPanel $Ctx $false
        Show-RcSetting $Ctx 'Explorer'
        $on = Set-RcSwitch $Ctx $entry $true { Get-AutoExplorerCommand }
        $command = Get-AutoExplorerCommand
        $checks = @(New-AutoCheck 'the entry is written' $on)
        $checks += New-AutoCheck 'its command starts this copy' ((Test-RcCommandOf $command $exe) -and $command.Contains('%1')) "it is $(Format-AutoShort $command 120)"
        if ($checks[1].Ok) {
            Invoke-AutoCommandLine ($command.Replace('%1', $file)) (Get-RcLibDir $Ctx 'rc-a')
            Wait-Auto 2000
            $null = Set-RcPanel $Ctx $true
            $item = Wait-RcElement $Ctx "*$id*" 'ListItem' 5000 'Snipdeck'
            $checks += New-AutoCheck 'the file is a new item' ([bool]$item)
            $null = Set-RcPanel $Ctx $false
            # From here the owner has the mouse.
            $null = Start-AutoProcess 'explorer.exe' @("/select,`"$file`"")
            Stop-AutoMouseGuard
            $script:AutoState.Deadline = [datetime]::MaxValue
            $shows = Request-AutoOwnerOk "Your turn: a folder is open with the file rc-explorer-$id.txt. Right-click it (Windows 11: then Show more options). Is `"Save contents to Snipdeck`" there, with the Snipdeck icon? Do not click it: it would save to your own Snipdeck."
            $checks += New-AutoCheck 'you see the entry in Explorer' ([bool]$shows)
        }
        $off = Set-RcSwitch $Ctx $entry $false { Get-AutoExplorerCommand }
        $checks += New-AutoCheck 'turning it off removes it' $off
    } finally { $null = Restore-AutoOwnEntries -Keep }
    Close-RcWindows $Ctx
    return Resolve-AutoChecks $checks
}
