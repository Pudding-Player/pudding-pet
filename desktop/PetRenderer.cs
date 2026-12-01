using SkiaSharp;
using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;

namespace PuddingPet;

internal sealed class PetRenderer : IDisposable
{
    private sealed record Mesh(float[] Coordinates, SKPoint[] Positions, SKPoint[] Uvs, ushort[] Indices, int Texture, uint[] Masks, bool Inverted, SKBlendMode Blend);
    private readonly IntPtr rig;
    private readonly SKImage[] textures;
    private readonly SKShader[][] shaders;
    private readonly List<SKImage> mipImages = new();
    private readonly Dictionary<(int Texture, int Level, int Mix), SKShader> sampledShaders = new();
    private readonly Mesh[] meshes;
    private readonly int[] commands;
    private SKSurface? maskSurface;
    private float scale, left, top;
    private float lift;
    public float CanvasWidth { get; }
    public float CanvasHeight { get; }
    public string[] Clips { get; }
    public string[] Expressions { get; }
    public int MeshCount => meshes.Length;
    public string CurrentMotion { get; private set; } = "";

    public PetRenderer()
    {
        using var stream = SiteAssets.Open("assets/avatar.p2lrt")!;
        using var input = new MemoryStream();
        stream.CopyTo(input);
        var bytes = input.ToArray();
        var error = new byte[512];
        rig = P2lNative.p2l_rig_load(bytes, (nuint)bytes.Length, error, (nuint)error.Length);
        if (rig == IntPtr.Zero) throw new InvalidDataException(Encoding.UTF8.GetString(error).TrimEnd('\0'));
        P2lNative.p2l_canvas(rig, out var width, out var height);
        CanvasWidth = width; CanvasHeight = height;
        Clips = Enumerable.Range(0, (int)P2lNative.p2l_clip_count(rig)).Select(index => Marshal.PtrToStringUTF8(P2lNative.p2l_clip_id(rig, (uint)index))!).ToArray();
        Expressions = Enumerable.Range(0, (int)P2lNative.p2l_expression_count(rig)).Select(index => Marshal.PtrToStringUTF8(P2lNative.p2l_expression_id(rig, (uint)index))!).ToArray();
        textures = new SKImage[P2lNative.p2l_texture_count(rig)];
        shaders = new SKShader[textures.Length][];
        for (uint index = 0; index < textures.Length; index++)
        {
            var pointer = P2lNative.p2l_texture_png(rig, index, out var length, out _, out _);
            var data = new byte[checked((int)length)];
            Marshal.Copy(pointer, data, 0, data.Length);
            textures[index] = SKImage.FromEncodedData(data) ?? throw new InvalidDataException("Invalid model texture");
            var image = textures[index];
            var levels = new List<SKShader>();
            while (true)
            {
                levels.Add(image.ToShader(SKShaderTileMode.Clamp, SKShaderTileMode.Clamp,
                    new SKSamplingOptions(SKFilterMode.Linear), SKMatrix.CreateScale(textures[index].Width / (float)image.Width, textures[index].Height / (float)image.Height)));
                if (image.Width <= 128 || image.Height <= 128) break;
                using var downsample = SKSurface.Create(new SKImageInfo(Math.Max(1, image.Width / 2), Math.Max(1, image.Height / 2), SKColorType.Bgra8888, SKAlphaType.Premul));
                downsample.Canvas.Clear(SKColors.Transparent);
                downsample.Canvas.DrawImage(image, new SKRect(0, 0, image.Width / 2, image.Height / 2), new SKSamplingOptions(SKFilterMode.Linear));
                image = downsample.Snapshot();
                mipImages.Add(image);
            }
            shaders[index] = levels.ToArray();
        }
        meshes = new Mesh[P2lNative.p2l_mesh_count(rig)];
        for (uint index = 0; index < meshes.Length; index++)
        {
            var count = (int)P2lNative.p2l_mesh_vertex_count(rig, index);
            var uv = new float[count * 2];
            Marshal.Copy(P2lNative.p2l_mesh_uvs(rig, index), uv, 0, uv.Length);
            var texture = P2lNative.p2l_mesh_texture(rig, index);
            var coordinates = new SKPoint[count];
            for (var vertex = 0; vertex < count; vertex++) coordinates[vertex] = new SKPoint(uv[vertex * 2] * textures[texture].Width, uv[vertex * 2 + 1] * textures[texture].Height);
            var pointer = P2lNative.p2l_mesh_indices(rig, index, out var indexCount);
            var indices = new int[indexCount];
            Marshal.Copy(pointer, indices, 0, indices.Length);
            var maskCount = P2lNative.p2l_mesh_masks(rig, index, null, 0, out var inverted);
            var masks = new uint[maskCount];
            P2lNative.p2l_mesh_masks(rig, index, masks, maskCount, out inverted);
            var blend = P2lNative.p2l_mesh_blend(rig, index, out _);
            var mode = blend switch { 0 => SKBlendMode.SrcOver, 1 or 3 or 4 => SKBlendMode.Plus, 2 or 6 => SKBlendMode.Multiply, 5 => SKBlendMode.Darken, 9 => SKBlendMode.Lighten, 10 => SKBlendMode.Screen, 11 => SKBlendMode.ColorDodge, 12 => SKBlendMode.Overlay, 13 => SKBlendMode.SoftLight, 14 => SKBlendMode.HardLight, 16 => SKBlendMode.Hue, 17 => SKBlendMode.Color, _ => throw new InvalidDataException("Unsupported model blend mode: " + blend) };
            meshes[index] = new Mesh(new float[count * 2], new SKPoint[count], coordinates, indices.Select(value => checked((ushort)value)).ToArray(), texture, masks, inverted, mode);
        }
        commands = new int[meshes.Length * 4 + 128];
        Behaviors(false);
    }

