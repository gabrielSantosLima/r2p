param(
    [string]$Configuration = "Release",
    [string]$OutDir = "",
    [string]$HidMaestroZip = ""
)

$ErrorActionPreference = "Stop"

$helperDir = $PSScriptRoot
$repoHostDir = Resolve-Path (Join-Path $helperDir "..\..")
$libDir = Join-Path $helperDir "..\lib"
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $repoHostDir "target\gamepad-helper"
}
$OutDir = [System.IO.Path]::GetFullPath($OutDir)
New-Item -ItemType Directory -Force -Path $libDir | Out-Null
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null

$pinnedUrl = "https://github.com/hifihedgehog/HIDMaestro/releases/download/v2.4.2/HIDMaestro-v2.4.2.zip"
$pinnedSha256 = "3AD70C8E93A8984EB340FAAB3CBC72549432971CB8677B9C5EAE5FAA51A15F36"

$coreDll = Join-Path $libDir "HIDMaestro.Core.dll"
$winSdkDll = Join-Path $libDir "Microsoft.Windows.SDK.NET.dll"
$winRtDll = Join-Path $libDir "WinRT.Runtime.dll"
if (-not (Test-Path $coreDll) -or -not (Test-Path $winSdkDll) -or -not (Test-Path $winRtDll)) {
    $zipPath = $HidMaestroZip
    if ([string]::IsNullOrWhiteSpace($zipPath)) {
        $localTemp = Join-Path $env:TEMP "r2p-hidmaestro\HIDMaestro-v2.4.2.zip"
        $spikeTemp = Join-Path $env:TEMP "r2p-spikes\HIDMaestro.zip"
        if (Test-Path $spikeTemp) {
            $zipPath = $spikeTemp
        } elseif (Test-Path $localTemp) {
            $zipPath = $localTemp
        } else {
            New-Item -ItemType Directory -Force -Path (Split-Path $localTemp) | Out-Null
            Write-Host "Downloading HIDMaestro v2.4.2 release..."
            Invoke-WebRequest -Uri $pinnedUrl -OutFile $localTemp
            $zipPath = $localTemp
        }
    }
    $actual = (Get-FileHash -Algorithm SHA256 -Path $zipPath).Hash
    if ($actual -ne $pinnedSha256) {
        throw "HIDMaestro zip SHA256 mismatch: expected $pinnedSha256, got $actual"
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $archive = [System.IO.Compression.ZipFile]::OpenRead($zipPath)
    try {
        foreach ($entryName in @(
            "HIDMaestroTest/HIDMaestro.Core.dll",
            "HIDMaestroTest/Microsoft.Windows.SDK.NET.dll",
            "HIDMaestroTest/WinRT.Runtime.dll"
        )) {
            $entry = $archive.Entries | Where-Object { $_.FullName -eq $entryName } | Select-Object -First 1
            if ($null -eq $entry) {
                throw "Missing $entryName in $zipPath"
            }
            $target = Join-Path $libDir (Split-Path $entryName -Leaf)
            [System.IO.Compression.ZipFileExtensions]::ExtractToFile($entry, $target, $true)
        }
    } finally {
        $archive.Dispose()
    }
}

$source = Join-Path $helperDir "Program.cs"
$outDll = Join-Path $OutDir "r2p-gamepad.dll"
$outExe = Join-Path $OutDir "r2p-gamepad.exe"

$sdkMajor = 0
try {
    $versionLine = & dotnet --version 2>$null
    if ($LASTEXITCODE -eq 0 -and $versionLine) {
        $sdkMajor = [int]($versionLine.Split(".")[0])
    }
} catch {
    $sdkMajor = 0
}

if ($sdkMajor -ge 10) {
    $project = Join-Path $helperDir "r2p-gamepad.csproj"
    & dotnet publish $project -c $Configuration -o $OutDir --nologo
    if ($LASTEXITCODE -ne 0) {
        throw "dotnet publish failed with exit code $LASTEXITCODE"
    }
} else {
    $dotnetRoot = Split-Path (Get-Command dotnet).Source
    $sharedRoot = Join-Path $dotnetRoot "shared\Microsoft.NETCore.App"
    $runtimeDir = Get-ChildItem $sharedRoot -Directory |
        Where-Object { $_.Name -like "10.*" } |
        Sort-Object Name -Descending |
        Select-Object -First 1
    if ($null -eq $runtimeDir) {
        throw "A .NET 10 runtime is required to build or run the gamepad helper"
    }
    $sdkDir = Get-ChildItem (Join-Path $dotnetRoot "sdk") -Directory |
        Sort-Object Name -Descending |
        Select-Object -First 1
    $csc = Join-Path $sdkDir.FullName "Roslyn\bincore\csc.dll"
    if (-not (Test-Path $csc)) {
        throw "csc.dll not found under $($sdkDir.FullName)"
    }
    $refs = New-Object System.Collections.Generic.List[string]
    Get-ChildItem $runtimeDir.FullName -Filter "*.dll" | ForEach-Object {
        $name = $_.Name
        if ($name -match "^(msquic|mscorrc|mscordbi|mscordaccore|hostpolicy|coreclr|clrjit|clrgc|clrgcexp|clretwrc|createdump)" -or
            $name -like "*.Native.dll" -or
            $name -eq "Microsoft.DiaSymReader.Native.amd64.dll") {
            return
        }
        $refs.Add("-r:`"$($_.FullName)`"")
    }
    $refs.Add("-r:`"$coreDll`"")
    $rsp = Join-Path $OutDir "build.rsp"
    Set-Content -Path $rsp -Value $refs -Encoding ASCII
    & dotnet $csc -nologo -target:winexe -optimize+ -out:$outDll "@$rsp" $source
    if ($LASTEXITCODE -ne 0) {
        throw "csc failed with exit code $LASTEXITCODE"
    }
    Remove-Item $rsp -ErrorAction SilentlyContinue
    Remove-Item $outExe -ErrorAction SilentlyContinue
    $runtimeConfig = @"
{
  "runtimeOptions": {
    "tfm": "net10.0",
    "framework": { "name": "Microsoft.NETCore.App", "version": "10.0.0" },
    "configProperties": { "System.Runtime.Serialization.EnableUnsafeBinaryFormatterSerialization": false }
  }
}
"@
    Set-Content -Path (Join-Path $OutDir "r2p-gamepad.runtimeconfig.json") -Value $runtimeConfig -Encoding ASCII
    Copy-Item $coreDll $OutDir -Force
    Copy-Item $winSdkDll $OutDir -Force
    Copy-Item $winRtDll $OutDir -Force
}

Write-Host "Built gamepad helper: $outDll"
