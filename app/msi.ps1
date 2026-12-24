# 做安装版：由 pack.cjs 调用。只用 Windows 自带的 makecab 和安装服务，不用另外装打包工具
# 装到 %LOCALAPPDATA%\Programs\Review，不要管理员权限；开始菜单和桌面各放一个图标，装完自己打开。装新版会先拿掉旧版；正开着的，先请它自己存好、关掉。意见存在别处，装、更新、卸载都不碰
param([string]$Stage, [string]$Out, [string]$Version, [string]$Icon, [string]$Name = 'Review')
$ErrorActionPreference = 'Stop'
$UPGRADE = '{7D0B6C1E-3E0A-4B57-9A5C-51E2A8F0C4D3}'   # 认得出是同一个软件，全靠这个编号，永远不能改
$COMP = '{2F6A9B34-8C1D-4E72-B0F5-6D3C7A91E458}'
if ($Name -ne 'Review') { $UPGRADE = $UPGRADE -replace '4D3}$', '4D4}'; $COMP = $COMP -replace '458}$', '459}' }   # 试装时换个名字，不碰真装着的那份和它的图标
$files = @(Get-ChildItem -LiteralPath $Stage -File | Sort-Object Name); $tmp = Join-Path ([IO.Path]::GetTempPath()) ('review-msi-' + [Guid]::NewGuid().ToString('N')); New-Item -ItemType Directory $tmp | Out-Null
try {
  $ddf = @('.Set CabinetNameTemplate=app.cab', '.Set DiskDirectory1=.', '.Set Cabinet=on', '.Set Compress=on', '.Set CompressionType=LZX', '.Set CompressionMemory=21', '.Set MaxDiskSize=0', '.Set RptFileName=nul', '.Set InfFileName=nul')
  for ($i = 0; $i -lt $files.Count; $i++) { Copy-Item -LiteralPath $files[$i].FullName (Join-Path $tmp "f$i"); $ddf += "f$i f$i" }
  [IO.File]::WriteAllLines((Join-Path $tmp 'app.ddf'), $ddf, [Text.Encoding]::ASCII)
  $p = Start-Process "$env:WINDIR\System32\makecab.exe" '/F app.ddf' -WorkingDirectory $tmp -WindowStyle Hidden -PassThru -Wait; if ($p.ExitCode) { throw "makecab $($p.ExitCode)" }

  if (Test-Path -LiteralPath $Out) { Remove-Item -LiteralPath $Out }
  $msi = New-Object -ComObject WindowsInstaller.Installer
  function Call($o, [string]$m, $a = @()) { $o.GetType().InvokeMember($m, 'InvokeMethod', $null, $o, [object[]]$a) }
  $db = Call $msi 'OpenDatabase' @($Out, 3)
  function Sql([string]$q, $rec) { $v = Call $db 'OpenView' @($q); if ($rec) { Call $v 'Execute' @($rec) | Out-Null } else { Call $v 'Execute' | Out-Null }; Call $v 'Close' | Out-Null; [void][Runtime.InteropServices.Marshal]::ReleaseComObject($v) }
  function Record($vals) { $r = Call $msi 'CreateRecord' @($vals.Count); for ($k = 0; $k -lt $vals.Count; $k++) { $x = $vals[$k]; if ($null -eq $x) { continue }; if ($x -is [IO.FileInfo]) { Call $r 'SetStream' @(($k + 1), $x.FullName) | Out-Null } else { $kind = if ($x -is [int]) { 'IntegerData' } else { 'StringData' }; [void]$r.GetType().InvokeMember($kind, 'SetProperty', $null, $r, [object[]]@(($k + 1), $x)) } }; , $r }
  # 一张表：列的写法照安装服务的规矩，前几列是主键
  function Table([string]$name, $cols, [int]$keys, $rows) {
    $n = @($cols | ForEach-Object { '`' + $_.Split(' ')[0] + '`' }); $defs = @($cols | ForEach-Object { $a = $_.Split(' ', 2); '`' + $a[0] + '` ' + $a[1] }) -join ', '
    Sql "CREATE TABLE ``$name`` ($defs PRIMARY KEY $($n[0..($keys - 1)] -join ', '))"
    foreach ($r in $rows) { Sql "INSERT INTO ``$name`` ($($n -join ', ')) VALUES ($((@('?') * $n.Count) -join ', '))" (Record $r) }
  }
  $S = 'CHAR(72)'; $NN = 'NOT NULL'
  Table 'Property' @("Property $S $NN", "Value LONGCHAR $NN LOCALIZABLE") 1 @(
    @('ProductCode', [Guid]::NewGuid().ToString('B').ToUpper()), @('UpgradeCode', $UPGRADE), @('ProductName', $Name), @('ProductVersion', $Version), @('ProductLanguage', '1033'), @('Manufacturer', 'Raymond Studio'),
    @('REINSTALLMODE', 'amus'), @('ARPPRODUCTICON', 'app.ico'), @('ARPNOMODIFY', '1'), @('ARPNOREPAIR', '1'), @('SecureCustomProperties', 'OLD'))
  Table 'Directory' @("Directory $S $NN", "Directory_Parent $S", "DefaultDir CHAR(255) $NN LOCALIZABLE") 1 @(
    @('TARGETDIR', $null, 'SourceDir'), @('LocalAppDataFolder', 'TARGETDIR', '.'), @('ProgramsDir', 'LocalAppDataFolder', 'Programs'), @('INSTALLDIR', 'ProgramsDir', $Name), @('ProgramMenuFolder', 'TARGETDIR', '.'), @('DesktopFolder', 'TARGETDIR', '.'))
  Table 'Component' @("Component $S $NN", 'ComponentId CHAR(38)', "Directory_ $S $NN", "Attributes SHORT $NN", 'Condition CHAR(255)', "KeyPath $S") 1 @(, @('Main', $COMP, 'INSTALLDIR', 260, $null, 'Mark'))
  Table 'Feature' @("Feature CHAR(38) $NN", 'Feature_Parent CHAR(38)', 'Title CHAR(64) LOCALIZABLE', 'Description CHAR(255) LOCALIZABLE', 'Display SHORT', "Level SHORT $NN", "Directory_ $S", "Attributes SHORT $NN") 1 @(, @('Main', $null, 'Review', $null, 1, 1, 'INSTALLDIR', 0))
  Table 'FeatureComponents' @("Feature_ CHAR(38) $NN", "Component_ $S $NN") 2 @(, @('Main', 'Main'))
  $rows = @(); for ($i = 0; $i -lt $files.Count; $i++) { $f = $files[$i]; $exe = $f.Extension -eq '.exe'; $rows += , @("f$i", 'Main', "FILE$i$($f.Extension.ToUpper().Substring(0, [Math]::Min(4, $f.Extension.Length)))|$($f.Name)", [int]$f.Length, $(if ($exe) { "$Version.0" }), $(if ($exe) { '1033' }), 512, ($i + 1)); if ($exe) { $main = "f$i" } }
  Table 'File' @("File $S $NN", "Component_ $S $NN", "FileName CHAR(255) $NN LOCALIZABLE", "FileSize LONG $NN", "Version $S", 'Language CHAR(20)', 'Attributes SHORT', "Sequence SHORT $NN") 1 $rows
  Table 'Media' @("DiskId SHORT $NN", "LastSequence SHORT $NN", 'DiskPrompt CHAR(64) LOCALIZABLE', 'Cabinet CHAR(255)', 'VolumeLabel CHAR(32)', "Source $S") 1 @(, @(1, $files.Count, $null, '#app.cab', $null, $null))
  Table 'Registry' @("Registry $S $NN", "Root SHORT $NN", "Key CHAR(255) $NN LOCALIZABLE", 'Name CHAR(255) LOCALIZABLE', 'Value LONGCHAR LOCALIZABLE', "Component_ $S $NN") 1 @(, @('Mark', 1, "Software\Raymond Studio\$Name", 'Folder', '[INSTALLDIR]', 'Main'))
  Table 'Shortcut' @("Shortcut $S $NN", "Directory_ $S $NN", "Name CHAR(128) $NN LOCALIZABLE", "Component_ $S $NN", "Target $S $NN", 'Arguments CHAR(255)', 'Description CHAR(255) LOCALIZABLE', 'Hotkey SHORT', "Icon_ $S", 'IconIndex SHORT', 'ShowCmd SHORT', "WkDir $S") 1 @(
    @('Menu', 'ProgramMenuFolder', $Name, 'Main', "[#$main]", $null, $null, $null, $null, $null, 1, 'INSTALLDIR'), @('Desk', 'DesktopFolder', $Name, 'Main', "[#$main]", $null, $null, $null, $null, $null, 1, 'INSTALLDIR'))
  Table 'RemoveFile' @("FileKey $S $NN", "Component_ $S $NN", 'FileName CHAR(255) LOCALIZABLE', "DirProperty $S $NN", "InstallMode SHORT $NN") 1 @(, @('Folder', 'Main', $null, 'INSTALLDIR', 2))
  Table 'Icon' @("Name $S $NN", "Data OBJECT $NN") 1 @(, @('app.ico', (Get-Item -LiteralPath $Icon)))
  Table 'Upgrade' @("UpgradeCode CHAR(38) $NN", 'VersionMin CHAR(20)', 'VersionMax CHAR(20)', 'Language CHAR(255)', "Attributes LONG $NN", 'Remove CHAR(255)', "ActionProperty $S $NN") 5 @(, @($UPGRADE, '0.0.0', $null, $null, 256, $null, 'OLD'))
  Table 'CustomAction' @("Action $S $NN", "Type SHORT $NN", "Source $S", 'Target CHAR(255)') 1 @(@('Where', 51, 'ARPINSTALLLOCATION', '[INSTALLDIR]'), @('Close', 98, 'INSTALLDIR', '"[INSTALLDIR]Review.exe" --quit'), @('Launch', 210, $main, $null))
  $seq = @("Action $S $NN", 'Condition CHAR(255)', 'Sequence SHORT')
  Table 'InstallExecuteSequence' $seq 1 @(@('FindRelatedProducts', $null, 25), @('CostInitialize', $null, 800), @('FileCost', $null, 900), @('CostFinalize', $null, 1000), @('Where', $null, 1001), @('Close', 'OLD OR REMOVE="ALL"', 1399), @('InstallValidate', $null, 1400), @('InstallInitialize', $null, 1500), @('RemoveExistingProducts', $null, 1501), @('ProcessComponents', $null, 1600), @('UnpublishFeatures', $null, 1800), @('RemoveRegistryValues', $null, 2600), @('RemoveShortcuts', $null, 3200), @('RemoveFiles', $null, 3500), @('InstallFiles', $null, 4000), @('CreateShortcuts', $null, 4500), @('WriteRegistryValues', $null, 5000), @('RegisterUser', $null, 6000), @('RegisterProduct', $null, 6100), @('PublishFeatures', $null, 6300), @('PublishProduct', $null, 6400), @('InstallFinalize', $null, 6600))
  Table 'InstallUISequence' $seq 1 @(@('FindRelatedProducts', $null, 25), @('CostInitialize', $null, 800), @('FileCost', $null, 900), @('CostFinalize', $null, 1000), @('ExecuteAction', $null, 1300), @('Launch', 'NOT Installed', 1400))
  Sql 'INSERT INTO `_Streams` (`Name`, `Data`) VALUES (?, ?)' (Record @('app.cab', (Get-Item (Join-Path $tmp 'app.cab'))))

  $si = $db.GetType().InvokeMember('SummaryInformation', 'GetProperty', $null, $db, [object[]]@(20))
  foreach ($x in @(@(1, 1252), @(2, 'Installation Database'), @(3, 'Review'), @(4, 'Raymond Studio'), @(5, 'Installer'), @(6, "Review $Version"), @(7, 'x64;1033'), @(9, [Guid]::NewGuid().ToString('B').ToUpper()), @(14, 500), @(15, 10), @(19, 2))) { [void]$si.GetType().InvokeMember('Property', 'SetProperty', $null, $si, [object[]]$x) }       # 15 填 10：压缩包，并且不要管理员权限
  Call $si 'Persist' | Out-Null; Call $db 'Commit' | Out-Null
} finally {
  foreach ($o in $si, $db, $msi) { if ($o) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($o) } }; $si = $db = $msi = $null; [GC]::Collect(); [GC]::WaitForPendingFinalizers()
  Remove-Item -LiteralPath $tmp -Recurse -Force
}
