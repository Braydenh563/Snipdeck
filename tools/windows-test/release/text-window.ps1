<#
  A plain window with one text box, for the 1.0 check: a paste target that can be closed without a question.
  Started by Start-AutoTextWindow (auto\primitives.ps1). ASCII only, Windows PowerShell 5.1 compatible.
#>
param([string]$Title = 'snipdeck-check')

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$form = New-Object System.Windows.Forms.Form
$form.Text = $Title
$form.StartPosition = 'Manual'
$form.Location = New-Object System.Drawing.Point 60, 60
$form.Size = New-Object System.Drawing.Size 480, 300
$box = New-Object System.Windows.Forms.TextBox
$box.Multiline = $true
$box.Dock = 'Fill'
$form.Controls.Add($box)
[void]$form.ShowDialog()
