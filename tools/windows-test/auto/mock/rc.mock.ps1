<#
  The simulated Snipdeck of the 1.0 check (auto/rc.ps1): four test libraries, the Panel, Main, Settings, the Picker, the
  password window, menus, a browser page, Command Prompt and a plain text window. Loaded after primitives.mock.ps1, which
  hands over to it when the part under test is RC. Every element carries what happens when it is pressed or clicked, so a
  step that looks for the wrong name or clicks the wrong place gets nowhere here either. Time is counted, not waited for.
  Faults (a wrong app or an unusual PC), by step:
    1 HotkeyDead PanelNoKeys PanelKeepsKeys; 2 RestoreLoses; 3 to 8 NoPaste DoublePaste NoRestore ShiftPastes RunsCommand PlainRestore
    FrontDesktop FrontOther PasteBlind; 9 to 11 TriggerDead TriggerEats TriggerMenu CapsStuck NoHint HintTab;
    12 to 14 SecretStays CaptureKeeps CaptureStopsClear UndoDead RecentLeak RecentEmpty; 15 UnderTaskbar DockLeft;
    16 to 18 LockLeaks WrongAccepted PanelGone SecretLost SecretLeft NoPasswordAsked; 19 ReplacesLibrary NoFailWindow;
    20 to 22 RunStays RunOther PickerGlobal ExplorerDead
#>

function New-MockLib { return @{ Items = (New-Object System.Collections.ArrayList); Board = 'My Snippets'; Checks = $false; Password = ''; Locked = $false; Dock = 'Floating'; Backups = (New-Object System.Collections.ArrayList) } }

function New-MockItem([string]$Name, [string]$Text, [string]$Trigger = '', [bool]$Sensitive = $false) { return @{ Name = $Name; Text = $Text; Trigger = $Trigger; Sensitive = $Sensitive } }

function Get-MockPrepared {
    return @((New-MockItem 'Check one' $script:RcText['Check one']), (New-MockItem 'Check two' $script:RcText['Check two'] $script:RcTrigger),
        (New-MockItem 'Check command' $script:RcText['Check command']), (New-MockItem 'Check secret' $script:RcText['Check secret']))
}

# The state of the simulated app. It outlives a restart of the app, as files do.
function Initialize-MockRc {
    $rc = @{
        Libs = @{ 'rc-a' = (New-MockLib); 'rc-b' = (New-MockLib); 'rc-c' = (New-MockLib) }; Lib = 'rc-a'; Now = 0; ClearAt = 0; Running = $true
        Rtf = ''; Recent = (New-Object System.Collections.ArrayList); RecentOpen = $false; Fields = @{}; Focus = ''; Query = ''; Notice = ''; Confirm = ''
        Unlock = $null; Menu = @(); Caps = $false; Hint = $false; Entries = @{ Run = 'the entry of the owner'; Explorer = '' }; Own = $null; Files = @{}
        Held = $false; LibraryKept = $true; PerApp = @{}; LastUsed = 'Check one'; FormOpen = $false; Seconds = 0
    }
    [void]$rc.Libs['rc-a'].Backups.Add(@{ Name = 'snipdeck-backup-20260101.snipdeck'; Date = '2026-01-01'; Items = (Get-MockPrepared); Password = '' })
    $script:Mock.Rc = $rc
}

# As after step 2: the prepared items are there and Check secret is sensitive.
function Set-MockRcRestored {
    $lib = $script:Mock.Rc.Libs['rc-a']
    foreach ($i in (Get-MockPrepared)) { [void]$lib.Items.Add($i) }
    $lib.Items[3].Sensitive = $true
    $lib.Checks = $true
}

function Get-MockLib { return $script:Mock.Rc.Libs[$script:Mock.Rc.Lib] }

function New-MockRcApp($Ctx) {
    if (-not $script:Mock.Rc) { Initialize-MockRc }
    $rc = $script:Mock.Rc
    foreach ($k in @($script:Mock.Windows.Keys)) { if (@('panel', 'rc') -contains $script:Mock.Windows[$k].Kind) { $script:Mock.Windows.Remove($k) } }
    $rc.Lib = (([string]$Ctx.App.norm.argList[1]) -split '\\')[1]
    $rc.Running = $true; $rc.Notice = ''; $rc.Confirm = ''; $rc.Unlock = $null; $rc.Menu = @(); $rc.RecentOpen = $false; $rc.FormOpen = $false; $rc.Hint = $false
    $rc.Pid = $Ctx.App.proc.Id
    if ($rc.Lib -eq 'rc-d') {
        if ($script:Mock.Faults.ReplacesLibrary) { $rc.LibraryKept = $false }
        if (-not $script:Mock.Faults.NoFailWindow) { Show-MockRcWindow 260 "Snipdeck couldn$([char]0x2019)t start" 600 200 1200 700; Set-MockForeground 260 }
        return
    }
    $lib = Get-MockLib
    if ($lib.Password) { $lib.Locked = $true }
    Show-MockRcPanel
}