    public void Play(string name)
    {
        var index = Array.IndexOf(Clips, name);
        if (index < 0) throw new InvalidDataException("Unknown motion: " + name);
        CurrentMotion = name;
        P2lNative.p2l_play(rig, index);
    }

    public void Expression(string? name) => P2lNative.p2l_expression(rig, name is null ? -1 : Array.IndexOf(Expressions, name));
    public void Behaviors(bool follow) => P2lNative.p2l_behaviors(rig, follow ? 7u : 3u);
    public void LookAt(float x, float y) => P2lNative.p2l_look_at(rig, Math.Clamp(x, -1, 1), Math.Clamp(y, -1, 1));
    public (float X, float Y) ToRig(float x, float y) => ((x - left) / scale, (y - top - lift) / scale);

    public void Render(LayeredSurface target, float delta, PetConfiguration config, bool dragging)
    {
        P2lNative.p2l_update(rig, Math.Clamp(delta, 0, .1f));
        scale = Math.Min(target.Width / CanvasWidth, target.Height / CanvasHeight);
        left = (target.Width - CanvasWidth * scale) / 2;
        top = (target.Height - CanvasHeight * scale) / 2;
        lift += ((dragging ? -7 : 0) - lift) * Math.Min(1, delta * 16);
        var canvas = target.Surface.Canvas;
        canvas.Clear(SKColors.Transparent);
        var shadowWidth = (float)(CanvasWidth * scale * config.ShadowWidth) * (dragging ? .8f : 1);
        var centerX = left + CanvasWidth * .49f * scale;
        var centerY = top + CanvasHeight * .925f * scale;
        using (var shadow = new SKPaint { Color = new SKColor(32, 26, 42, (byte)(config.ShadowOpacity * 255 * (dragging ? .45 : 1))), IsAntialias = true, MaskFilter = SKMaskFilter.CreateBlur(SKBlurStyle.Normal, (float)config.ShadowBlur / 2) })
            canvas.DrawOval(new SKRect(centerX - shadowWidth / 2, centerY - 6, centerX + shadowWidth / 2, centerY + 6), shadow);
        for (uint index = 0; index < meshes.Length; index++)
        {
            var mesh = meshes[index];
            Marshal.Copy(P2lNative.p2l_mesh_vertices(rig, index), mesh.Coordinates, 0, mesh.Coordinates.Length);
            for (var vertex = 0; vertex < mesh.Positions.Length; vertex++) mesh.Positions[vertex] = new SKPoint(left + mesh.Coordinates[vertex * 2] * scale, top + lift + mesh.Coordinates[vertex * 2 + 1] * scale);
        }
        var count = P2lNative.p2l_render_commands(rig, commands, (uint)commands.Length);
        for (var command = 0; command < count; command++)
        {
            var index = commands[command];
            if (index < 0) throw new InvalidDataException("This model requires isolated group compositing");
            var opacity = P2lNative.p2l_mesh_opacity(rig, (uint)index);
            if (opacity <= .001f) continue;
            var mesh = meshes[index];
            if (mesh.Masks.Length == 0) { Draw(canvas, (uint)index, opacity); continue; }
            if (maskSurface is null || maskSurface.Canvas.DeviceClipBounds.Width != target.Width || maskSurface.Canvas.DeviceClipBounds.Height != target.Height)
            {
                maskSurface?.Dispose();
                maskSurface = SKSurface.Create(new SKImageInfo(target.Width, target.Height, SKColorType.Bgra8888, SKAlphaType.Premul));
            }
            maskSurface.Canvas.Clear(SKColors.Transparent);
            foreach (var mask in mesh.Masks) Draw(maskSurface.Canvas, mask, 1);
            canvas.SaveLayer();
            Draw(canvas, (uint)index, opacity);
            using (var maskImage = maskSurface.Snapshot())
            using (var paint = new SKPaint { BlendMode = mesh.Inverted ? SKBlendMode.DstOut : SKBlendMode.DstIn }) canvas.DrawImage(maskImage, 0, 0, paint);
            canvas.Restore();
        }
    }

