# Fails unless the .msi installs nimble.exe and nimble.com, and not
# nimble-cli.exe, the name Cargo builds nimble.com under.
#
#     check_msi.ps1 -Folder FOLDER_WITH_ONE_MSI
param([Parameter(Mandatory)][string]$Folder)

$ErrorActionPreference = 'Stop'

function Invoke-Com($Target, [string]$Name, [string]$Kind, $Arguments) {
    $Target.GetType().InvokeMember($Name, $Kind, $null, $Target, $Arguments)
}

$packages = @(Get-ChildItem -Path $Folder -Filter *.msi)
if ($packages.Count -ne 1) {
    throw "Expected one .msi in $Folder, found $($packages.Count)."
}

$installer = New-Object -ComObject WindowsInstaller.Installer
$database = Invoke-Com $installer 'OpenDatabase' 'InvokeMethod' @($packages[0].FullName, 0)
$view = Invoke-Com $database 'OpenView' 'InvokeMethod' @('SELECT `FileName` FROM `File`')
$null = Invoke-Com $view 'Execute' 'InvokeMethod' $null
$files = @(
    while ($record = Invoke-Com $view 'Fetch' 'InvokeMethod' $null) {
        # A name is either "long" or "short|long".
        ((Invoke-Com $record 'StringData' 'GetProperty' @(1)) -split '\|')[-1]
    }
)
$null = Invoke-Com $view 'Close' 'InvokeMethod' $null

Write-Output "$($packages[0].Name) installs: $($files -join ', ')"
foreach ($name in 'nimble.exe', 'nimble.com') {
    if ($files -notcontains $name) {
        throw "The installer is missing $name."
    }
}
if ($files -contains 'nimble-cli.exe') {
    throw 'The installer also installs nimble-cli.exe.'
}
