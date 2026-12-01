using Microsoft.Web.WebView2.Core;
using System;
using System.IO;

namespace PuddingPet;

internal static class BrowserContent
{
    internal const string Origin = "https://pudding-pet.local/";

    internal static void Configure(CoreWebView2 core, CoreWebView2Environment environment, bool diagnostics)
    {
        core.Settings.AreDefaultContextMenusEnabled = false;
        core.Settings.IsStatusBarEnabled = false;
        core.Settings.AreDevToolsEnabled = diagnostics;
        core.Settings.IsZoomControlEnabled = false;
        core.AddWebResourceRequestedFilter("*", CoreWebView2WebResourceContext.All);
        core.WebResourceRequested += (_, args) =>
        {
            var uri = new Uri(args.Request.Uri);
            if (uri.Scheme is "data" or "blob") return;
            if (!args.Request.Uri.StartsWith(Origin, StringComparison.Ordinal))
            {
                args.Response = environment.CreateWebResourceResponse(Stream.Null, 403, "Forbidden", "");
                return;
            }
            var asset = Uri.UnescapeDataString(uri.AbsolutePath).TrimStart('/');
            if (asset.Length == 0) asset = "index.html";
            var stream = SiteAssets.Open(asset);
            var mime = Path.GetExtension(asset) switch
            {
                ".html" => "text/html; charset=utf-8",
                ".js" => "text/javascript; charset=utf-8",
                ".css" => "text/css; charset=utf-8",
                ".json" => "application/json; charset=utf-8",
                ".wasm" => "application/wasm",
                ".png" => "image/png",
                _ => "application/octet-stream",
            };
            args.Response = environment.CreateWebResourceResponse(stream ?? Stream.Null,
                stream is null ? 404 : 200, stream is null ? "Not Found" : "OK", "Content-Type: " + mime + "\r\nCache-Control: no-store");
        };
        core.NavigationStarting += (_, args) => args.Cancel = !args.Uri.StartsWith(Origin, StringComparison.Ordinal);
        core.NewWindowRequested += (_, args) => args.Handled = true;
    }
}
