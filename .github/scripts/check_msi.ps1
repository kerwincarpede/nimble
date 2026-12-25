# Fails unless the .msi installs nimble.exe and nimble.com, and not
# nimble-cli.exe, the name Cargo builds nimble.com under. With -Install, which
# is for GitHub runners only, it also installs, updates and removes Nimble, and
# fails unless an update keeps the user's choices and removing it leaves nothing.
#
#     check_msi.ps1 -Folder FOLDER_WITH_ONE_MSI [-Install]
param([Parameter(Mandatory)][string]$Folder, [switch]$Install)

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

if (-not $Install) {
    return
}
if ($env:GITHUB_ACTIONS -ne 'true') {
    throw 'Run -Install only on a GitHub runner: it installs and removes Nimble.'
}

$run = 'Software\Microsoft\Windows\CurrentVersion\Run'
$approved = 'Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'
$work = Join-Path $env:RUNNER_TEMP 'nimble-msi'
$app = Join-Path $env:ProgramFiles 'Nimble'
$exe = Join-Path $app 'nimble.exe'
$cli = Join-Path $app 'nimble.com'
$record = Join-Path $env:APPDATA 'com.kerwincarpede.nimble\last-run.json'
$signIn = '--nimble-login-item'
$problems = [Collections.Generic.List[string]]::new()

function Assert-That([bool]$Holds, [string]$What) {
    Write-Output "$(if ($Holds) { 'ok  ' } else { 'FAIL' }) $What"
    if (-not $Holds) { $problems.Add($What) }
}

function Wait-For([string]$What, [scriptblock]$Check) {
    $deadline = (Get-Date).AddSeconds(120)
    while (-not (& $Check)) {
        if ((Get-Date) -gt $deadline) { throw "Timed out waiting until $What." }
        Start-Sleep -Milliseconds 500
    }
}

function Invoke-Msi([string]$Arguments) {
    $log = Join-Path $work "msi-$([guid]::NewGuid()).log"
    $msi = Start-Process msiexec.exe -ArgumentList "$Arguments /l*v `"$log`"" -PassThru
    if (-not $msi.WaitForExit(300000)) { throw "msiexec did not finish: $Arguments" }
    if ($msi.ExitCode -notin 0, 3010) {
        Get-Content $log -Tail 60 | Write-Host
        throw "msiexec $Arguments ended with $($msi.ExitCode)."
    }
}

function New-Upgrade([string]$Version) {
    $path = Join-Path $work "nimble-$Version.msi"
    Copy-Item $packages[0].FullName $path
    $copy = Invoke-Com $installer 'OpenDatabase' 'InvokeMethod' ([object[]]([string]$path, 1))
    $values = @{ ProductVersion = $Version; ProductCode = "{$([guid]::NewGuid().ToString().ToUpper())}" }
    foreach ($name in $values.Keys) {
        $sql = "UPDATE ``Property`` SET ``Value`` = '$($values[$name])' WHERE ``Property`` = '$name'"
        $change = Invoke-Com $copy 'OpenView' 'InvokeMethod' @($sql)
        $null = Invoke-Com $change 'Execute' 'InvokeMethod' $null
        $null = Invoke-Com $change 'Close' 'InvokeMethod' $null
        $null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($change)
    }
    $summary = Invoke-Com $copy 'SummaryInformation' 'GetProperty' @(1)
    $null = Invoke-Com $summary 'Property' 'SetProperty' @(9, "{$([guid]::NewGuid().ToString().ToUpper())}")
    $null = Invoke-Com $summary 'Persist' 'InvokeMethod' $null
    $null = Invoke-Com $copy 'Commit' 'InvokeMethod' $null
    $null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($summary)
    $null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($copy)
    [GC]::Collect()
    [GC]::WaitForPendingFinalizers()
    $path
}

function Get-Nimble {
    Get-CimInstance Win32_Process -Filter "Name = 'nimble.exe'" | Select-Object -First 1
}

function Get-Status {
    $text = & $cli status 2>$null | Out-String
    if ($LASTEXITCODE -eq 0) { $text | ConvertFrom-Json }
}

function Stop-Nimble {
    $null = & $cli quit
    Wait-For 'Nimble has quit' { -not (Get-Nimble) }
}

function Get-Entry([string]$Root, [string]$Key) {
    $path = "Registry::$Root\$Key"
    $value = if (Test-Path $path) { (Get-Item $path).GetValue('Nimble') }
    if ($value -is [byte[]]) { $value -join ' ' } else { $value }
}

function Get-UserPath {
    @([Environment]::GetEnvironmentVariable('Path', 'User') -split ';' | ForEach-Object { $_.TrimEnd('\') })
}

function Update-Nimble([string]$Package) {
    Stop-Nimble
    Invoke-Msi "/i `"$Package`" /passive /promptrestart AUTOLAUNCHAPP=True LAUNCHAPPARGS=`"$signIn`""
    Wait-For 'the installer has started Nimble again' { Get-Nimble }
    $started = Get-Nimble
    $parent = Get-CimInstance Win32_Process -Filter "ProcessId = $($started.ParentProcessId)"
    Write-Output "started by $(if ($parent) { $parent.Name } else { 'a program that has ended' })"
    Assert-That $started.CommandLine.Contains($signIn) 'the installer passes on how Nimble was started'
    Wait-For 'Nimble answers' { Get-Status }
}

