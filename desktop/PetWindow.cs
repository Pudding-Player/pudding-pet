using Microsoft.Web.WebView2.Core;
using Microsoft.Web.WebView2.WinForms;
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.IO;
using System.Linq;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Threading.Tasks;
using System.Windows.Forms;

namespace PuddingPet;

internal sealed class PetWindow : Form
{
    internal static readonly uint ShowMessage = NativeMethods.RegisterWindowMessage("PuddingPet.Show");
    private readonly ConfigurationStore store;
    private readonly string? verificationDirectory;
    private readonly PetRenderer renderer;
    private readonly PetInteractions interactions;
    private readonly System.Windows.Forms.Timer renderTimer = new() { Interval = 16 };
    private readonly Stopwatch clock = Stopwatch.StartNew();
    private LayeredSurface? surface;
    private CoreWebView2Environment? environment;
    private NotifyIcon? tray;
    private Form? settingsWindow;
    private WebView2? settingsBrowser;
    private Form? verificationBackdrop;
    private bool dragging, pressed, failing, fadeClosing;
    private NativeMethods.Point dragOrigin;
    private Point dragLocation;
    private string? pressedRegion;
    private int clickCount;
    private System.Windows.Forms.Timer? clickTimer;
    private double previousFrame;
    private double closeStarted;
    private long frames;
    public int ExitCode { get; private set; }

    public PetWindow(ConfigurationStore store, string? verificationDirectory)
    {
        this.store = store;
        this.verificationDirectory = verificationDirectory;
        Text = "Pudding Pet";
        FormBorderStyle = FormBorderStyle.None;
        ShowInTaskbar = false;
        StartPosition = FormStartPosition.Manual;
        AutoScaleMode = AutoScaleMode.None;
        renderer = new PetRenderer();
        interactions = new PetInteractions(renderer, store);
        ApplyConfiguration(true);
        using var stream = SiteAssets.Open("assets/avatar.png")!;
        using var bitmap = new Bitmap(stream);
        var iconHandle = bitmap.GetHicon();
        using var source = Icon.FromHandle(iconHandle);
        Icon = (Icon)source.Clone();
        NativeMethods.DestroyIcon(iconHandle);
        renderTimer.Tick += (_, _) => RenderFrame();
        MouseDown += (_, args) =>
        {
            if (args.Button != MouseButtons.Left) return;
            pressed = true;
            clickCount = args.Clicks;
            pressedRegion = interactions.Region(args.X, args.Y);
            NativeMethods.GetCursorPos(out dragOrigin);
            dragLocation = Location;
            Capture = true;
        };
        MouseMove += (_, _) =>
        {
            if (!pressed) return;
            NativeMethods.GetCursorPos(out var point);
            if (!dragging && Math.Abs(point.X - dragOrigin.X) + Math.Abs(point.Y - dragOrigin.Y) > 5)
            {
                dragging = true;
                CancelPendingClick();
                interactions.Trigger("dragStart", pressedRegion);
            }
            if (dragging) Location = new Point(dragLocation.X + point.X - dragOrigin.X, dragLocation.Y + point.Y - dragOrigin.Y);
        };
        MouseUp += (_, args) =>
        {
            if (args.Button == MouseButtons.Right) { ShowMenu(); return; }
            if (args.Button != MouseButtons.Left || !pressed) return;
            pressed = false;
            Capture = false;
            if (dragging)
            {
                dragging = false;
                interactions.Trigger("dragEnd", pressedRegion);
                ConstrainPosition(store.Current.Snap);
                SaveConfiguration(store.Current);
            }
            else
            {
                CancelPendingClick();
                if (clickCount >= 2) interactions.Trigger("doubleClick", pressedRegion);
                else
                {
                    var region = pressedRegion;
                    clickTimer = new System.Windows.Forms.Timer { Interval = 220 };
                    clickTimer.Tick += (_, _) => { CancelPendingClick(); interactions.Trigger("click", region); };
                    clickTimer.Start();
                }
            }
        };
    }

    private void CancelPendingClick()
    {
        var timer = clickTimer;
        clickTimer = null;
        timer?.Stop();
        timer?.Dispose();
    }

    protected override bool ShowWithoutActivation => true;
    protected override CreateParams CreateParams
    {
        get { var value = base.CreateParams; value.ExStyle |= 0x00080000 | 0x80 | 0x08000000; return value; }
    }
    protected override void OnPaintBackground(PaintEventArgs args) { }

