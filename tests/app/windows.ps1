param([int]$AppPid)
Add-Type @'
using System; using System.Text; using System.Collections.Generic; using System.Runtime.InteropServices;
public static class W2 { public delegate bool P(IntPtr h, IntPtr l);
 [StructLayout(LayoutKind.Sequential)] public struct R { public int l,t,r,b; }
 [DllImport("user32.dll")] static extern bool EnumWindows(P p, IntPtr l);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll")] static extern bool IsIconic(IntPtr h); [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
 public static List<string> All(uint pid){ var o=new List<string>(); EnumWindows((h,l)=>{uint q;GetWindowThreadProcessId(h,out q); if(q==pid){var s=new StringBuilder(200);var c=new StringBuilder(200);GetWindowText(h,s,200);GetClassName(h,c,200);R r;GetWindowRect(h,out r);o.Add(string.Format("{0}|{1}|visible={2}|min={3}|{4}x{5}",c,s,IsWindowVisible(h),IsIconic(h),r.r-r.l,r.b-r.t));} return true;},IntPtr.Zero); return o; } }
'@
[W2]::All([uint32]$AppPid)
