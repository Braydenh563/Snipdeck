<#
  A window whose controls answer UI Automation themselves, as the app's do. For auto\tests\windows.ps1: each control adds its
  mark to the title when it is used. ASCII only, Windows PowerShell 5.1 compatible.
#>
param([string]$Title = 'snipdeck-uia-window')

Add-Type -AssemblyName PresentationFramework
[xml]$xaml = @'
<Window xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" Width="420" Height="320" Left="600" Top="60">
  <StackPanel>
    <Button Name="Press" Content="Press me" />
    <Button Name="Off" Content="Press me not" IsEnabled="False" />
    <CheckBox Name="Turn" Content="Turn me on" />
    <TextBox Name="Field" AutomationProperties.Name="Field" Text="words in it" />
    <ListBox Name="Rows"><ListBoxItem Content="Row one" /><ListBoxItem Content="Row two" /></ListBox>
  </StackPanel>
</Window>
'@
$window = [Windows.Markup.XamlReader]::Load((New-Object System.Xml.XmlNodeReader $xaml))
$window.Title = $Title
$window.FindName('Press').Add_Click({ $window.Title += ' pressed' })
$window.FindName('Turn').Add_Checked({ $window.Title += ' turned' })
$window.FindName('Rows').Add_SelectionChanged({ $window.Title += ' ' + $window.FindName('Rows').SelectedIndex })
[void]$window.ShowDialog()