    protected override void OnShown(EventArgs args)
    {
        base.OnShown(args);
        try
        {
            NativeMethods.RegisterHotKey(Handle, 1, 0x4003, 0x50);
            ApplyWindowStyle();
            tray = new NotifyIcon { Text = "Pudding Pet", Icon = Icon, Visible = true, ContextMenuStrip = CreateMenu() };
            tray.DoubleClick += (_, _) => SaveConfiguration(store.Current with { ClickThrough = false });
            RenderFrame();
            renderTimer.Start();
            if (verificationDirectory is not null) _ = VerifyNative();
        }
        catch (Exception exception) { Fail(exception); }
    }

    private void RenderFrame()
    {
        try
        {
            var now = clock.Elapsed.TotalSeconds;
            if (fadeClosing && now - closeStarted >= .19) { Close(); return; }
            var delta = (float)Math.Clamp(now - previousFrame, .001, .1);
            previousFrame = now;
            if (surface is null || surface.Width != ClientSize.Width || surface.Height != ClientSize.Height)
            {
                surface?.Dispose();
                surface = new LayeredSurface(ClientSize.Width, ClientSize.Height);
            }
            interactions.Update();
            if (store.Current.Follow)
            {
                var cursor = PointToClient(Cursor.Position);
                var point = renderer.ToRig(cursor.X, cursor.Y);
                renderer.LookAt(point.X / renderer.CanvasWidth * 2 - 1, 1 - point.Y / renderer.CanvasHeight * 2);
            }
            renderer.Render(surface, delta, store.Current, dragging);
            var opacity = fadeClosing ? 1 - (now - closeStarted) / .19 : Math.Min(1, now / .18);
            surface.Present(Handle, Left, Top, (byte)Math.Clamp(opacity * 255, 0, 255));
            frames++;
        }
        catch (Exception exception) { Fail(exception); }
    }

    protected override void OnFormClosing(FormClosingEventArgs args)
    {
        if (!failing && !fadeClosing) { args.Cancel = true; fadeClosing = true; closeStarted = clock.Elapsed.TotalSeconds; }
        base.OnFormClosing(args);
    }

    protected override void OnFormClosed(FormClosedEventArgs args)
    {
        renderTimer.Stop(); renderTimer.Dispose(); CancelPendingClick();
        NativeMethods.UnregisterHotKey(Handle, 1);
        settingsWindow?.Close();
        Owner = null; verificationBackdrop?.Close();
        if (tray is not null) { var icon = tray.Icon; tray.Visible = false; tray.Dispose(); icon?.Dispose(); }
        surface?.Dispose(); renderer.Dispose();
        base.OnFormClosed(args);
    }

    private void SaveConfiguration(PetConfiguration value)
    {
        var config = value.Normalize();
        ApplyConfiguration(false, config);
        store.Save(config with { Left = Left, Top = Top });
        interactions.Reload();
        ApplyWindowStyle();
        if (settingsBrowser is { IsDisposed: false, CoreWebView2: not null })
            settingsBrowser.CoreWebView2.PostWebMessageAsJson(JsonSerializer.Serialize(new { type = "config-changed", config = store.Current, plugins = store.ReadPlugins() }, ConfigurationStore.Json));
    }

    private void ApplyConfiguration(bool initial, PetConfiguration? value = null)
    {
        var config = value ?? store.Current;
        var anchorX = Left + ClientSize.Width * .5; var anchorY = Top + ClientSize.Height * .925;
        var factor = DeviceDpi / 96.0 * config.Scale / 100;
        ClientSize = new Size((int)Math.Round(360 * factor), (int)Math.Round(540 * factor));
        TopMost = config.Topmost;
        if (initial)
        {
            var area = Screen.PrimaryScreen!.WorkingArea;
            Location = new Point((int)(config.Left ?? area.Right - Width - 32), (int)(config.Top ?? area.Bottom - Height));
        }
        else Location = new Point((int)Math.Round(anchorX - ClientSize.Width * .5), (int)Math.Round(anchorY - ClientSize.Height * .925));
        ConstrainPosition(false);
    }

