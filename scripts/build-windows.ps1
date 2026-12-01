param([switch]$BuildOnly,[switch]$Desktop)
$ErrorActionPreference = 'Stop'
function Get-ArtifactHash([string]$Path) {
    $stream = [IO.File]::OpenRead($Path)
    $algorithm = [Security.Cryptography.SHA256]::Create()
    try { return [BitConverter]::ToString($algorithm.ComputeHash($stream)).Replace('-','').ToLowerInvariant() }
    finally { $algorithm.Dispose(); $stream.Dispose() }
}
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$publish = Join-Path $root 'target/desktop/publish'
$temporary = Join-Path $root 'target/tmp'
Write-Output "Build resources: $publish and $temporary; retain shared dependency caches, remove task staging after delivery."
if (Test-Path -LiteralPath $publish) {
    if ([IO.Path]::GetFullPath($publish) -ne (Join-Path $root 'target\desktop\publish')) { throw 'Invalid publish directory' }
    if (Test-Path -LiteralPath 'E:\tools\Remove-Directory.ps1') {
        & E:\tools\Remove-Directory.ps1 -Path $publish -Json
        if ($LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath $publish)) { throw 'Publish cleanup refused or failed' }
    } elseif ($env:GITHUB_ACTIONS -eq 'true' -and [IO.Path]::GetFullPath($env:GITHUB_WORKSPACE) -eq $root) {
        if ((Get-Item -LiteralPath $publish).Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Linked publish directory refused' }
        [IO.Directory]::Delete($publish, $true)
    } else {
        throw "Remove the previous publish staging directory through the local cleanup channel: $publish"
    }
}
New-Item -ItemType Directory -Path $publish,$temporary -Force | Out-Null
$env:TEMP = $temporary
$env:TMP = $temporary
$env:TMPDIR = $temporary
$env:NODE_COMPILE_CACHE = Join-Path $temporary 'node-compile-cache'
$env:NUGET_HTTP_CACHE_PATH = Join-Path $temporary 'nuget-http'
$env:DOTNET_CLI_TELEMETRY_OPTOUT = '1'
$env:DOTNET_NOLOGO = '1'
# A shared NuGet cache can hold targeting packs absent from a minimal SDK install.
# Include their real pruning metadata instead of disabling SDK validation.
$dotnetRoot = Split-Path (Get-Command dotnet).Source
$packageLocation = (& dotnet nuget locals global-packages --list) -replace '^[^:]+:\s*',''
if (Test-Path -LiteralPath $packageLocation.Trim()) {
    $env:PrunePackageTargetingPackRoots = "$(Join-Path $dotnetRoot 'packs');$($packageLocation.Trim())"
}
Push-Location $root
try {
    & pnpm run build
    if ($LASTEXITCODE -ne 0) { throw 'Web build failed' }
    $project = Join-Path $root 'desktop/PuddingPet.csproj'
    & dotnet restore $project --ignore-failed-sources
    if ($LASTEXITCODE -ne 0) { throw 'Desktop restore failed' }
    & dotnet publish $project --no-restore -c Release -o $publish
    if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed' }
    if ($BuildOnly) { return }
    $version = (Get-Content (Join-Path $root 'package.json') -Raw | ConvertFrom-Json).version
    $projectVersion = ([xml](Get-Content $project -Raw)).Project.PropertyGroup.Version
    if ($version -ne $projectVersion) { throw 'Package and desktop versions differ' }
    $distribution = Join-Path $root 'dist'
    New-Item -ItemType Directory -Path $distribution -Force | Out-Null
    if ($Desktop) {
        $destination = Join-Path $distribution 'PuddingPet'
        $inventoryPath = Join-Path $distribution "PuddingPet-$version-release.json"
        if (Test-Path -LiteralPath $destination) {
            $previousPath = $inventoryPath
            if (-not (Test-Path -LiteralPath $previousPath)) {
                $candidates = @(Get-ChildItem -LiteralPath $distribution -Filter 'PuddingPet-*-release.json' -File | Where-Object {
                    $entry = Get-Content -LiteralPath $_.FullName -Raw | ConvertFrom-Json
                    $entry.format -eq 'directory' -and $entry.folder -eq 'PuddingPet'
                })
                if ($candidates.Count -ne 1) { throw 'Existing desktop output has no unique verified inventory' }
                $previousPath = $candidates[0].FullName
            }
            $previous = Get-Content -LiteralPath $previousPath -Raw | ConvertFrom-Json
            $actual = @(Get-ChildItem -LiteralPath $destination -File -Recurse)
            if ($previous.format -ne 'directory' -or $actual.Count -ne $previous.files.Count) { throw 'Desktop output contains unknown files' }
            foreach ($item in $previous.files) {
                $path = [IO.Path]::GetFullPath((Join-Path $destination $item.file))
                if (-not $path.StartsWith("$destination\") -or (Get-ArtifactHash $path) -ne $item.sha256) { throw "Modified desktop output: $path" }
            }
            if (-not (Test-Path -LiteralPath 'E:\tools\Remove-Directory.ps1')) { throw "Use the local cleanup channel for $destination" }
            & E:\tools\Remove-Directory.ps1 -Path $destination -Json
            if ($LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath $destination)) { throw 'Desktop output cleanup failed' }
            if ($previousPath -ne $inventoryPath) {
                & E:\tools\Remove-Directory.ps1 -Path $previousPath -Json
                if ($LASTEXITCODE -ne 0 -or (Test-Path -LiteralPath $previousPath)) { throw 'Previous desktop inventory cleanup failed' }
            }
        }
        Write-Output "Final desktop output: $destination; retain after delivery. Moving verified publish staging within the repository."
        if ([IO.Path]::GetFullPath($destination) -ne (Join-Path $root 'dist\PuddingPet') -or [IO.Path]::GetFullPath($publish) -ne (Join-Path $root 'target\desktop\publish')) { throw 'Desktop output scope mismatch' }
        Move-Item -LiteralPath $publish -Destination $destination
        $files = @(Get-ChildItem -LiteralPath $destination -File -Recurse | ForEach-Object {
            [ordered]@{file=$_.FullName.Substring($destination.Length+1).Replace('\','/');bytes=$_.Length;sha256=(Get-ArtifactHash $_.FullName)}
        })
        [ordered]@{product='Pudding Pet';version=$version;format='directory';folder='PuddingPet';executable='PuddingPet.exe';files=$files} | ConvertTo-Json -Depth 5 | Set-Content -LiteralPath $inventoryPath -Encoding UTF8
        Write-Output "Ready: $(Join-Path $destination 'PuddingPet.exe')"
        return
    }
    $archive = Join-Path $distribution "PuddingPet-$version-windows-x64.zip"
    Compress-Archive -Path (Join-Path $publish '*') -DestinationPath $archive -CompressionLevel Optimal -Force
    $hash = (Get-ArtifactHash $archive)
    [IO.File]::WriteAllText("$archive.sha256", "$hash  $([IO.Path]::GetFileName($archive))`n", [Text.Encoding]::ASCII)
    $manifest = [ordered]@{
        product = 'Pudding Pet'
        version = $version
        platform = 'windows-x64'
        file = [IO.Path]::GetFileName($archive)
        bytes = (Get-Item -LiteralPath $archive).Length
        sha256 = $hash
        executable = 'PuddingPet.exe'
        selfContained = $true
        sourceCommit = (& git rev-parse HEAD)
        modelSha256 = (Get-ArtifactHash (Join-Path $root 'assets/models/sandrone/avatar.p2lrt'))
    }
    $manifest | ConvertTo-Json | Set-Content (Join-Path $distribution "PuddingPet-$version-release.json") -Encoding UTF8
    Write-Output "Packaged $archive"
} finally {
    Pop-Location
}