Add-Type -Namespace Nimble -Name Windows -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)]
public static extern IntPtr FindWindow(string type, string title);
[DllImport("user32.dll")]
public static extern bool IsWindowVisible(IntPtr window);
'@

function Test-MainWindow {
    [Nimble.Windows]::IsWindowVisible([Nimble.Windows]::FindWindow("Tauri Window", "Nimble"))
}

function Test-Managing {
    for ($try = 0; $try -lt 40; $try++) {
        if ((Get-Status).ownership -eq 'manager') { return $true }
        Start-Sleep -Milliseconds 500
    }
    $false
}

$null = New-Item -ItemType Directory -Force $work
$upgrades = '250.0.1', '250.0.2' | ForEach-Object { New-Upgrade $_ }
$null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($view)
$null = [Runtime.InteropServices.Marshal]::FinalReleaseComObject($database)
[GC]::Collect()
[GC]::WaitForPendingFinalizers()

Write-Output 'Install'
Invoke-Msi "/i `"$($packages[0].FullName)`" /quiet"
foreach ($key in $run, $approved) {
    if (-not (Test-Path "HKCU:\$key")) { $null = New-Item "HKCU:\$key" -Force }
}
[Environment]::SetEnvironmentVariable('Path', "$([Environment]::GetEnvironmentVariable('Path', 'User'));C:\Kept", 'User')
Start-Process $exe -ArgumentList $signIn
Wait-For 'Nimble answers' { Get-Status }
$null = & $cli enable
Assert-That (Test-Managing) 'Nimble manages windows'
Wait-For 'Nimble is on PATH' { (Get-UserPath) -contains $app }
Set-ItemProperty "HKCU:\$run" 'Nimble' "$exe $signIn"
Set-ItemProperty "HKCU:\$run" 'Kept' 'C:\Kept\kept.exe'
Set-ItemProperty "HKCU:\$approved" 'Nimble' ([byte[]](2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)) -Type Binary

foreach ($step in @(
        @{ Name = 'Update from a version that left no record'; Package = $upgrades[0]; Before = { Remove-Item $record } }
        @{ Name = 'Update that Nimble noted, turned off in Task Manager'; Package = $upgrades[1]; Before = {
                Set-ItemProperty "HKCU:\$approved" 'Nimble' ([byte[]](3, 0, 0, 0, 9, 8, 7, 6, 5, 4, 218, 1)) -Type Binary
                Set-Content $record '{"version":"0.0.1","updating":true}'
            }
        })) {
    Write-Output $step.Name
    $entry = Get-Entry 'HKEY_CURRENT_USER' $run
    & $step.Before
    $choice = Get-Entry 'HKEY_CURRENT_USER' $approved
    Update-Nimble $step.Package
    Assert-That (Test-Managing) 'Nimble goes on managing windows after the update'
    Assert-That (Test-MainWindow) 'the main window is open again after the update'
    Assert-That ((Get-Entry 'HKEY_CURRENT_USER' $run) -eq $entry) 'the update keeps Start at login'
    Assert-That ((Get-Entry 'HKEY_CURRENT_USER' $approved) -eq $choice) 'the update keeps the choice in Task Manager'
    Assert-That ((Get-UserPath) -contains $app) 'the update keeps nimble on PATH'
}

Write-Output 'First sign-in with no record'
Stop-Nimble
Remove-Item $record
$link = Join-Path $work 'sign-in.lnk'
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$shortcut.TargetPath = $exe
$shortcut.Arguments = $signIn
$shortcut.Save()
if (-not (Get-Process explorer -ErrorAction SilentlyContinue)) { Start-Process explorer.exe; Start-Sleep 10 }
Start-Process explorer.exe -ArgumentList "`"$link`""
Wait-For 'Explorer has started Nimble' { Get-Nimble }
$parent = Get-CimInstance Win32_Process -Filter "ProcessId = $((Get-Nimble).ParentProcessId)"
Write-Output "started by $(if ($parent) { $parent.Name } else { 'a program that has ended' })"
Wait-For 'Nimble answers' { Get-Status }
Start-Sleep 5
Assert-That ((Get-Status).ownership -ne 'manager') 'a sign-in does not turn on window management'
Assert-That (-not (Test-MainWindow)) 'a sign-in does not open the main window'
Assert-That (Test-Path $record) 'Nimble records its version'

Write-Output 'Uninstall'
Stop-Nimble
Invoke-Msi "/x `"$($upgrades[1])`" /quiet"
Assert-That (-not (Test-Path $exe)) 'the app is gone'
foreach ($root in 'HKEY_CURRENT_USER', 'HKEY_LOCAL_MACHINE') {
    Assert-That (-not (Get-Entry $root $run)) "no Start at login entry is left in $root"
    Assert-That (-not (Get-Entry $root $approved)) "no Task Manager entry is left in $root"
}
Assert-That ((Get-UserPath) -notcontains $app) 'nimble is off PATH'
Assert-That ((Get-UserPath) -contains 'C:\Kept') 'the rest of PATH is kept'
Assert-That ((Get-ItemProperty "HKCU:\$run").Kept -eq 'C:\Kept\kept.exe') 'other startup entries are kept'

if ($problems.Count) {
    throw "The installer check failed: $($problems -join '; ')."
}
