$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true' -or $env:BRISA_RUNNER -ne 'github-hosted') {
    throw 'This installation check requires a disposable GitHub-hosted runner.'
}

$dir = "$env:RUNNER_TEMP\Brisa"
$setup = Start-Process 'target\dist\Brisa-Windows-x64-Setup.exe' -Wait -PassThru `
    -ArgumentList '/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART', "/DIR=`"$dir`""
if ($setup.ExitCode -ne 0) { throw "Setup failed: $($setup.ExitCode)" }

$link = Join-Path ([Environment]::GetFolderPath('Programs')) 'Brisa.lnk'
if (!(Test-Path $link)) { throw 'Start menu shortcut missing' }
$shortcut = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
if ($shortcut.TargetPath -ne "$dir\Brisa.exe") { throw 'Unexpected shortcut target' }
if ((Get-FileHash $shortcut.TargetPath).Hash -ne (Get-FileHash 'target\release\Brisa.exe').Hash) {
    throw 'Installed executable differs from release build'
}

Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class BrisaIcon {
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr LoadLibraryEx(string path, IntPtr file, uint flags);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern IntPtr LoadImage(IntPtr module, IntPtr name, uint type, int w, int h, uint flags);
}
'@
$module = [BrisaIcon]::LoadLibraryEx($shortcut.TargetPath, [IntPtr]::Zero, 2)
if ($module -eq [IntPtr]::Zero) { throw 'Cannot read installed resources' }
foreach ($size in 0, 16, 20, 24, 30, 32, 36, 40, 48, 60, 64, 72, 80, 96, 128, 256) {
    $flags = if ($size -eq 0) { 0x8040 } else { 0 }
    $icon = [BrisaIcon]::LoadImage($module, [IntPtr]1, 1, $size, $size, $flags)
    if ($icon -eq [IntPtr]::Zero) { throw "Cannot load icon at size $size" }
    Write-Host "Loaded resource 1: $size (0 = GPUI default)"
}
