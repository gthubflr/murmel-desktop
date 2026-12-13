# Fotografiert nur das Murmel-Fenster (nicht den Bildschirm): startet die App, klickt optional einen
# Abschnitt der Seitenleiste an und speichert das Fenster als PNG.
# Beispiel: screenshot-window.ps1 -Out C:\Temp\a.png -SidebarIndex 4
param(
  [Parameter(Mandatory = $true)][string]$Out,
  [int]$SidebarIndex = -1,       # 0 = erster Abschnitt der Seitenleiste
  [int]$Scroll = 0,              # Mausrad-Schritte nach unten im Inhalt
  [int]$Width = 1100,
  [int]$Height = 800,
  [string]$Exe = ""
)
$ErrorActionPreference = "Stop"
if (-not $Exe) { $Exe = Join-Path (Split-Path -Parent $PSScriptRoot) "src-tauri\target\release\handy.exe" }
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr dc, uint flags);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool repaint);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags, uint dx, uint dy, int data, UIntPtr extra);
}
"@
Get-Process handy -ErrorAction SilentlyContinue | Stop-Process -Force
$p = Start-Process -FilePath $Exe -PassThru -WorkingDirectory (Split-Path -Parent $Exe)
try {
  $hwnd = [IntPtr]::Zero
  for ($i = 0; $i -lt 60 -and $hwnd -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 500
    $p.Refresh()
    if ($p.MainWindowHandle -ne [IntPtr]::Zero) { $hwnd = $p.MainWindowHandle }
  }
  if ($hwnd -eq [IntPtr]::Zero) { throw "Kein Murmel-Fenster gefunden" }
  [void][Win]::MoveWindow($hwnd, 80, 60, $Width, $Height, $true)
  [void][Win]::SetForegroundWindow($hwnd)
  Start-Sleep -Seconds 3

  $r = New-Object Win+RECT
  [void][Win]::GetWindowRect($hwnd, [ref]$r)
  if ($SidebarIndex -ge 0) {
    # Seitenleiste (gemessen): erster Abschnitt bei 132 px, danach je 47 px.
    $x = $r.Left + 90
    $y = $r.Top + 132 + 47 * $SidebarIndex
    [void][Win]::SetCursorPos($x, $y)
    [Win]::mouse_event(0x0002, 0, 0, 0, [UIntPtr]::Zero)
    [Win]::mouse_event(0x0004, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Seconds 2
  }
  for ($i = 0; $i -lt $Scroll; $i++) {
    [void][Win]::SetCursorPos($r.Left + 600, $r.Top + 400)
    [Win]::mouse_event(0x0800, 0, 0, -120, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 150
  }
  Start-Sleep -Milliseconds 500
  $w = $r.Right - $r.Left; $h = $r.Bottom - $r.Top
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $dc = $g.GetHdc()
  [void][Win]::PrintWindow($hwnd, $dc, 2)
  $g.ReleaseHdc($dc)
  $bmp.Save($Out)
  "Gespeichert: $Out ($w x $h)"
} finally {
  if (-not $p.HasExited) { Stop-Process -Id $p.Id -Force }
}