function Show-MockRcWindow([long]$Hwnd, [string]$Title, [int]$L, [int]$T, [int]$R, [int]$B, [string]$Kind = 'rc') {
    [void](Add-MockWindow @{ Hwnd = $Hwnd; Title = $Title; Class = 'Window Class'; Pid = $script:Mock.Rc.Pid; Process = 'snipdeck-app'; Kind = $Kind; Rect = @{ L = $L; T = $T; R = $R; B = $B } })
}

function Show-MockRcPanel {
    $r = @(1560, 200, 1860, 900)
    if ((Get-MockLib).Dock -eq 'Right edge') {
        $r = @(1620, 0, 1920, 1040)
        if ($script:Mock.Faults.UnderTaskbar) { $r = @(1620, 0, 1920, 1080) }
        if ($script:Mock.Faults.DockLeft) { $r = @(0, 0, 300, 1040) }
    }
    Show-MockRcWindow 200 'Snipdeck' $r[0] $r[1] $r[2] $r[3] 'panel'
}

# The shortcut and a second start give the Panel the keyboard; hiding it gives the keyboard back to the target.
function Show-MockRcPanelWithKeys { Show-MockRcPanel; if (-not $script:Mock.Faults.PanelNoKeys) { $script:Mock.Fg = [long]200 } }

function Hide-MockRcPanel {
    $script:Mock.Windows.Remove('200')
    if ($script:Mock.Fg -ne 200) { return }
    $script:Mock.Fg = $script:Mock.Target
    if ($script:Mock.Faults.PanelKeepsKeys) { Show-MockRcWindow 205 'Snipdeck' 0 0 50 50; $script:Mock.Fg = [long]205 }
}

function Hide-MockRcWindow([long]$Hwnd) {
    $script:Mock.Windows.Remove([string]$Hwnd)
    if ($script:Mock.Fg -ne $Hwnd) { return }
    $script:Mock.Fg = [long]10
    foreach ($w in $script:Mock.Windows.Values) { if (@('panel', 'wizard') -notcontains $w.Kind) { Set-MockForegroundQuiet $w.Hwnd } }
    # Windows picks what comes to the front next.
    if ($Hwnd -eq 295 -and $script:Mock.Faults.FrontDesktop) {
        [void](Add-MockWindow @{ Hwnd = [long]20; Title = 'Program Manager'; Class = 'Progman'; Pid = 77; Process = 'explorer'; Kind = 'desktop'; Rect = @{ L = 0; T = 0; R = 1; B = 1 } })
        $script:Mock.Fg = [long]20; $script:Mock.Target = [long]20
    } elseif ($Hwnd -eq 295 -and $script:Mock.Faults.FrontOther) { $script:Mock.Fg = [long]10; $script:Mock.Target = [long]10 }
    elseif ($Hwnd -eq 295) { Set-MockForeground $script:Mock.Fg }
}

function Set-MockForegroundQuiet([long]$Hwnd) { $script:Mock.Fg = $Hwnd }

# ---------------------------------------------------------------- what the app does

function Set-MockRcClip([string]$Text, [string]$Rtf = '') { $script:Mock.Clip = $Text; $script:Mock.Rc.Rtf = $Rtf; $script:Mock.Seq++; $script:Mock.Rc.ClearAt = 0 }

function Add-MockRcText($Window, [string]$Text) {
    $Window.Text += $Text; $Window.SelectAll = $false
    if ($Window.Kind -eq 'page') { $Window.Title = "rc-page [$($Window.Text)] - Browser" }
}

# Pastes into the window the Panel names. $true when there was one.
function Invoke-MockRcPaste([string]$Text) {
    $f = $script:Mock.Faults
    $t = Get-MockWindow $script:Mock.Target
    if ($f.PasteBlind) { foreach ($w in $script:Mock.Windows.Values) { if ($w.Kind -eq 'notepad') { $t = $w } } }
    if (-not $t -or @('notepad', 'page', 'cmd', 'form') -notcontains $t.Kind) { return $false }
    if ($f.NoPaste) { return $true }
    Add-MockRcText $t $Text
    if ($f.DoublePaste) { Add-MockRcText $t $Text }
    if ($t.Kind -eq 'cmd' -and $f.RunsCommand) { Invoke-MockRcCommand $t }
    if ($f.NoRestore) { Set-MockRcClip $Text }
    if ($f.PlainRestore) { $script:Mock.Rc.Rtf = '' }
    return $true
}