    private void ApplyWindowStyle()
    {
        var style = NativeMethods.GetWindowLongPtr(Handle, NativeMethods.GwlExStyle).ToInt64();
        style = store.Current.ClickThrough ? style | NativeMethods.WsExTransparent : style & ~NativeMethods.WsExTransparent;
        NativeMethods.SetWindowLongPtr(Handle, NativeMethods.GwlExStyle, new IntPtr(style));
    }

    private void ConstrainPosition(bool snap)
    {
        var area = Screen.FromHandle(Handle).WorkingArea;
        Left = Math.Clamp(Left, area.Left, Math.Max(area.Left, area.Right - Width));
        Top = Math.Clamp(Top, area.Top, Math.Max(area.Top, area.Bottom - Height));
        if (!snap) return;
        if (Math.Abs(Left - area.Left) < 20) Left = area.Left;
        if (Math.Abs(Right - area.Right) < 20) Left = area.Right - Width;
        if (Math.Abs(Bottom - area.Bottom) < 20) Top = area.Bottom - Height;
    }

    protected override void WndProc(ref Message message)
    {
        if ((uint)message.Msg == ShowMessage || message.Msg == NativeMethods.WmHotkey)
        { SaveConfiguration(store.Current with { ClickThrough = false }); Show(); message.Result = IntPtr.Zero; return; }
        if (message.Msg == 0x21) { message.Result = new IntPtr(3); return; }
        if (message.Msg == NativeMethods.WmNcHitTest && !dragging && surface is not null)
        {
            var point = PointToClient(new Point((short)(message.LParam.ToInt64() & 0xffff), (short)((message.LParam.ToInt64() >> 16) & 0xffff)));
            message.Result = new IntPtr(!store.Current.ClickThrough && surface.AlphaAt(point.X, point.Y) > 64 ? 1 : -1);
            return;
        }
        base.WndProc(ref message);
    }

    private ContextMenuStrip CreateMenu()
    {
        var menu = new ContextMenuStrip { Font = new Font("Microsoft YaHei UI", 11) };
        menu.Items.Add("挥手", null, (_, _) => interactions.Trigger("click", "body"));
        menu.Items.Add("桌宠设置", null, async (_, _) => await OpenSettings());
        menu.Items.Add("恢复鼠标操作", null, (_, _) => SaveConfiguration(store.Current with { ClickThrough = false }));
        menu.Items.Add("回到屏幕边缘", null, (_, _) =>
        {
            var area = Screen.PrimaryScreen!.WorkingArea;
            Location = new Point(area.Right - Width - 32, area.Bottom - Height); SaveConfiguration(store.Current);
        });
        menu.Items.Add(new ToolStripSeparator()); menu.Items.Add("退出", null, (_, _) => Close());
        return menu;
    }

    private void ShowMenu() { var menu = CreateMenu(); menu.Closed += (_, _) => menu.Dispose(); menu.Show(Cursor.Position); }

    private async Task OpenSettings()
    {
        if (settingsWindow is not null) { settingsWindow.Activate(); return; }
        environment ??= await CoreWebView2Environment.CreateAsync(null, Path.Combine(store.DirectoryPath, "browser"), new CoreWebView2EnvironmentOptions("--disable-crash-reporter --no-first-run"));
        var view = new WebView2 { Dock = DockStyle.Fill, DefaultBackgroundColor = Color.FromArgb(255, 252, 247) };
        var window = new Form { Text = "Pudding Pet 设置", ClientSize = new Size(440, 700), MinimumSize = new Size(400, 480), Icon = Icon, StartPosition = FormStartPosition.CenterScreen };
        window.Controls.Add(view); settingsWindow = window; settingsBrowser = view;
        window.FormClosed += (_, _) => { settingsWindow = null; settingsBrowser = null; view.Dispose(); };
        window.Show(this); await view.EnsureCoreWebView2Async(environment);
        BrowserContent.Configure(view.CoreWebView2, environment, verificationDirectory is not null);
        view.CoreWebView2.WebMessageReceived += async (_, args) =>
        {
            if (!args.Source.StartsWith(BrowserContent.Origin, StringComparison.Ordinal)) return;
            var message = JsonNode.Parse(args.WebMessageAsJson)!.AsObject(); var id = message["id"]?.GetValue<string>();
            try
            {
                object? result = null;
                switch (message["type"]?.GetValue<string>())
                {
                    case "get-config": result = new { config = store.Current, plugins = store.ReadPlugins() }; break;
                    case "save-config": SaveConfiguration(message["config"]!.Deserialize<PetConfiguration>(ConfigurationStore.Json)!); result = new { config = store.Current }; break;
                    case "import-plugin":
                        store.ImportPlugin(message["plugin"]!.AsObject());
                        var enabled = new Dictionary<string, bool>(store.Current.Plugins) { [message["plugin"]!["id"]!.GetValue<string>()] = true };
                        SaveConfiguration(store.Current with { Plugins = enabled }); result = new { config = store.Current, plugins = store.ReadPlugins() }; break;
                    case "close-settings": BeginInvoke(new Action(() => settingsWindow?.Close())); break;
                    default: throw new InvalidDataException("不支持的设置操作。");
                }
                if (id is not null) view.CoreWebView2.PostWebMessageAsJson(JsonSerializer.Serialize(new { type = "response", id, ok = true, data = result }, ConfigurationStore.Json));
            }
            catch (Exception exception)
            {
                if (id is not null) view.CoreWebView2.PostWebMessageAsJson(JsonSerializer.Serialize(new { type = "response", id, ok = false, error = exception.Message }, ConfigurationStore.Json));
            }
            await Task.CompletedTask;
        };
        view.CoreWebView2.Navigate(BrowserContent.Origin + "settings.html");
    }