    private void Draw(SKCanvas canvas, uint index, float opacity)
    {
        var mesh = meshes[index];
        var multiply = new float[3]; var screen = new float[3];
        P2lNative.p2l_mesh_colors(rig, index, multiply, screen);
        var uvWidth = mesh.Uvs.Max(point => point.X) - mesh.Uvs.Min(point => point.X);
        var uvHeight = mesh.Uvs.Max(point => point.Y) - mesh.Uvs.Min(point => point.Y);
        var pixelWidth = mesh.Positions.Max(point => point.X) - mesh.Positions.Min(point => point.X);
        var pixelHeight = mesh.Positions.Max(point => point.Y) - mesh.Positions.Min(point => point.Y);
        var density = Math.Sqrt(Math.Max(1, uvWidth * uvHeight / Math.Max(.01f, pixelWidth * pixelHeight)));
        var lod = Math.Clamp(Math.Log2(density), 0, shaders[mesh.Texture].Length - 1);
        var level = (int)Math.Floor(lod);
        var mix = (int)Math.Round((lod - level) * 16);
        var shader = shaders[mesh.Texture][level];
        if (mix > 0 && level + 1 < shaders[mesh.Texture].Length)
        {
            var key = (mesh.Texture, level, mix);
            if (!sampledShaders.TryGetValue(key, out shader))
            {
                var weight = mix / 16f;
                using var lowFilter = SKColorFilter.CreateColorMatrix(new float[] { 1,0,0,0,0, 0,1,0,0,0, 0,0,1,0,0, 0,0,0,1-weight,0 });
                using var highFilter = SKColorFilter.CreateColorMatrix(new float[] { 1,0,0,0,0, 0,1,0,0,0, 0,0,1,0,0, 0,0,0,weight,0 });
                using var low = shaders[mesh.Texture][level].WithColorFilter(lowFilter);
                using var high = shaders[mesh.Texture][level + 1].WithColorFilter(highFilter);
                shader = SKShader.CreateBlend(SKBlendMode.Plus, low, high);
                sampledShaders.Add(key, shader);
            }
        }
        using var paint = new SKPaint { Shader = shader, Color = SKColors.White.WithAlpha((byte)Math.Clamp(opacity * 255, 0, 255)), BlendMode = mesh.Blend, IsAntialias = true };
        if (multiply.Any(value => value != 1) || screen.Any(value => value != 0))
            paint.ColorFilter = SKColorFilter.CreateColorMatrix(new[] { multiply[0] * (1 - screen[0]), 0, 0, 0, screen[0] * 255, 0, multiply[1] * (1 - screen[1]), 0, 0, screen[1] * 255, 0, 0, multiply[2] * (1 - screen[2]), 0, screen[2] * 255, 0, 0, 0, 1, 0 });
        using var vertices = SKVertices.CreateCopy(SKVertexMode.Triangles, mesh.Positions, mesh.Uvs, null, mesh.Indices);
        canvas.DrawVertices(vertices, SKBlendMode.Modulate, paint);
    }

    public void Dispose()
    {
        maskSurface?.Dispose();
        foreach (var shader in sampledShaders.Values) shader.Dispose();
        foreach (var chain in shaders) foreach (var shader in chain) shader.Dispose();
        foreach (var image in mipImages) image.Dispose();
        foreach (var texture in textures) texture.Dispose();
        P2lNative.p2l_rig_free(rig);
    }
}