function Invoke-MockRcCommand($Cmd) {
    if ($Cmd.Text -ceq $script:RcText['Check command']) { $script:Mock.Rc.Files['snipdeck-rc-check.txt'] = 'done' }
    $Cmd.Text = ''
}

function Invoke-MockRcUse($Item, [bool]$Copy) {
    $rc = $script:Mock.Rc; $lib = Get-MockLib
    if ($Item.Sensitive -and $lib.Locked) {
        if ($script:Mock.Faults.LockLeaks) { [void](Invoke-MockRcPaste $Item.Text) }
        $rc.Unlock = @{ For = 'library'; Wrong = $false }
        Hide-MockRcPanel
        Show-MockRcWindow 230 'Unlock Snipdeck' 700 300 1100 600; Set-MockForeground 230
        return
    }
    if ($Copy -and $script:Mock.Faults.ShiftPastes) { $Copy = $false }
    if ($Copy -or -not (Invoke-MockRcPaste $Item.Text)) {
        Set-MockRcClip $Item.Text
        if ($Item.Sensitive -and -not $script:Mock.Faults.SecretStays) { $rc.ClearAt = $rc.Now + 10000 }
        return
    }
    $t = Get-MockWindow $script:Mock.Target
    if ($t) { $rc.PerApp[$t.Process] = $Item.Name }
    $rc.LastUsed = $Item.Name
    Hide-MockRcPanel
}

# Restore as Settings does it: the password first, then everything that can be read.
function Invoke-MockRcRestore($Backup) {
    $rc = $script:Mock.Rc; $lib = Get-MockLib
    $locked = ($Backup.Password -and $rc.Lib -ne 'rc-a' -and -not $Backup.Open)
    if ($locked -and -not $Backup.Cancelled -and -not $script:Mock.Faults.NoPasswordAsked) {
        $rc.Unlock = @{ For = 'backup'; Wrong = $false; Backup = $Backup }
        Show-MockRcWindow 230 "Unlock this backup$([char]0x2019)s sensitive items" 700 300 1100 600; Set-MockForeground 230
        return
    }
    $n = 0; $left = 0
    foreach ($i in $Backup.Items) {
        if ($locked -and $i.Sensitive -and -not $script:Mock.Faults.SecretLeft) { $left++; continue }
        if ($i.Sensitive -and $script:Mock.Faults.SecretLost) { continue }
        if ($script:Mock.Faults.RestoreLoses -and $i.Name -eq 'Check two') { continue }
        if (@($lib.Items | Where-Object { $_.Name -eq $i.Name }).Count) { continue }
        [void]$lib.Items.Add((New-MockItem $i.Name $i.Text $i.Trigger $i.Sensitive)); $n++
    }
    if ($n) { $lib.Checks = $true; $rc.Notice = "Restored $n items from the backup" } else { $rc.Notice = 'Nothing to restore: your library already has everything in that backup' }
    if ($left) { $rc.Notice += ". $left sensitive item was left out: it needs the password" }
}

function Invoke-MockRcUnlock {
    $rc = $script:Mock.Rc
    $right = ($rc.Fields['Master password'] -ceq $script:RcPassword)
    if (-not $right -and -not $script:Mock.Faults.WrongAccepted) { $rc.Unlock.Wrong = $true; return }
    if ($rc.Unlock.For -eq 'backup') { $rc.Unlock.Backup.Open = $true; $rc.Notice = 'Password accepted. Restore or rebuild again to bring back the sensitive items.' }
    else { (Get-MockLib).Locked = $false; if (-not $script:Mock.Faults.PanelGone) { Show-MockRcPanel } }
    $rc.Unlock = $null
    Hide-MockRcWindow 230
}

function Add-MockRcBackup {
    $rc = $script:Mock.Rc; $lib = Get-MockLib
    $rc.Seconds++
    $copy = @($lib.Items | ForEach-Object { New-MockItem $_.Name $_.Text $_.Trigger $_.Sensitive })
    [void]$lib.Backups.Add(@{ Name = ('snipdeck-backup-20261224-1015{0:00}_00c0ffee00c0ffee.snipdeck' -f $rc.Seconds); Date = ('2026-12-24 10:15:{0:00}' -f $rc.Seconds); Items = $copy; Password = $lib.Password })
}

