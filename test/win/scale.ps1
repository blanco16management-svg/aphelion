# scale.ps1 <steps>: makes everything on the screen bigger. 0 is 100%, 1 is 125%, 2 is 150%.
# Windows has no official way to do this without signing out; this is the call its own settings page makes.
param([int]$Steps)
Add-Type @'
using System; using System.Runtime.InteropServices;
public static class Scale {
  [StructLayout(LayoutKind.Sequential)] public struct Luid { public uint Low; public int High; }
  [StructLayout(LayoutKind.Sequential)] public struct Head { public int Type; public int Size; public Luid Adapter; public uint Id; }
  [StructLayout(LayoutKind.Sequential)] public struct Put { public Head H; public int Rel; }
  [DllImport("user32")] static extern int GetDisplayConfigBufferSizes(uint f, out uint p, out uint m);
  [DllImport("user32")] static extern int QueryDisplayConfig(uint f, ref uint p, byte[] ps, ref uint m, byte[] ms, IntPtr t);
  [DllImport("user32")] static extern int DisplayConfigSetDeviceInfo(ref Put p);
  public static string Go(int rel) {
    uint p, m; GetDisplayConfigBufferSizes(2, out p, out m);
    var ps = new byte[p * 72]; var ms = new byte[m * 64];
    int r = QueryDisplayConfig(2, ref p, ps, ref m, ms, IntPtr.Zero); if (r != 0) return "query " + r;
    var s = new Put(); s.H.Type = -4; s.H.Size = Marshal.SizeOf(typeof(Put)); s.Rel = rel;
    s.H.Adapter.Low = BitConverter.ToUInt32(ps, 0); s.H.Adapter.High = BitConverter.ToInt32(ps, 4); s.H.Id = BitConverter.ToUInt32(ps, 8);
    return "scale " + DisplayConfigSetDeviceInfo(ref s);
  }
}
'@
[Scale]::Go($Steps)
