using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Linq;
using System.Text.Json.Nodes;

namespace PuddingPet;

internal sealed class PetInteractions
{
    private readonly PetRenderer renderer;
    private readonly ConfigurationStore store;
    private readonly JsonObject manifest;
    private readonly JsonObject[] bundled;
    private List<JsonObject> plugins;
    private readonly Stopwatch clock = Stopwatch.StartNew();
    private double lastInput;
    private double activeUntil;
    private readonly string idleMotion;

    public PetInteractions(PetRenderer renderer, ConfigurationStore store)
    {
        this.renderer = renderer;
        this.store = store;
        manifest = JsonNode.Parse(SiteAssets.Read("assets/pet.json"))!.AsObject();
        idleMotion = manifest["idleMotion"]!.GetValue<string>();
        bundled = new[] { "plugins/interactions.json", "plugins/idle.json" }.Select(path => JsonNode.Parse(SiteAssets.Read(path))!.AsObject()).ToArray();
        plugins = new List<JsonObject>();
        Reload();
        renderer.Play(idleMotion);
    }

    public void Reload()
    {
        plugins = bundled.Concat(store.ReadPlugins()).ToList();
        renderer.Behaviors(store.Current.Follow);
        if (!store.Current.Follow) renderer.LookAt(0, 0);
    }

    public string? Region(float x, float y)
    {
        var point = renderer.ToRig(x, y);
        foreach (var region in manifest["regions"]!.AsArray())
        {
            var rect = region!["rect"]!.AsArray().Select(value => value!.GetValue<float>()).ToArray();
            if (point.X / renderer.CanvasWidth >= rect[0] && point.Y / renderer.CanvasHeight >= rect[1] && point.X / renderer.CanvasWidth <= rect[2] && point.Y / renderer.CanvasHeight <= rect[3]) return region["id"]!.GetValue<string>();
        }
        return null;
    }

    public bool Trigger(string name, string? region)
    {
        if (name != "idle") lastInput = clock.Elapsed.TotalSeconds;
        foreach (var plugin in plugins.AsEnumerable().Reverse())
        {
            var id = plugin["id"]!.GetValue<string>();
            if (store.Current.Plugins.TryGetValue(id, out var enabled) && !enabled) continue;
            foreach (var rule in plugin["rules"]!.AsArray())
            {
                if (rule!["event"]!.GetValue<string>() != name || rule["region"] is { } required && required.GetValue<string>() != region) continue;
                var motion = rule["motion"]?.GetValue<string>();
                if (rule["motions"] is JsonArray choices && choices.Count > 0) motion = choices[Random.Shared.Next(choices.Count)]!.GetValue<string>();
                if (motion is not null) renderer.Play(motion);
                renderer.Expression(rule["expression"]?.GetValue<string>());
                activeUntil = clock.Elapsed.TotalSeconds + Math.Clamp(rule["seconds"]?.GetValue<double>() ?? 3.2, .5, 15);
                return true;
            }
        }
        return false;
    }

    public void Update()
    {
        var now = clock.Elapsed.TotalSeconds;
        if (activeUntil > 0 && now >= activeUntil)
        {
            activeUntil = 0;
            renderer.Play(idleMotion);
            renderer.Expression(null);
        }
        if (activeUntil == 0 && now - lastInput >= store.Current.IdleSeconds)
        {
            lastInput = now;
            Trigger("idle", null);
        }
    }
}