function Add-MockRcRecent([string]$Text) { if (-not $script:Mock.Faults.RecentEmpty) { $script:Mock.Rc.Recent.Insert(0, $Text) } }

# ---------------------------------------------------------------- what is in each window

# $Act and $RightAct are called with $Of: what the element stands for.
function New-MockEl([string]$Name, [string]$Type, [scriptblock]$Act = $null, [scriptblock]$RightAct = $null, [string]$Value = '', [bool]$Press = $true, $Of = $null) {
    return @{ Name = $Name; Type = $Type; Act = $Act; RightAct = $RightAct; Value = $Value; Press = $Press; Of = $Of }
}

function New-MockField([string]$Name) { return (New-MockEl $Name 'Edit' { param($n) $script:Mock.Rc.Focus = $n } $null ([string]$script:Mock.Rc.Fields[$Name]) $false $Name) }

# Text of rows in the Panel: a hidden secret shows its title alone.
function Get-MockRowName($Item) { if ($Item.Sensitive) { return $Item.Name }; return "$($Item.Name), $($Item.Text)" }

function Get-MockRcContent([long]$Hwnd) {
    $rc = $script:Mock.Rc; $lib = Get-MockLib
    switch ($Hwnd) {
        200 {
            New-MockEl "Board: $($lib.Board), list: $($lib.Board)" 'Button' {
                $script:Mock.Rc.Menu = @(foreach ($b in 'My Snippets', 'Checks') { if ($b -eq 'Checks' -and -not (Get-MockLib).Checks) { continue }; New-MockEl $b 'ListItem' { param($n) (Get-MockLib).Board = $n; $script:Mock.Rc.RecentOpen = $false } -Of $b })
            } $null '' $false
            if ($rc.RecentOpen) { foreach ($t in $rc.Recent) { New-MockEl $t 'ListItem' } }
            elseif ($lib.Board -eq 'Checks') {
                $row = 0
                foreach ($i in $lib.Items) {
                    # The fifth row lies under "+ New item" at the bottom edge: a click there does not reach it.
                    $row++
                    if ($row -gt 4) { New-MockEl (Get-MockRowName $i) 'ListItem' $null $null '' $false; continue }
                    New-MockEl (Get-MockRowName $i) 'ListItem' { param($item) Invoke-MockRcUse $item ($script:Mock.Held.ContainsKey('Shift')) } {
                        param($item) $script:Mock.Rc.Menu = @((New-MockEl 'Edit' 'ListItem'), (New-MockEl 'Sensitive' 'ListItem' { param($item) $item.Sensitive = -not $item.Sensitive } -Of $item))
                    } '' $false $i
                }
            } else { New-MockEl 'Email sign-off, Kind regards' 'ListItem' }
            New-MockEl 'Recent' 'TabItem' { $script:Mock.Rc.RecentOpen = -not $script:Mock.Rc.RecentOpen }
        }
        210 { New-MockEl 'Settings' 'Button' { Show-MockRcWindow 220 'Settings' 500 100 1300 1000; Set-MockForeground 220; $script:Mock.Rc.Fields['Search settings'] = '' } }
        220 { Get-MockRcSettings }
        230 {
            New-MockField 'Master password'
            New-MockEl 'Unlock' 'Button' { Invoke-MockRcUnlock }
            New-MockEl 'Cancel' 'Button' {
                $u = $script:Mock.Rc.Unlock; $script:Mock.Rc.Unlock = $null
                if ($u.For -eq 'backup') { $u.Backup.Cancelled = $true; $script:Mock.Rc.Notice = 'Nothing was restored. Restore or rebuild again to go on without the sensitive items.' }
                Hide-MockRcWindow 230
            }
            if ($rc.Unlock -and $rc.Unlock.Wrong) { New-MockEl 'That password is not right. Try again.' 'Text' }
        }
        240 {
            New-MockField 'Search'
            foreach ($i in (Get-MockRcResults)) { New-MockEl (Get-MockRowName $i) 'ListItem' }
        }
        260 {
            New-MockEl "Snipdeck couldn$([char]0x2019)t open your library" 'Text'
            New-MockEl 'Your data folder' 'Edit' $null $null 'C:\snipdeck\spikes-results\rc-d' $false
            foreach ($b in 'Try again', "Start a new library$([char]0x2026)", 'Open data folder') { New-MockEl $b 'Button' }
            New-MockEl 'Quit' 'Button' { $script:Mock.Rc.Running = $false; Hide-MockRcWindow 260 }
        }
        250 { $rc.Menu }
        270 { New-MockEl 'Check two: press Tab to insert' 'Text' }
    }
}

