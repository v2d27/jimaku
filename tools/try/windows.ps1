# For tools/try/run.sh: what a person would do on Windows.
#   grab FILE | click X Y | drag X Y X2 Y2 | windows | speech FILE TEXT | play FILE
param([string]$what, [string]$a, [string]$b, [string]$c, [string]$d)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  public delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool EnumWindows(Each e, IntPtr l);
  [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern IntPtr WindowFromPoint(P p);
  public static string Name(IntPtr h) { var s = new StringBuilder(200); GetWindowText(h, s, 200); return s.ToString(); }
  public static string List() {
    var o = new List<string>();
    EnumWindows((h, l) => { if (IsWindowVisible(h) && Name(h) != "") { R r; GetWindowRect(h, out r);
      var p = new P { x = (r.l + r.r) / 2, y = r.b - 20 };
      o.Add(string.Format("{0}|{1}|{2}|{3}|{4}|style {5:x}|under the mouse there: {6}{7}", Name(h), r.l, r.t, r.r - r.l, r.b - r.t, GetWindowLong(h, -20), Name(WindowFromPoint(p)), h == GetForegroundWindow() ? "|has the keyboard" : "")); } return true; }, IntPtr.Zero);
    return string.Join("\n", o);
  }
}
'@
[void][W]::SetProcessDPIAware()
switch ($what) {
  'grab' {
    $s = [System.Windows.Forms.SystemInformation]::VirtualScreen
    $p = New-Object System.Drawing.Bitmap $s.Width, $s.Height
    $g = [System.Drawing.Graphics]::FromImage($p)
    $g.CopyFromScreen($s.Location, [System.Drawing.Point]::Empty, $s.Size)
    $p.Save($a)
  }
  'click' { [void][W]::SetCursorPos($a, $b); Start-Sleep -m 200; [W]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -m 80; [W]::mouse_event(4, 0, 0, 0, 0) }
  'drag' {
    [void][W]::SetCursorPos($a, $b); Start-Sleep -m 300; [W]::mouse_event(2, 0, 0, 0, 0); Start-Sleep -m 100
    1..20 | ForEach-Object { [void][W]::SetCursorPos([int]$a + ([int]$c - [int]$a) * $_ / 20, [int]$b + ([int]$d - [int]$b) * $_ / 20); Start-Sleep -m 20 }
    Start-Sleep -m 100; [W]::mouse_event(4, 0, 0, 0, 0)
  }
  'windows' { [W]::List() }
  'speech' {
    Add-Type -AssemblyName System.Speech
    $s = New-Object System.Speech.Synthesis.SpeechSynthesizer
    $s.SetOutputToWaveFile($a, (New-Object System.Speech.AudioFormat.SpeechAudioFormatInfo 16000, Sixteen, Mono))
    $s.Speak($b); $s.Dispose()
  }
  'play' { (New-Object System.Media.SoundPlayer $a).PlaySync() }
}
