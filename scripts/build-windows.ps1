param([switch]$BuildOnly)
$ErrorActionPreference = 'Stop'
$root = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..'))
$temporary = Join-Path $root 'target/tmp'
Write-Output "Build resources: $temporary and target/release; reuse shared Cargo intermediates. Final output is a single EXE."
New-Item -ItemType Directory -Path $temporary -Force | Out-Null
$env:TEMP = $temporary
$env:TMP = $temporary
$env:TMPDIR = $temporary
function Get-ArtifactHash([string]$Path) {
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash.ToLowerInvariant()
}
Push-Location $root
try {
    $version = (Get-Content package.json -Raw | ConvertFrom-Json).version
    $cargo = Get-Content Cargo.toml -Raw
    $cargoVersion = [regex]::Match($cargo, '(?m)^version\s*=\s*"([^"]+)"').Groups[1].Value
    if ($version -ne $cargoVersion) { throw 'Package and desktop versions differ' }
    $cargoArguments = @('build', '--release', '--bin', 'PuddingPet')
    if (Test-Path -LiteralPath 'Cargo.lock') { $cargoArguments += '--locked' }
    & cargo @cargoArguments
    if ($LASTEXITCODE -ne 0) { throw 'Desktop build failed' }
    $source = Join-Path $root 'target/release/PuddingPet.exe'
    if (-not (Test-Path -LiteralPath $source)) { throw 'Desktop executable missing' }
    if ($BuildOnly) { return }
    $distribution = Join-Path $root 'dist'
    New-Item -ItemType Directory -Path $distribution -Force | Out-Null
    $name = 'PuddingPet.exe'
    $destination = Join-Path $distribution $name
    $manifestPath = Join-Path $distribution 'PuddingPet.json'
    $checksumPath = Join-Path $distribution 'PuddingPet.sha256'
    if (Test-Path -LiteralPath $destination) {
        if (-not (Test-Path -LiteralPath $manifestPath)) { throw 'Existing EXE has no verified inventory' }
        $previous = Get-Content -LiteralPath $manifestPath -Raw | ConvertFrom-Json
        if ($previous.file -ne $name -or $previous.sha256 -ne (Get-ArtifactHash $destination)) { throw 'Existing output was modified' }
    }
    Copy-Item -LiteralPath $source -Destination $destination -Force
    $hash = Get-ArtifactHash $destination
    [IO.File]::WriteAllText($checksumPath, "$hash  $name`n", [Text.Encoding]::ASCII)
    $manifest = [ordered]@{
        product='Pudding Pet'; version=$version; platform='windows-x64'; format='single-executable'
        file=$name; bytes=(Get-Item -LiteralPath $destination).Length; sha256=$hash; selfContained=$true
        sourceCommit=(& git rev-parse HEAD); modelSha256=(Get-ArtifactHash (Join-Path $root 'assets/models/sandrone/avatar.p2lrt'))
        sourceDirty=[bool](& git status --porcelain)
        published=$false
    }
    $manifest | ConvertTo-Json | Set-Content -LiteralPath $manifestPath -Encoding UTF8
    Write-Output "Ready: $destination"
} finally {
    Pop-Location
}