# Only the rows the search field leaves over are in sight, as in the app.
function Get-MockRcSettings {
    $rc = $script:Mock.Rc; $lib = Get-MockLib
    $dots = [string][char]0x2026
    New-MockField 'Search settings'
    switch ([string]$rc.Fields['Search settings']) {
        '' { New-MockEl 'Jump to a section' 'ComboBox' }
        'Backup folder' {
            New-MockEl 'Back up now' 'Button' { Add-MockRcBackup }
            foreach ($b in $lib.Backups) {
                New-MockEl "Manual backup of $($b.Date)" 'Text'
                New-MockEl "Restore the backup of $($b.Date)" 'Button' { param($one) $script:Mock.Rc.Notice = ''; $script:Mock.Rc.Confirm = $one } -Of $b
            }
            if ($rc.Confirm) {
                New-MockEl 'Restore' 'Button' { $b = $script:Mock.Rc.Confirm; $script:Mock.Rc.Confirm = ''; Invoke-MockRcRestore $b }
                New-MockEl 'Cancel' 'Button' { $script:Mock.Rc.Confirm = '' }
            }
        }
        'Dock to' {
            New-MockEl 'Dock to' 'ComboBox' {
                $script:Mock.Rc.Menu = @(foreach ($d in 'Floating', 'Left edge', 'Right edge', 'Top edge', 'Bottom edge') {
                        New-MockEl $d 'ListItem' { param($n) (Get-MockLib).Dock = $n; if (Get-MockWindow 200) { $script:Mock.Windows.Remove('200'); Show-MockRcPanel } } -Of $d
                    })
            } $null $lib.Dock $false
        }
        'Master password' {
            if (-not $lib.Password) { New-MockEl "Set password$dots" 'Button' { $script:Mock.Rc.FormOpen = $true } }
            else {
                New-MockEl "Change$dots" 'Button'
                if ($lib.Locked) { New-MockEl "Unlock$dots" 'Button' } else { New-MockEl 'Lock now' 'Button' { (Get-MockLib).Locked = $true } }
            }
            if ($rc.FormOpen) {
                New-MockField 'New password'
                New-MockField 'Repeat the new password'
                New-MockEl 'Set password' 'Button' {
                    $r = $script:Mock.Rc
                    if ($r.Fields['New password'] -and $r.Fields['New password'] -ceq $r.Fields['Repeat the new password']) { (Get-MockLib).Password = $r.Fields['New password']; $r.FormOpen = $false }
                }
            }
        }
        'Start with Windows' {
            New-MockEl 'Start with Windows' 'CheckBox' {
                $e = $script:Mock.Rc.Entries
                if (-not $e.Run) { $e.Run = '"' + (Get-RcExePath $script:Mock.RcCtx) + '" --autostart'; if ($script:Mock.Faults.RunOther) { $e.Run = '"C:\Other\snipdeck.exe"' } }
                elseif (-not $script:Mock.Faults.RunStays) { $e.Run = '' }
            }
        }
        'Explorer' {
            New-MockEl 'Show Snipdeck in the Explorer right-click menu' 'CheckBox' {
                $e = $script:Mock.Rc.Entries
                if ($e.Explorer) { $e.Explorer = '' } else { $e.Explorer = '"' + (Get-RcExePath $script:Mock.RcCtx) + '" --save-files "%1"' }
            }
        }
        default { New-MockEl 'No settings match' 'Text' }
    }
    if ($rc.Notice) { New-MockEl $rc.Notice 'Text' }
}

# The Picker: what was typed, or first the item used last in this program.
function Get-MockRcResults {
    $rc = $script:Mock.Rc; $all = @((Get-MockLib).Items)
    $typed = [string]$rc.Fields['Search']
    if ($typed) { return @($all | Where-Object { $_.Name -like "$typed*" }) }
    $t = Get-MockWindow $script:Mock.Target
    $first = $rc.LastUsed
    if (-not $script:Mock.Faults.PickerGlobal -and $t -and $rc.PerApp[$t.Process]) { $first = $rc.PerApp[$t.Process] }
    return @($all | Where-Object { $_.Name -eq $first }) + @($all | Where-Object { $_.Name -ne $first })
}

