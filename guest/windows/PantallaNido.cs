using System;
using System.IO;
using System.Runtime.InteropServices;
using System.Threading;

// Agente de una sola pantalla para el controlador de pantalla VirtIO de Windows.
internal static class PantallaNido
{
    [StructLayout(LayoutKind.Sequential)]
    struct OpenAdapter { public IntPtr dc; public uint handle, luidLow; public int luidHigh; public uint source; }
    [StructLayout(LayoutKind.Sequential)]
    struct Escape { public uint adapter, device, type, flags; public IntPtr data; public uint size, context; }
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Mode
    {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string device;
        public ushort spec, version, size, extra;
        public uint fields;
        public int x, y;
        public uint orientation, fixedOutput;
        public short color, duplex, yRes, ttOption, collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string form;
        public ushort logPixels;
        public uint bits, width, height, flags, frequency, icmMethod, icmIntent,
            mediaType, ditherType, reserved1, reserved2, panningWidth, panningHeight;
    }

    [DllImport("user32.dll")] static extern IntPtr GetDC(IntPtr window);
    [DllImport("user32.dll")] static extern int ReleaseDC(IntPtr window, IntPtr dc);
    [DllImport("gdi32.dll")] static extern int D3DKMTOpenAdapterFromHdc(ref OpenAdapter adapter);
    [DllImport("gdi32.dll")] static extern int D3DKMTCloseAdapter(ref uint handle);
    [DllImport("gdi32.dll")] static extern int D3DKMTEscape(ref Escape request);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern bool EnumDisplaySettingsW(string device, int index, ref Mode mode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    static extern int ChangeDisplaySettingsExW(string device, ref Mode mode, IntPtr window, uint flags, IntPtr param);

    // ABI pública de viogpudo: tipo (16 bits), longitud (16), ancho (16), alto (16).
    static string Sync()
    {
        var adapter = new OpenAdapter { dc = GetDC(IntPtr.Zero) };
        try {
            int status = D3DKMTOpenAdapterFromHdc(ref adapter);
            if (status != 0) return "Abrir adaptador: " + status.ToString("X");
            IntPtr data = Marshal.AllocHGlobal(8);
            try {
                Marshal.WriteInt64(data, 0);
                Marshal.WriteInt16(data, 0, 1); // VIOGPU_GET_CUSTOM_RESOLUTION
                Marshal.WriteInt16(data, 2, 4);
                var request = new Escape { adapter = adapter.handle, data = data, size = 8 };
                status = D3DKMTEscape(ref request);
                if (status != 0) return "Leer modo VirtIO: " + status.ToString("X");
                uint width = (ushort)Marshal.ReadInt16(data, 4);
                uint height = (ushort)Marshal.ReadInt16(data, 6);
                Mode mode = new Mode { size = (ushort)Marshal.SizeOf(typeof(Mode)) };
                if (!EnumDisplaySettingsW(null, -1, ref mode)) return "Sin modo actual";
                string dimensions = mode.width + "x" + mode.height + " -> " + width + "x" + height;
                if (width == mode.width && height == mode.height) return dimensions;
                if (width < 320 || height < 200 || width > 8192 || height > 8192) return "Modo fuera de rango: " + dimensions;
                mode.width = width; mode.height = height;
                mode.fields = 0x80000 | 0x100000; // DM_PELSWIDTH | DM_PELSHEIGHT
                return dimensions + " cambio=" + ChangeDisplaySettingsExW(null, ref mode, IntPtr.Zero, 0, IntPtr.Zero);
            } finally { Marshal.FreeHGlobal(data); D3DKMTCloseAdapter(ref adapter.handle); }
        } finally { ReleaseDC(IntPtr.Zero, adapter.dc); }
    }

    public static void Main(string[] args)
    {
        if (args.Length == 1 && args[0] == "--comprobar") {
            File.WriteAllText(Path.Combine(Path.GetTempPath(), "Nido-pantalla.txt"), Sync());
            return;
        }
        bool first;
        using (var mutex = new Mutex(true, "Local\\NidoPantalla", out first)) {
            if (!first) return;
            while (true) {
                Sync();
                try {
                    using (var changed = EventWaitHandle.OpenExisting("Global\\VioGpuResolutionEvent0",
                        System.Security.AccessControl.EventWaitHandleRights.Synchronize))
                        changed.WaitOne(3000); // Recuperar un aviso perdido o un reinicio del controlador.
                } catch (WaitHandleCannotBeOpenedException) { Thread.Sleep(3000); }
                  catch (UnauthorizedAccessException) { Thread.Sleep(3000); }
            }
        }
    }
}
