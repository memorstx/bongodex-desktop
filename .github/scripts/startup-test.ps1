$ErrorActionPreference = "Stop"
$name = "bongodex Desktop"
$run = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Run"
$switches = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run"
$folder = "$env:LOCALAPPDATA\$name"
$exe = "$folder\bongodex-desktop.exe"
$state = "$env:LOCALAPPDATA\com.bongodex.desktop\state.json"

function Get-Entry { (Get-ItemProperty $run -Name $name -ErrorAction SilentlyContinue).$name }
function Get-App { Get-Process bongodex-desktop -ErrorAction SilentlyContinue }
function Stop-App { Get-App | Stop-Process -Force; Start-Sleep 2 }
# The app also has invisible helper windows, so this looks for the one with its name.
Add-Type -Namespace Test -Name Native -MemberDefinition @"
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(IntPtr type, string title);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr window, uint message, IntPtr a, IntPtr b);
"@
function Get-Window { [Test.Native]::FindWindow([IntPtr]::Zero, "bongodex | desktop") }
function Close-Window { [void][Test.Native]::PostMessage((Get-Window), 0x10, [IntPtr]::Zero, [IntPtr]::Zero); Start-Sleep 5 }
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms, System.Drawing
# The page takes a moment to describe itself to other programs.
function Find-Button($text) {
  $named = [System.Windows.Automation.PropertyCondition]::new([System.Windows.Automation.AutomationElement]::NameProperty, $text)
  $isButton = [System.Windows.Automation.PropertyCondition]::new(
    [System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
  $wanted = [System.Windows.Automation.AndCondition]::new($named, $isButton)
  foreach ($i in 1..15) {
    $window = [System.Windows.Automation.AutomationElement]::FromHandle((Get-Window))
    $found = $window.FindFirst([System.Windows.Automation.TreeScope]::Descendants, $wanted)
    if ($found) { return $found }
    Start-Sleep 1
  }
}
function Save-Picture($title) {
  $screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
  $picture = [System.Drawing.Bitmap]::new($screen.Width, $screen.Height)
  [System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
  $picture.Save("$env:RUNNER_TEMP\startup-$title.png")
}
function Assert($what, $condition) {
  if (-not $condition) { throw "Failed: $what" }
  "OK: $what"
}
function Set-State($setupDone, $token) {
  New-Item -ItemType Directory -Force (Split-Path $state) | Out-Null
  $now = [DateTimeOffset]::UtcNow.ToUnixTimeSeconds()
  @{ installationId = "00000000-0000-4000-8000-000000000000"; token = $token; accountName = "Test"; steamAccount = 22202
    lastSyncAt = $now; setupDone = $setupDone } | ConvertTo-Json | Set-Content $state -Encoding ascii
}
# What Windows does when the person signs in.
function Start-Entry {
  $result = Invoke-CimMethod Win32_Process -MethodName Create -Arguments @{ CommandLine = Get-Entry }
  if ($result.ReturnValue) { throw "Windows could not run the entry." }
}

New-Item -Force "HKCU:\Software\Valve\Steam\ActiveProcess" |
  New-ItemProperty -Name ActiveUser -Value 22202 -PropertyType DWord | Out-Null
# The published version would otherwise call the real website, or replace itself.
Add-Content "$env:SystemRoot\System32\drivers\etc\hosts" "`r`n127.0.0.1 bongodex.com`r`n127.0.0.1 github.com"
Clear-DnsClientCache

"--- An older version is replaced by hand"
Set-State $true "test"
$old = (Get-ChildItem "$env:RUNNER_TEMP\old\*-setup.exe").FullName
$new = (Get-ChildItem "target\release\bundle\nsis\*-setup.exe" | Sort-Object LastWriteTime | Select-Object -Last 1).FullName
Start-Process $old -ArgumentList "/S" -Wait
if (-not (Test-Path $run)) { New-Item $run | Out-Null }
Set-ItemProperty $run $name "`"$exe`" --background"
# The installer's default choice when it finds an older version.
Start-Process "$folder\uninstall.exe" -ArgumentList "/S", "_?=$folder" -Wait
Assert "replacing it removes the entry" (-not (Get-Entry))
Assert "replacing it keeps the settings" (Test-Path $state)
Start-Process $old -ArgumentList "/S" -Wait
Start-Process $exe
Start-Sleep 10
"With the older version, the entry is: '$(Get-Entry)'"
Stop-App

Start-Process $new -ArgumentList "/S" -Wait
Start-Process $exe -ArgumentList "--background"
Start-Sleep 10
Assert "the new version puts the entry back" ((Get-Entry) -eq "`"$exe`" --background")
Stop-App

"--- The computer starts"
Start-Entry
Start-Sleep 40
Assert "it keeps running" ((Get-App).Count -eq 1)
Assert "without a window" ((Get-Window) -eq 0)
Start-Entry
Start-Sleep 5
Assert "a second start changes nothing" ((Get-App).Count -eq 1 -and (Get-Window) -eq 0)
Start-Process $exe
Start-Sleep 8
Assert "opening it by hand shows the window" ((Get-Window) -ne 0)
Close-Window
Assert "closing the window keeps it running" ((Get-App).Count -eq 1 -and (Get-Window) -eq 0)
Stop-App

"--- The person closes the window on the last step instead of selecting Finish"
Remove-ItemProperty $run $name
Set-State $false "test"
Start-Process $exe
Start-Sleep 8
Assert "nothing is set before that" (-not (Get-Entry))
Close-Window
Assert "setup is complete" (Get-Content $state -Raw | ConvertFrom-Json).setupDone
Assert "it opens with Windows" (Get-Entry)
Stop-App

"--- The person turned it off in Windows"
if (-not (Test-Path $switches)) { New-Item $switches -Force | Out-Null }
$off = [byte[]](3, 0, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8)
Set-ItemProperty $switches $name $off -Type Binary
Start-Process $exe
Start-Sleep 10
Assert "it stays off" (-not (Compare-Object (Get-ItemProperty $switches).$name $off))
$button = Find-Button "Open with Windows"
Save-Picture "off"
Assert "the app's settings say so" $button
$button.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern).Invoke()
Start-Sleep 3
Save-Picture "on"
$switch = (Get-ItemProperty $switches -Name $name -ErrorAction SilentlyContinue).$name
Assert "the app's settings turn it on" ((Get-Entry) -and (-not $switch -or $switch[0] % 2 -eq 0))
Stop-App