# The elements of one window, laid out as rows of 30 pixels.
function Get-MockRcElements([long]$Hwnd) {
    $w = Get-MockWindow $Hwnd
    if (-not $w -or @('panel', 'rc') -notcontains $w.Kind) { return }
    $y = $w.Rect.T + 10
    foreach ($e in @(Get-MockRcContent $Hwnd)) {
        if (-not $e) { continue }
        $e.Rect = @{ L = $w.Rect.L + 10; T = $y; R = $w.Rect.R - 10; B = $y + 28 }
        $y += 30
        $e
    }
}

# ---------------------------------------------------------------- mouse and keyboard

function Invoke-MockRcAct($Element, [bool]$Right) {
    $rc = $script:Mock.Rc
    $was = $rc.Menu
    $act = $Element.Act; if ($Right) { $act = $Element.RightAct }
    $rc.Menu = @()
    if ($act) { & $act $Element.Of }
    if ($rc.Menu.Count) { Show-MockRcWindow 250 'Menu' 600 300 900 700 'rc' } elseif ($was.Count) { $script:Mock.Windows.Remove('250') }
}

function Invoke-MockRcClick([int]$X, [int]$Y, [bool]$Right = $false) {
    $stack = @($script:Mock.Windows.Values); [array]::Reverse($stack)
    $over = @($stack | Where-Object { @([long]250, [long]200) -contains $_.Hwnd }) + @($stack | Where-Object { @([long]250, [long]200) -notcontains $_.Hwnd })
    foreach ($w in $over) {
        if (-not (Test-AutoPointInRect $X $Y $w.Rect)) { continue }
        if ($w.Kind -ne 'panel' -and $w.Hwnd -ne 250) { Set-MockForeground $w.Hwnd }
        foreach ($e in @(Get-MockRcElements $w.Hwnd)) { if (Test-AutoPointInRect $X $Y $e.Rect) { Invoke-MockRcAct $e $Right; break } }
        return
    }
}

# $true: the app took these keys, and no other window gets them.
function Invoke-MockRcKeys([string]$Chord) {
    $rc = $script:Mock.Rc; $f = $script:Mock.Faults
    $fg = Get-MockWindow $script:Mock.Fg
    switch ($Chord) {
        'Ctrl+Shift+Y' {
            if ($f.HotkeyDead) { return $true }
            if (Get-MockWindow 200) { Hide-MockRcPanel } else { Show-MockRcPanelWithKeys }
            return $true
        }
        'Ctrl+Shift+Space' { $rc.Fields['Search'] = ''; $rc.Focus = 'Search'; Show-MockRcWindow 240 'Snipdeck: search items' 600 300 1200 800; Set-MockForeground 240; return $true }
        'Ctrl+Alt+C' {
            if (-not $fg.SelectAll) { return $true }
            $rc.Captured = New-MockItem $fg.Text $fg.Text
            (Get-MockLib).Items.Insert(0, $rc.Captured)
            if ($f.CaptureKeeps) { Set-MockRcClip $fg.Text }
            if ($f.CaptureStopsClear) { $rc.ClearAt = 0 }
            return $true
        }
    }
    if (-not $fg) { return $false }
    if ($fg.Kind -eq 'panel') {
        if ($Chord -eq 'Ctrl+Z' -and $rc.Captured -and -not $f.UndoDead) { (Get-MockLib).Items.Remove($rc.Captured); $rc.Captured = $null }
        return $true
    }
    if ($fg.Kind -eq 'rc') {
        if ($Chord -eq 'Delete') { $rc.Fields[$rc.Focus] = '' }
        if ($fg.Hwnd -eq 240 -and @('Esc', 'Enter') -contains $Chord) {
            $first = @(Get-MockRcResults)[0]
            Hide-MockRcWindow 240; $script:Mock.Fg = $script:Mock.Target
            if ($Chord -eq 'Enter' -and $first) { Invoke-MockRcUse $first $false }
        }
        return $true
    }
    if ($fg.Kind -eq 'cmd') { if ($Chord -eq 'Enter') { Invoke-MockRcCommand $fg }; return $true }
    if ($Chord -eq 'Tab' -and $rc.Hint) {
        Hide-MockRcHint
        if ($f.HintTab) { $fg.Text += "`t" } else { $fg.Text = $fg.Text.Substring(0, $fg.Text.Length - 2) + $script:RcText['Check two'] }
        return $true
    }
    if ($Chord -eq 'Tab') { $fg.Text += "`t"; return $true }
    if ($Chord -eq 'Enter') { $fg.Text += "`n"; return $true }
    if ($fg.Kind -eq 'page') {
        if ($Chord -eq 'Delete') { $fg.Text = ''; Add-MockRcText $fg '' }
        return $true
    }
    return $false
}