    private async Task VerifyNative()
    {
        try
        {
            Directory.CreateDirectory(verificationDirectory!);
            await Task.Delay(300); var start = frames; var watch = Stopwatch.StartNew(); await Task.Delay(1000);
            var fps = (frames - start) / watch.Elapsed.TotalSeconds;
            surface!.Save(Path.Combine(verificationDirectory!, "native-pet.png"));
            verificationBackdrop = new Form { FormBorderStyle = FormBorderStyle.None, ShowInTaskbar = false, StartPosition = FormStartPosition.Manual,
                Bounds = new Rectangle(Left - 20, Top - 20, Width + 40, Height + 40), TopMost = true, BackColor = Color.FromArgb(235, 232, 226) };
            verificationBackdrop.Show();
            NativeMethods.SetWindowPos(Handle, new IntPtr(-1), 0, 0, 0, 0, 0x53);
            await Task.Delay(150);
            var desktopHasCharacter = false;
            using (var bitmap = new Bitmap(Width, Height))
            {
                using var graphics = Graphics.FromImage(bitmap); var destination = graphics.GetHdc(); var screen = NativeMethods.GetDC(IntPtr.Zero);
                try { var origin = PointToScreen(Point.Empty); NativeMethods.BitBlt(destination, 0, 0, Width, Height, screen, origin.X, origin.Y, 0x40CC0020); }
                finally { NativeMethods.ReleaseDC(IntPtr.Zero, screen); graphics.ReleaseHdc(destination); }
                var painted = 0;
                for (var y = 0; y < Height; y += 4) for (var x = 0; x < Width; x += 4)
                { var color = bitmap.GetPixel(x, y); if (Math.Abs(color.R - 235) + Math.Abs(color.G - 232) + Math.Abs(color.B - 226) > 50) painted++; }
                desktopHasCharacter = painted > 1000;
                bitmap.Save(Path.Combine(verificationDirectory!, "native-desktop.png"));
            }
            verificationBackdrop.BackColor = Color.FromArgb(43, 58, 76);
            verificationBackdrop.Refresh(); await Task.Delay(150);
            var perPixelTransparencyVerified = true;
            using (var bitmap = new Bitmap(Width, Height))
            {
                using var graphics = Graphics.FromImage(bitmap); var destination = graphics.GetHdc(); var screen = NativeMethods.GetDC(IntPtr.Zero);
                try { var origin = PointToScreen(Point.Empty); NativeMethods.BitBlt(destination, 0, 0, Width, Height, screen, origin.X, origin.Y, 0x40CC0020); }
                finally { NativeMethods.ReleaseDC(IntPtr.Zero, screen); graphics.ReleaseHdc(destination); }
                foreach (var corner in new[] { new Point(4,4),new Point(Width-5,4),new Point(4,Height-5),new Point(Width-5,Height-5) })
                {
                    var color = bitmap.GetPixel(corner.X,corner.Y);
                    perPixelTransparencyVerified &= surface!.AlphaAt(corner.X,corner.Y)==0 && Math.Abs(color.R-43)+Math.Abs(color.G-58)+Math.Abs(color.B-76)<10;
                }
                bitmap.Save(Path.Combine(verificationDirectory!, "native-transparency.png"));
            }
            var point = new Point(ClientSize.Width / 2, ClientSize.Height / 2);
            var packed = new IntPtr((point.Y << 16) | (point.X & 0xffff));
            NativeMethods.SendMessage(Handle, 0x201, new IntPtr(1), packed);
            NativeMethods.SendMessage(Handle, 0x202, IntPtr.Zero, packed);
            await Task.Delay(300);
            var clicked = renderer.CurrentMotion == "Greeting";
            var config = store.Current; SaveConfiguration(config with { Scale = 105, ShadowOpacity = .3 });
            store.ImportPlugin(JsonNode.Parse("{\"schemaVersion\":1,\"id\":\"demo.verify\",\"name\":\"验证互动\",\"rules\":[{\"event\":\"doubleClick\",\"motion\":\"Bow\",\"seconds\":3.2}]}")!.AsObject());
            interactions.Reload(); var pluginImport = interactions.Trigger("doubleClick", "body") && renderer.CurrentMotion == "Bow";
            SaveConfiguration(store.Current with { ClickThrough = true });
            var transparentInput = (NativeMethods.GetWindowLongPtr(Handle, NativeMethods.GwlExStyle).ToInt64() & NativeMethods.WsExTransparent) != 0;
            NativeMethods.SendMessage(Handle, NativeMethods.WmHotkey, new IntPtr(1), IntPtr.Zero); SaveConfiguration(config);
            await OpenSettings();
            for (var attempt = 0; attempt < 80; attempt++) { if (await settingsBrowser!.CoreWebView2.ExecuteScriptAsync("Boolean(window.__petSettings)") == "true") break; await Task.Delay(100); }
            using (var output = File.Create(Path.Combine(verificationDirectory!, "native-settings.png"))) await settingsBrowser!.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png, output);
            await settingsBrowser!.CoreWebView2.ExecuteScriptAsync("document.querySelector('.settings-content').scrollTop=document.querySelector('.settings-content').scrollHeight"); await Task.Delay(150);
            using (var output = File.Create(Path.Combine(verificationDirectory!, "native-settings-bottom.png"))) await settingsBrowser!.CoreWebView2.CapturePreviewAsync(CoreWebView2CapturePreviewImageFormat.Png, output);
            await settingsBrowser!.CoreWebView2.ExecuteScriptAsync("document.getElementById('closeSettings').click()");
            for (var attempt = 0; attempt < 80 && settingsWindow is not null; attempt++) await Task.Delay(50);
            var saved = JsonSerializer.Deserialize<PetConfiguration>(File.ReadAllText(Path.Combine(store.DirectoryPath, "config.json")), ConfigurationStore.Json)!;
            var success = fps >= 25 && desktopHasCharacter && perPixelTransparencyVerified && clicked && pluginImport && transparentInput && saved.Scale == config.Scale && settingsWindow is null;
            File.WriteAllText(Path.Combine(verificationDirectory!, "native-review.json"), JsonSerializer.Serialize(new { success, processId = Environment.ProcessId, backend = "Win32 per-pixel alpha / native P2L / Skia", renderFps = fps, desktopHasCharacter, perPixelTransparencyVerified, meshes = renderer.MeshCount, clicked, pluginImport, transparentInput, configurationReadBack = saved.Scale == config.Scale, settingsClosedThroughBridge = settingsWindow is null }, ConfigurationStore.Json));
            ExitCode = success ? 0 : 1; Close();
        }
        catch (Exception exception) { Fail(exception); }
    }

    internal void Fail(Exception exception)
    {
        if (failing) return; failing = true; ExitCode = 1;
        if (verificationDirectory is not null)
        { Directory.CreateDirectory(verificationDirectory); File.WriteAllText(Path.Combine(verificationDirectory, "native-review.json"), JsonSerializer.Serialize(new { success = false, error = exception.ToString() })); }
        else MessageBox.Show("桌宠未能打开。\n" + exception.Message, "Pudding Pet", MessageBoxButtons.OK, MessageBoxIcon.Error);
        Close();
    }
}
