# Installs Jimaku on Windows for the current user. No administrator needed. In PowerShell:
#   irm https://github.com/v2d27/jimaku/releases/latest/download/install.ps1 | iex
#   & ([scriptblock]::Create((irm https://github.com/v2d27/jimaku/releases/latest/download/install.ps1))) remove
# Jimaku runs it too, for an upgrade. The last line is then the place of the program.
param([string]$Action = 'install')

function Invoke-JimakuSetup([string]$Action) {
  $ErrorActionPreference = 'Stop'
  # The bar with the progress makes downloads many times slower.
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
  $releases = if ($env:JIMAKU_RELEASES) { $env:JIMAKU_RELEASES } else { 'https://github.com/v2d27/jimaku/releases/latest/download' }
  $folder = Join-Path $env:LOCALAPPDATA 'Programs\Jimaku'
  $program = Join-Path $folder 'jimaku.exe'
  $link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Jimaku.lnk'

  if ($Action -eq 'remove') {
    if (Test-Path $program) {
      Start-Process $program -ArgumentList 'quit' -Wait -WindowStyle Hidden
      Start-Sleep 1
      Remove-Item $folder -Recurse -Force
    }
    Remove-Item $link -ErrorAction SilentlyContinue
    Write-Output "Removed. Settings are still in $env:APPDATA\jimaku, conversations and models in $env:LOCALAPPDATA\jimaku"
    return
  }
  if ($Action -ne 'install') { throw "unknown option `"$Action`"" }

  if (-not [Environment]::Is64BitOperatingSystem) { throw 'Jimaku needs a 64-bit Windows 10 or 11.' }
  $arm = (Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment').PROCESSOR_ARCHITECTURE -eq 'ARM64'
  if ($arm) { throw 'Jimaku is not made for Windows on ARM.' }
  $package = 'Jimaku-Windows-x64.zip'
  $tmp = Join-Path ([IO.Path]::GetTempPath()) "jimaku-$([Guid]::NewGuid())"
  New-Item $tmp -ItemType Directory | Out-Null
  try {
    if (-not $env:JIMAKU_UPGRADE) { Write-Output 'Downloading Jimaku...' }
    $zip = Join-Path $tmp $package
    Invoke-WebRequest "$releases/$package" -OutFile $zip -UseBasicParsing
    $sums = Join-Path $tmp 'SHA256SUMS'
    Invoke-WebRequest "$releases/SHA256SUMS" -OutFile $sums -UseBasicParsing
    $wanted = Get-Content $sums | Where-Object { $_.EndsWith(" $package") } | ForEach-Object { $_.Split(' ')[0] }
    if (-not $wanted -or (Get-FileHash $zip -Algorithm SHA256).Hash -ne $wanted) { throw 'The download is damaged, try again.' }
    Expand-Archive $zip $tmp

    New-Item $folder -ItemType Directory -Force | Out-Null
    # A running program cannot be replaced, but its files can get another name.
    Get-ChildItem $folder -Filter '*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
    foreach ($file in Get-ChildItem (Join-Path $tmp 'Jimaku')) {
      $target = Join-Path $folder $file.Name
      if (Test-Path $target) { Rename-Item $target "$($file.Name).$([Guid]::NewGuid().ToString('N')).old" }
      Copy-Item $file.FullName $target
    }
    Get-ChildItem $folder -Filter '*.old' | Remove-Item -Force -ErrorAction SilentlyContinue
  } finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
  }

  $shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
  $shortcut.TargetPath = $program
  $shortcut.WorkingDirectory = $folder
  $shortcut.Save()
  if ($env:JIMAKU_UPGRADE) {
    Write-Output $program
  } else {
    Write-Output 'Installed. Open Jimaku from the Start menu.'
    if (Get-Process jimaku -ErrorAction SilentlyContinue) { Write-Output 'Jimaku is running: quit and open it again for the new version.' }
  }
}

# Last line: a download that stops half way runs nothing.
Invoke-JimakuSetup $Action
