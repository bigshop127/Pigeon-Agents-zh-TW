param([string]$Out,[switch]$Info)
Add-Type -AssemblyName System.Drawing,System.Windows.Forms
Add-Type @'
using System;using System.Text;using System.Runtime.InteropServices;
public class W{[DllImport("user32.dll")]public static extern bool SetProcessDPIAware();[DllImport("user32.dll")]public static extern IntPtr GetForegroundWindow();[DllImport("user32.dll",CharSet=CharSet.Unicode)]public static extern int GetWindowText(IntPtr h,StringBuilder s,int n);
[StructLayout(LayoutKind.Sequential)]public struct L{public uint c;public uint t;}[DllImport("user32.dll")]public static extern bool GetLastInputInfo(ref L l);}
'@
[void][W]::SetProcessDPIAware()
$s=[Text.StringBuilder]::new(200);[void][W]::GetWindowText([W]::GetForegroundWindow(),$s,200);$l=[W+L]::new();$l.c=8;[void][W]::GetLastInputInfo([ref]$l)
"foreground: $s ; idle s: $(([Environment]::TickCount-[int]$l.t)/1000)"
if($Out -and -not "$s".StartsWith("Pigeon Agents")){"遊戲不在前景，不截圖";exit 2}
if($Out){$b=[Windows.Forms.Screen]::PrimaryScreen.Bounds;$m=[Drawing.Bitmap]::new($b.Width,$b.Height);$g=[Drawing.Graphics]::FromImage($m);$g.CopyFromScreen(0,0,0,0,$m.Size);$m.Save($Out);$g.Dispose();$m.Dispose()}