function Hide-MockRcHint { $script:Mock.Rc.Hint = $false; $script:Mock.Windows.Remove('270') }

function Send-AutoTyped([string]$Text, [string]$ThenHold = '', [int]$HoldMs = 0) {
    Assert-AutoContinue
    Step-MockAction
    $rc = $script:Mock.Rc; $f = $script:Mock.Faults
    $fg = Get-MockWindow $script:Mock.Fg
    if (-not $fg) { return }
    if ($fg.Kind -eq 'rc') { if ($rc.Focus) { $rc.Fields[$rc.Focus] = [string]$rc.Fields[$rc.Focus] + $Text }; return }
    foreach ($c in $Text.ToCharArray()) { Add-MockRcText $fg ([string]$c) }
    if ($rc.Hint) { Hide-MockRcHint }
    if ($fg.Text.EndsWith($script:RcTrigger) -and -not $f.TriggerDead -and -not $rc.CapsBroken) {
        $fg.Text = $fg.Text.Substring(0, $fg.Text.Length - $script:RcTrigger.Length) + $script:RcText['Check two']
        $rc.Expanded = $true
    } elseif ($fg.Text.EndsWith($script:RcTrigger.Substring(0, 2)) -and -not $f.NoHint) {
        $rc.Hint = $true; Show-MockRcWindow 270 'Snipdeck' 300 300 500 330 'panel'
    }
    if ($ThenHold) { Send-AutoHold $ThenHold $HoldMs }
}

function Send-AutoHold([string]$Key, [int]$Ms) {
    $f = $script:Mock.Faults
    $fg = Get-MockWindow $script:Mock.Fg
    Wait-Auto $Ms
    if ($Key -eq 'CapsLock') { $script:Mock.Rc.Caps = -not $script:Mock.Rc.Caps; if ($f.CapsStuck) { $script:Mock.Rc.CapsBroken = $true } }
    if ($Key -eq 'Ctrl' -and $f.TriggerEats) { $fg.Text = $script:RcText['Check two'] }
    if ($Key -eq 'Alt' -and $f.TriggerMenu) { $fg.InMenuMode = $true }
}

function Get-AutoCapsLock { return [bool]$script:Mock.Rc.Caps }
function Set-AutoCapsLock([bool]$On) { $script:Mock.Rc.Caps = $On }

function Invoke-AutoRightClick([int]$X, [int]$Y) {
    Move-AutoMouse $X $Y
    if ($script:Mock.Rc) { Invoke-MockRcClick $X $Y $true }
}

function Invoke-AutoUiaPress([long]$Hwnd, [string]$NameLike, [string]$Type = '') {
    foreach ($e in @(Get-MockRcElements $Hwnd)) {
        if ($e.Name -notlike $NameLike -or ($Type -and $e.Type -ne $Type)) { continue }
        if (-not $e.Press) { return $false }
        Invoke-MockRcAct $e $false
        return $true
    }
    return $false
}

# ---------------------------------------------------------------- time, clipboard, programs, files, entries

function Step-MockRcClock([int]$Ms) {
    $rc = $script:Mock.Rc
    $rc.Now += $Ms
    if ($rc.ClearAt -and $rc.Now -ge $rc.ClearAt) { Set-MockRcClip '' }
}

function Set-AutoClipboardAs([string]$Kind, [string]$Text) {
    $rtf = ''; if ($Kind -eq 'rich') { $rtf = '{\rtf1\ansi{\b ' + $Text + '}}' }
    Set-MockRcClip $Text $rtf
    if ($Kind -ne 'private' -or $script:Mock.Faults.RecentLeak) { Add-MockRcRecent $Text }
}

function Get-AutoClipboardRtf { return $script:Mock.Rc.Rtf }

function Start-MockRcProcess([string]$File, [string[]]$Arguments) {
    if ($File -like '*browser-check.html') { [void](Add-MockWindow @{ Hwnd = [long]280; Title = 'rc-page [] - Browser'; Class = 'Chrome_WidgetWin_1'; Pid = 280; Process = 'browser'; Kind = 'page'; Rect = @{ L = 300; T = 100; R = 1500; B = 900 } }); Set-MockForeground 280 }
    elseif ($File -eq 'cmd.exe') { [void](Add-MockWindow @{ Hwnd = [long]290; Title = 'snipdeck-rc-cmd'; Class = 'ConsoleWindowClass'; Pid = 290; Process = 'cmd'; Kind = 'cmd'; Rect = @{ L = 100; T = 100; R = 900; B = 600 } }); Set-MockForeground 290 }
    elseif ($File -ne 'explorer.exe') { return @{ Ok = $false; Reason = "mock cannot start $File" } }
    return @{ Ok = $true; Pid = 300 }
}

