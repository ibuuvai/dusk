[CmdletBinding()]
param(
    [string]$MakeNsis = 'makensis.exe',
    [string]$Cargo = 'cargo.exe'
)

$ErrorActionPreference = 'Stop'
Push-Location $PSScriptRoot
try {
    $metadata = & $Cargo metadata --no-deps --locked --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Could not read Cargo package metadata.' }
    $package = $metadata.packages | Where-Object Name -eq 'dusk-idle'
    if ($null -eq $package) { throw 'Could not find the dusk package.' }
    if ($env:PROCESSOR_ARCHITECTURE -ne 'AMD64') { throw 'Build the release on Windows x64.' }
    & $Cargo build --locked --release --bins
    if ($LASTEXITCODE -ne 0) { throw 'The release build failed.' }

    $binaryFolder = Join-Path $metadata.target_directory 'release'
    $artifactFolder = (New-Item -ItemType Directory -Path 'dist' -Force).FullName
    $stem = "dusk-$($package.version)-windows-x64"
    $installer = Join-Path $artifactFolder "$stem-setup.exe"
    $portable = Join-Path $artifactFolder "$stem-portable.zip"
    $checksumFile = Join-Path $artifactFolder 'SHA256SUMS.txt'

    & $MakeNsis /V2 "/DVERSION=$($package.version)" "/DBINDIR=$binaryFolder" 'installer.nsi'
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $installer)) {
        throw 'The Windows installer did not build.'
    }

    $stagingPath = Join-Path $artifactFolder ("portable-" + [Guid]::NewGuid().ToString('N'))
    $staging = (New-Item -ItemType Directory -Path $stagingPath).FullName
    try {
        $binaries = 'dusk.exe','dusk-ui.exe' | ForEach-Object { Join-Path $binaryFolder $_ }
        Copy-Item -LiteralPath $binaries -Destination $staging
        Copy-Item -LiteralPath 'dusk.ico','LICENSE-MIT','LICENSE-APACHE','THIRD-PARTY-NOTICES.txt' -Destination $staging
        New-Item -ItemType File -Path (Join-Path $staging 'portable.flag') | Out-Null
        $files = (Get-ChildItem -LiteralPath $staging -File).FullName
        Compress-Archive -LiteralPath $files -DestinationPath $portable -Force
    } finally {
        # Only these release staging files were created here.
        foreach ($file in 'dusk.exe','dusk-ui.exe','dusk.ico','LICENSE-MIT','LICENSE-APACHE','THIRD-PARTY-NOTICES.txt','portable.flag') {
            $path = Join-Path $staging $file
            if (Test-Path -LiteralPath $path) { Remove-Item -LiteralPath $path }
        }
        Remove-Item -LiteralPath $staging
    }
    $checksums = foreach ($asset in $installer, $portable) {
        $hash = (Get-FileHash -LiteralPath $asset -Algorithm SHA256).Hash.ToLowerInvariant()
        "$hash  $([IO.Path]::GetFileName($asset))"
    }
    [IO.File]::WriteAllText($checksumFile, ($checksums -join [char]10) + [char]10, [Text.Encoding]::ASCII)
    Get-Item -LiteralPath $installer, $portable, $checksumFile
} finally {
    Pop-Location
}
