using SkiaSharp;
using System;
using System.Runtime.InteropServices;

namespace PuddingPet;

/// <summary>Owns the premultiplied BGRA DIB submitted to a Win32 per-pixel-alpha window.</summary>
internal sealed class LayeredSurface : IDisposable
{
    private readonly IntPtr screen;
    private readonly IntPtr memory;
    private readonly IntPtr bitmap;
    private readonly IntPtr previous;
    public IntPtr Pixels { get; }
    public SKSurface Surface { get; }
    public int Width { get; }
    public int Height { get; }

    public LayeredSurface(int width, int height)
    {
        Width = width;
        Height = height;
        screen = NativeMethods.GetDC(IntPtr.Zero);
        memory = CreateCompatibleDC(screen);
        var info = new BitmapInfo { Header = new BitmapHeader { Size = 40, Width = width, Height = -height, Planes = 1, Bits = 32 } };
        bitmap = CreateDIBSection(screen, ref info, 0, out var pixels, IntPtr.Zero, 0);
        if (bitmap == IntPtr.Zero || pixels == IntPtr.Zero) throw new InvalidOperationException("Cannot allocate layered window pixels");
        Pixels = pixels;
        previous = SelectObject(memory, bitmap);
        Surface = SKSurface.Create(new SKImageInfo(width, height, SKColorType.Bgra8888, SKAlphaType.Premul), pixels, width * 4)
            ?? throw new InvalidOperationException("Cannot attach the raster surface");
    }

    public byte AlphaAt(int x, int y) => x >= 0 && x < Width && y >= 0 && y < Height
        ? Marshal.ReadByte(Pixels, (y * Width + x) * 4 + 3) : (byte)0;

    public void Present(IntPtr window, int x, int y, byte opacity = 255)
    {
        Surface.Canvas.Flush();
        var destination = new NativeMethods.Point { X = x, Y = y };
        var source = new NativeMethods.Point();
        var size = new NativeSize { Width = Width, Height = Height };
        var blend = new Blend { ConstantAlpha = opacity, AlphaFormat = 1 };
        if (!UpdateLayeredWindow(window, screen, ref destination, ref size, memory, ref source, 0, ref blend, 2))
            throw new InvalidOperationException("UpdateLayeredWindow failed: " + Marshal.GetLastWin32Error());
    }

    public void Save(string path)
    {
        using var image = Surface.Snapshot();
        using var data = image.Encode(SKEncodedImageFormat.Png, 100);
        using var output = System.IO.File.Create(path);
        data.SaveTo(output);
    }

    public void Dispose()
    {
        Surface.Dispose();
        SelectObject(memory, previous);
        DeleteObject(bitmap);
        DeleteDC(memory);
        NativeMethods.ReleaseDC(IntPtr.Zero, screen);
    }

    [StructLayout(LayoutKind.Sequential)] private struct NativeSize { public int Width, Height; }
    [StructLayout(LayoutKind.Sequential, Pack = 1)] private struct Blend { public byte Operation, Flags, ConstantAlpha, AlphaFormat; }
    [StructLayout(LayoutKind.Sequential)] private struct BitmapHeader { public uint Size; public int Width, Height; public ushort Planes, Bits; public uint Compression, ImageSize; public int XPels, YPels; public uint Used, Important; }
    [StructLayout(LayoutKind.Sequential)] private struct BitmapInfo { public BitmapHeader Header; public uint Colors; }
    [DllImport("gdi32.dll")] private static extern IntPtr CreateCompatibleDC(IntPtr source);
    [DllImport("gdi32.dll")] private static extern IntPtr CreateDIBSection(IntPtr source, ref BitmapInfo info, uint usage, out IntPtr pixels, IntPtr section, uint offset);
    [DllImport("gdi32.dll")] private static extern IntPtr SelectObject(IntPtr context, IntPtr value);
    [DllImport("gdi32.dll")] private static extern bool DeleteObject(IntPtr value);
    [DllImport("gdi32.dll")] private static extern bool DeleteDC(IntPtr context);
    [DllImport("user32.dll", SetLastError = true)] private static extern bool UpdateLayeredWindow(IntPtr window, IntPtr screen, ref NativeMethods.Point destination, ref NativeSize size, IntPtr source, ref NativeMethods.Point sourcePoint, uint colorKey, ref Blend blend, uint flags);
}
