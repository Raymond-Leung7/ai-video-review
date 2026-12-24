// 自检用的小帮手：在一个看不见的桌面上开程序、找窗口、按系统的「打开」窗口、模拟拖文件。win.cjs 现编现用
using System; using System.Collections.Generic; using System.Collections.Specialized; using System.Drawing; using System.Drawing.Imaging; using System.Linq; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows.Forms;
static class Desk {
  const CharSet U = CharSet.Unicode; const string NAME = "review_test"; delegate bool EP(IntPtr h, IntPtr l);
  [StructLayout(LayoutKind.Sequential, CharSet = U)] struct SI { public int cb; public string r, desk, title; public int x, y, xs, ys, xc, yc, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
  [StructLayout(LayoutKind.Sequential)] struct RC { public int l, t, r, b; }
  [StructLayout(LayoutKind.Sequential)] struct WP { public int len, flags, show, a, b, c, d; public RC n; }
  [DllImport("user32", CharSet = U, SetLastError = true)] static extern IntPtr CreateDesktopW(string n, IntPtr a, IntPtr b, int f, uint acc, IntPtr s);
  [DllImport("kernel32", CharSet = U, SetLastError = true)] static extern bool CreateProcessW(string app, string cmd, IntPtr a, IntPtr b, bool inh, uint f, IntPtr env, string dir, ref SI si, out PI pi);
  [DllImport("user32", CharSet = U, SetLastError = true)] static extern IntPtr CreateWindowStationW(string n, int f, uint acc, IntPtr s); [DllImport("user32", SetLastError = true)] static extern bool SetProcessWindowStation(IntPtr h); [DllImport("user32")] static extern IntPtr GetProcessWindowStation(); [DllImport("user32", CharSet = U)] static extern bool GetUserObjectInformationW(IntPtr h, int i, IntPtr s, int n, out int need);
  [DllImport("kernel32")] static extern IntPtr GetStdHandle(int n); [DllImport("kernel32")] static extern uint WaitForSingleObject(IntPtr h, uint ms); [DllImport("kernel32")] static extern bool GetExitCodeProcess(IntPtr h, out int code);
  [DllImport("user32")] static extern bool EnumWindows(EP f, IntPtr l); [DllImport("user32")] static extern bool EnumChildWindows(IntPtr h, EP f, IntPtr l); [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32", CharSet = U)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = U)] static extern int GetWindowTextW(IntPtr h, StringBuilder s, int n); [DllImport("user32", CharSet = U)] static extern IntPtr GetPropW(IntPtr h, string n);
  [DllImport("user32")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32")] static extern bool GetWindowRect(IntPtr h, out RC r); [DllImport("user32")] static extern bool GetWindowPlacement(IntPtr h, ref WP p); [DllImport("user32")] static extern int GetDlgCtrlID(IntPtr h); [DllImport("user32")] static extern IntPtr GetForegroundWindow();
  [DllImport("user32", CharSet = U)] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, string l); [DllImport("user32")] static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); [DllImport("user32")] static extern bool ShowWindow(IntPtr h, int c); [DllImport("user32")] static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int w, int t, uint f);
  [DllImport("kernel32")] static extern uint GetCurrentThreadId(); [DllImport("user32")] static extern bool EnumThreadWindows(uint t, EP f, IntPtr l); [DllImport("user32", CharSet = U)] static extern IntPtr FindWindowExW(IntPtr p, IntPtr after, string c, string n);
  [DllImport("user32")] static extern bool PrintWindow(IntPtr h, IntPtr dc, uint f); [DllImport("user32")] static extern bool SetProcessDpiAwarenessContext(IntPtr v); [DllImport("dwmapi")] static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int n);
  static string Cls(IntPtr h) { var s = new StringBuilder(200); GetClassNameW(h, s, 200); return s.ToString(); }
  static string Txt(IntPtr h) { var s = new StringBuilder(400); GetWindowTextW(h, s, 400); return s.ToString(); }
  static List<IntPtr> Tops(int pid) { var l = new List<IntPtr>(); EnumWindows((h, x) => { int p; GetWindowThreadProcessId(h, out p); if (p == pid) l.Add(h); return true; }, IntPtr.Zero); return l; }
  static List<IntPtr> Kids(IntPtr w) { var l = new List<IntPtr>(); EnumChildWindows(w, (h, x) => { l.Add(h); return true; }, IntPtr.Zero); return l; }
  static IntPtr Main1(int pid) { return Tops(pid).FirstOrDefault(h => { RC r; GetWindowRect(h, out r); return Cls(h) == "Window Class" && r.r - r.l > 200; }); }
  static string Q(string s) { return "\"" + s.Replace("\\", "\\\\").Replace("\"", "\\\"") + "\""; }
  [STAThread] static int Main(string[] a) {
    SetProcessDpiAwarenessContext((IntPtr)(-4)); Console.OutputEncoding = new UTF8Encoding(false); int pid = 0; if (a.Length > 1) int.TryParse(a[1], out pid);
    switch (a[0]) {
      case "on": case "apart": { // 在看不见的桌面上跑一条命令，等它结束。apart 是连剪贴板都分开的另一个地方，那里没有显卡
        string home = ""; IntPtr mine = GetProcessWindowStation(), dk; if (a[0] == "apart") { var ws = CreateWindowStationW(null, 0, 0x37F, IntPtr.Zero); if (ws == IntPtr.Zero) return 92; var s = Marshal.AllocHGlobal(600); int need; if (!GetUserObjectInformationW(ws, 2, s, 600, out need)) return 93; home = Marshal.PtrToStringUni(s) + "\\"; if (!SetProcessWindowStation(ws)) return 94; }
        dk = CreateDesktopW(NAME, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero); if (home != "") SetProcessWindowStation(mine); if (dk == IntPtr.Zero) return 90; var si = new SI(); si.cb = Marshal.SizeOf(si); si.desk = home + NAME; si.flags = 0x100; si.i = GetStdHandle(-10); si.o = GetStdHandle(-11); si.e = GetStdHandle(-12); PI pi;
        if (!CreateProcessW(null, a[1], IntPtr.Zero, IntPtr.Zero, true, 0, IntPtr.Zero, null, ref si, out pi)) return 91; if (a.Length > 2) { Console.WriteLine(pi.pid); Console.Out.Flush(); } WaitForSingleObject(pi.p, 0xffffffff); int code; GetExitCodeProcess(pi.p, out code); return code; }
      case "win": { // 主窗口现在什么样
        var h = Main1(pid); if (h == IntPtr.Zero) { Console.WriteLine("null"); return 0; } RC r; GetWindowRect(h, out r); var p = new WP(); p.len = Marshal.SizeOf(p); GetWindowPlacement(h, ref p); int dark; DwmGetWindowAttribute(h, 20, out dark, 4); var b = Screen.FromHandle(h).Bounds;
        Console.WriteLine("{{\"title\":{0},\"visible\":{1},\"x\":{2},\"y\":{3},\"w\":{4},\"h\":{5},\"show\":{6},\"dark\":{7},\"top\":{8},\"sx\":{9},\"sy\":{10},\"sw\":{11},\"sh\":{12},\"drop\":{13}}}", Q(Txt(h)), IsWindowVisible(h) ? "true" : "false", r.l, r.t, r.r - r.l, r.b - r.t, p.show, dark, GetForegroundWindow() == h ? "true" : "false", b.X, b.Y, b.Width, b.Height, Kids(h).Count(k => GetPropW(k, "OleDropTargetInterface") != IntPtr.Zero)); return 0; }
      case "clip": Console.Write(Clipboard.GetText()); return 0; // 剪贴板里现在是什么
      case "close": PostMessageW(Main1(pid), 0x10, IntPtr.Zero, IntPtr.Zero); return 0;
      case "show": ShowWindow(Main1(pid), int.Parse(a[2])); return 0; // 1 还原，2 最小化，3 最大化
      case "move": SetWindowPos(Main1(pid), IntPtr.Zero, int.Parse(a[2]), int.Parse(a[3]), int.Parse(a[4]), int.Parse(a[5]), 0x14); return 0;
      case "shot": { var h = Main1(pid); RC r; GetWindowRect(h, out r); using (var m = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(m)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } m.Save(a[2], ImageFormat.Png); } return 0; }
      case "flash": { // 从现在起盯着窗口，看有没有闪过白的
        var end = DateTime.Now.AddMilliseconds(int.Parse(a[2])); int n = 0, max = 0; while (DateTime.Now < end) { var h = Main1(pid); if (h == IntPtr.Zero || !IsWindowVisible(h)) { Thread.Sleep(5); continue; } RC r; GetWindowRect(h, out r); using (var m = new Bitmap(r.r - r.l, r.b - r.t)) { using (var g = Graphics.FromImage(m)) { var dc = g.GetHdc(); PrintWindow(h, dc, 2); g.ReleaseHdc(dc); } int w = 0; for (int y = 60; y < m.Height - 20; y += 40) for (int x = 20; x < m.Width - 20; x += 40) if (m.GetPixel(x, y).GetBrightness() > .8f) w++; max = Math.Max(max, w * 100 / Math.Max(1, (m.Height / 40) * (m.Width / 40))); n++; } } Console.WriteLine("{{\"n\":{0},\"white\":{1}}}", n, max); return 0; }
      case "pick": { // 在系统的「打开」窗口里填文件名，按打开
        for (int i = 0; i < 100; i++) { Thread.Sleep(60); var d = Tops(pid).FirstOrDefault(h => Cls(h) == "#32770" && IsWindowVisible(h)); if (d == IntPtr.Zero) continue; var c = Kids(d); var box = c.FirstOrDefault(k => Cls(k) == "Edit" && c.Any(z => GetDlgCtrlID(z) == 1148)); if (box == IntPtr.Zero) continue; Console.WriteLine(Q(Txt(d))); if (a.Length < 3) { PostMessageW(d, 0x111, (IntPtr)2, IntPtr.Zero); return 0; } Thread.Sleep(300);
          foreach (var name in a.Skip(2)) { foreach (var e in c.Where(k => Cls(k) == "Edit")) SendMessageW(e, 0xC, IntPtr.Zero, name); Thread.Sleep(150); PostMessageW(d, 0x111, (IntPtr)1, IntPtr.Zero); Thread.Sleep(500); } return 0; } return 5; }
      case "drop": { // 从自己的小窗口里拖出文件，在鼠标所在的地方松手
        var l = new StringCollection(); l.AddRange(a.Skip(2).ToArray()); var f = new Form { Width = 60, Height = 60, FormBorderStyle = FormBorderStyle.None, StartPosition = FormStartPosition.Manual, Location = new Point(900, 900), ShowInTaskbar = false }; int k = 0; f.QueryContinueDrag += (s, e) => { e.Action = ++k > 4 ? DragAction.Drop : DragAction.Continue; }; f.GiveFeedback += (s, e) => Console.WriteLine("feedback " + e.Effect); var me = GetCurrentThreadId(); new Thread(() => { for (int i = 0; i < 60; i++) { Thread.Sleep(60); var w = new List<IntPtr>(); EnumThreadWindows(me, (h, x) => { w.Add(h); return true; }, IntPtr.Zero); for (var h = IntPtr.Zero; (h = FindWindowExW((IntPtr)(-3), h, null, null)) != IntPtr.Zero;) { int p; if (GetWindowThreadProcessId(h, out p) == me) w.Add(h); } foreach (var h in w) PostMessageW(h, 0x200, IntPtr.Zero, (IntPtr)(i % 9)); } Console.WriteLine("超时，问了 " + k + " 次"); Environment.Exit(6); }) { IsBackground = true }.Start();        // 这个桌面没有真鼠标，自己发几下移动，让系统的拖放走下去
        f.Shown += (s, e) => { var d = new DataObject(); d.SetFileDropList(l); Console.WriteLine("{0} {1}", f.DoDragDrop(d, DragDropEffects.All), Cursor.Position); f.Close(); }; Application.Run(f); return 0; }
    }
    return 1;
  }
}
