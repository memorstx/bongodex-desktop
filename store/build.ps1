# Creates the package for the Microsoft Store in target\store. It never touches the installer or its updates.
#   .\store\build.ps1            creates the package
#   .\store\build.ps1 -Install   also installs it on this PC to try it. Windows needs Developer Mode on.
param([switch]$Install)
$ErrorActionPreference = "Stop"

$root = Split-Path $PSScriptRoot
$output = "$root\target\store"
$files = "$output\files"

function Invoke-Tool([string]$tool, [string[]]$arguments) {
  & $tool @arguments | Out-Host
  if ($LASTEXITCODE) { throw "$(Split-Path $tool -Leaf) failed." }
}

$sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.*\x64\makeappx.exe" -ErrorAction SilentlyContinue |
  Sort-Object { [version]$_.Directory.Parent.Name } | Select-Object -Last 1
if (-not $sdk) { throw "Install the Windows SDK first: https://developer.microsoft.com/windows/downloads/windows-sdk/" }

Push-Location "$root\app"
try { Invoke-Tool "npx.cmd" @("--yes", "@tauri-apps/cli@2.13.1", "build", "--no-bundle") } finally { Pop-Location }

if (Test-Path $output) { Remove-Item $output -Recurse }
New-Item -ItemType Directory $files | Out-Null
Copy-Item "$root\target\release\bongodex-desktop.exe" $files
Copy-Item "$PSScriptRoot\assets" $files -Recurse

# The Store needs a first number above 0 and keeps the last one for itself, so 0.1.5 becomes 1.1.5.0.
$version = [version][regex]::Match((Get-Content "$root\Cargo.toml" -Raw), '(?m)^version = "(.+?)"').Groups[1].Value
$values = @{ version = "$($version.Major + 1).$($version.Minor).$($version.Build).0" }
(Get-Content "$PSScriptRoot\identity.json" -Raw | ConvertFrom-Json).PSObject.Properties | ForEach-Object { $values[$_.Name] = $_.Value }
$manifest = Get-Content "$PSScriptRoot\AppxManifest.xml" -Raw
foreach ($name in $values.Keys) { $manifest = $manifest.Replace("{$name}", [Security.SecurityElement]::Escape($values[$name])) }
[IO.File]::WriteAllText("$files\AppxManifest.xml", $manifest)

# Lists every size of the icon, so that Windows picks the right one.
$makepri = "$($sdk.DirectoryName)\makepri.exe"
$config = "$output\priconfig.xml"
Invoke-Tool $makepri @("createconfig", "/cf", $config, "/dq", "en-US", "/o")
$settings = [xml](Get-Content $config -Raw)
$packaging = $settings.resources.SelectSingleNode("packaging")
if ($packaging) { [void]$settings.resources.RemoveChild($packaging) }
$settings.Save($config)
Invoke-Tool $makepri @("new", "/pr", $files, "/cf", $config, "/mn", "$files\AppxManifest.xml", "/of", "$files\resources.pri", "/o")

$package = "$output\bongodex-desktop-$($values.version).msix"
Invoke-Tool $sdk.FullName @("pack", "/d", $files, "/p", $package, "/o")
"Created $package"

if ($Install) {
  Add-AppxPackage -Register "$files\AppxManifest.xml"
  "Installed. Open $($values.displayName) from the Start menu."
}