function Start-AutoTextWindow([string]$Title) {
    [void](Add-MockWindow @{ Hwnd = [long]295; Title = $Title; Class = 'WindowsForms10'; Pid = 295; Process = 'powershell'; Kind = 'form'; Rect = @{ L = 300; T = 300; R = 700; B = 500 } })
    Set-MockForeground 295
    return (Get-AutoWindowInfo 295)
}

function Close-AutoWindow([long]$Hwnd) { Hide-MockRcWindow $Hwnd }

function Start-AutoAppAgain($Ctx, [string[]]$Arguments) {
    if (($Arguments -join ' ') -ne ($Ctx.App.norm.argList -join ' ')) { throw 'mock: a second start with other arguments is another library' }
    # With the Panel hidden a second start shows the Panel; with it up, the Main window.
    if (-not (Get-MockWindow 200)) { Show-MockRcPanelWithKeys; return }
    Show-MockRcWindow 210 'Items - My Snippets - Snipdeck' 400 100 1300 900; Set-MockForeground 210
}

function Start-AutoApp($Ctx, [string[]]$Arguments) {
    $norm = [pscustomobject]@{ argList = @($Arguments); envMap = $Ctx.App.norm.envMap; elevated = $false }
    $Ctx.App = @{ proc = $Ctx.App.proc; norm = $norm; sig = (Get-Sig $norm); exe = $Ctx.App.exe; label = $Ctx.App.label; logOut = ''; logErr = '' }
    if (Get-Variable -Name App -Scope Script -ErrorAction SilentlyContinue) { $script:App = $Ctx.App }
    New-MockApp $Ctx
}

function Invoke-AutoCommandLine([string]$Line, [string]$Library) {
    if ($Library -ne (Get-RcLibDir $script:Mock.RcCtx $script:Mock.Rc.Lib)) { throw "the command would open another library: $Library" }
    if ($script:Mock.Faults.ExplorerDead -or $Line -notmatch '--save-files "([^"]+)"$') { return }
    $text = $script:Mock.Rc.Files[(Split-Path -Leaf $Matches[1])]
    [void](Get-MockLib).Items.Add((New-MockItem $text $text))
}

function Get-RcBackupNames($Ctx, [string]$Lib) { return @($script:Mock.Rc.Libs[$Lib].Backups | ForEach-Object { $_.Name }) }
function Copy-RcBackup($Ctx, [string]$FromLib, [string]$Name, [string]$ToLib) {
    foreach ($b in @($script:Mock.Rc.Libs[$FromLib].Backups)) { if ($b.Name -eq $Name) { [void]$script:Mock.Rc.Libs[$ToLib].Backups.Add($b.Clone()) } }
}
function Open-RcHold($Ctx, [string]$Lib) { $script:Mock.Rc.Held = $true; return 1 }
function Close-RcHold($Hold) { $script:Mock.Rc.Held = $false }
function Test-RcHeldLibraryKept($Ctx, [string]$Lib) { return $script:Mock.Rc.LibraryKept }
function Test-RcFile([string]$Path) { return $script:Mock.Rc.Files.ContainsKey((Split-Path -Leaf $Path)) }
function Remove-RcFile([string]$Path) { $script:Mock.Rc.Files.Remove((Split-Path -Leaf $Path)) }
function Set-RcFile([string]$Path, [string]$Text) { $script:Mock.Rc.Files[(Split-Path -Leaf $Path)] = $Text }

function Save-AutoOwnEntries([string]$StateDir) { }
function Clear-AutoOwnEntries { $script:Mock.Rc.Own = $script:Mock.Rc.Entries.Clone(); $script:Mock.Rc.Entries = @{ Run = ''; Explorer = '' } }
function Restore-AutoOwnEntries([string]$StateDir = '', [switch]$Keep) {
    if ($script:Mock -and $script:Mock.Rc -and $script:Mock.Rc.Own) { $script:Mock.Rc.Entries = $script:Mock.Rc.Own; $script:Mock.Rc.Own = $null }
    return $false
}
function Get-AutoRunEntry { return $script:Mock.Rc.Entries.Run }
function Get-AutoExplorerCommand { return $script:Mock.Rc.Entries.Explorer }
