using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Nodes;
using System.Text.RegularExpressions;

namespace PuddingPet;

internal sealed record PetConfiguration
{
    public double Scale { get; init; } = 100;
    public bool Topmost { get; init; } = true;
    public bool ClickThrough { get; init; }
    public bool Snap { get; init; } = true;
    public bool Follow { get; init; }
    public double ShadowOpacity { get; init; } = .22;
    public double ShadowWidth { get; init; } = .24;
    public double ShadowBlur { get; init; } = 10;
    public double IdleSeconds { get; init; } = 35;
    public double? Left { get; init; }
    public double? Top { get; init; }
    public Dictionary<string, bool> Plugins { get; init; } = new();

    public PetConfiguration Normalize() => this with
    {
        Scale = Clamp(Scale, 60, 160, 100),
        ShadowOpacity = Clamp(ShadowOpacity, 0, .5, .22),
        ShadowWidth = Clamp(ShadowWidth, .12, .5, .24),
        ShadowBlur = Clamp(ShadowBlur, 2, 24, 10),
        IdleSeconds = Clamp(IdleSeconds, 15, 120, 35),
        Left = Left is { } x && double.IsFinite(x) ? x : null,
        Top = Top is { } y && double.IsFinite(y) ? y : null,
        Plugins = Plugins.Where(item => Regex.IsMatch(item.Key, "^[a-z0-9][a-z0-9.-]{0,63}$"))
            .ToDictionary(item => item.Key, item => item.Value),
    };

    private static double Clamp(double value, double min, double max, double fallback) =>
        double.IsFinite(value) ? Math.Clamp(value, min, max) : fallback;
}

internal sealed class ConfigurationStore
{
    internal static readonly JsonSerializerOptions Json = new()
    {
        PropertyNamingPolicy = JsonNamingPolicy.CamelCase,
        PropertyNameCaseInsensitive = true,
        WriteIndented = true,
    };
    public string DirectoryPath { get; }
    public PetConfiguration Current { get; private set; }

    public ConfigurationStore(string directory)
    {
        DirectoryPath = Path.GetFullPath(directory);
        Directory.CreateDirectory(DirectoryPath);
        var manifest = JsonNode.Parse(SiteAssets.Read("assets/pet.json"))!;
        Current = manifest["defaults"]!.Deserialize<PetConfiguration>(Json)!.Normalize();
        var path = Path.Combine(DirectoryPath, "config.json");
        if (File.Exists(path)) Current = JsonSerializer.Deserialize<PetConfiguration>(File.ReadAllText(path), Json)!.Normalize();
    }

    public void Save(PetConfiguration value)
    {
        var normalized = value.Normalize();
        var path = Path.Combine(DirectoryPath, "config.json");
        File.WriteAllText(path, JsonSerializer.Serialize(normalized, Json));
        Current = normalized;
    }

    public List<JsonObject> ReadPlugins()
    {
        var directory = Path.Combine(DirectoryPath, "plugins");
        if (!Directory.Exists(directory)) return new();
        var result = new List<JsonObject>();
        foreach (var file in Directory.EnumerateFiles(directory, "*.json").Take(64))
        {
            if (new FileInfo(file).Length > 262144) continue;
            try { result.Add(ValidatePlugin(JsonNode.Parse(File.ReadAllText(file))!.AsObject())); }
            catch (JsonException) { }
            catch (InvalidDataException) { }
        }
        return result;
    }

    public void ImportPlugin(JsonObject value)
    {
        var plugin = ValidatePlugin(value);
        var directory = Path.Combine(DirectoryPath, "plugins");
        Directory.CreateDirectory(directory);
        File.WriteAllText(Path.Combine(directory, plugin["id"]!.GetValue<string>() + ".json"), plugin.ToJsonString(Json));
    }

    private static JsonObject ValidatePlugin(JsonObject plugin)
    {
        var id = plugin["id"]?.GetValue<string>() ?? "";
        if (!Regex.IsMatch(id, "^[a-z0-9][a-z0-9.-]{0,63}$") || id.StartsWith("pudding.") ||
            plugin["schemaVersion"]?.GetValue<int>() != 1 ||
            string.IsNullOrWhiteSpace(plugin["name"]?.GetValue<string>()) ||
            plugin["rules"] is not JsonArray rules || rules.Count > 64)
            throw new InvalidDataException("插件配置无效，请检查标识、名称和规则。");
        var events = new HashSet<string> { "click", "doubleClick", "idle", "dragStart", "dragEnd" };
        var motions = new HashSet<string> { "PetIdle", "Greeting", "Curious", "Cheer", "Bow", "Doze" };
        foreach (var rule in rules)
        {
            if (rule is null || !events.Contains(rule["event"]?.GetValue<string>() ?? ""))
                throw new InvalidDataException("插件包含未知事件。");
            if (rule["motion"] is { } motion && !motions.Contains(motion.GetValue<string>()))
                throw new InvalidDataException("插件包含未知动作。");
            if (rule["motions"] is JsonArray candidates && candidates.Any(item => !motions.Contains(item!.GetValue<string>())))
                throw new InvalidDataException("插件包含未知动作。");
        }
        return plugin;
    }
}

internal static class SiteAssets
{
    private static readonly Assembly ExecutingAssembly = Assembly.GetExecutingAssembly();
    private static readonly Dictionary<string, string> Resources = ExecutingAssembly.GetManifestResourceNames()
        .Where(name => name.StartsWith("site/", StringComparison.Ordinal))
        .ToDictionary(name => name[5..].Replace('\\', '/'), name => name, StringComparer.Ordinal);

    public static Stream? Open(string path) => Resources.TryGetValue(path, out var resource)
        ? ExecutingAssembly.GetManifestResourceStream(resource) : null;

    public static string Read(string path)
    {
        using var stream = Open(path) ?? throw new FileNotFoundException("Missing packaged site asset", path);
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd();
    }
}
