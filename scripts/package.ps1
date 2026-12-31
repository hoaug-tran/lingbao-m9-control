# SPDX-FileCopyrightText: 2026 Trần Kính Hoàng <https://github.com/hoaug-tran>
# SPDX-License-Identifier: Apache-2.0

<#
.SYNOPSIS
Builds the app and packs an installer and a portable zip into the dist folder.

.EXAMPLE
./scripts/package.ps1 -Arch x64, arm64
#>
[CmdletBinding()]
param(
    [ValidateSet('x64', 'arm64')]
    [string[]]$Arch = @('x64', 'arm64')
)

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$targets = @{ x64 = 'x86_64-pc-windows-msvc'; arm64 = 'aarch64-pc-windows-msvc' }
$exe = 'LingBaoControl.exe'
$root = Split-Path $PSScriptRoot
$dist = Join-Path $root 'dist'

function Find-InnoSetup {
    $command = Get-Command ISCC.exe -ErrorAction Ignore
    if ($command) { return $command.Source }
    foreach ($folder in ${env:ProgramFiles(x86)}, $env:ProgramFiles, "$env:LOCALAPPDATA\Programs") {
        $path = Join-Path $folder 'Inno Setup 6\ISCC.exe'
        if (Test-Path $path) { return $path }
    }
    throw 'Inno Setup 6 is missing. Install it from https://jrsoftware.org/isinfo.php'
}

Push-Location $root
try {
    $inno = Find-InnoSetup
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    $version = ($metadata.packages | Where-Object name -EQ 'lingbao-app').version
    New-Item -ItemType Directory -Force $dist | Out-Null

    foreach ($name in $Arch) {
        $target = $targets[$name]
        cargo build --release --locked --package lingbao-app --target $target

        $stage = Join-Path $root "target\package\$name"
        if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
        New-Item -ItemType Directory $stage | Out-Null
        Copy-Item "target\$target\release\$exe", LICENSE, NOTICE $stage
        python scripts/third-party-notices.py $target (Join-Path $stage 'THIRD-PARTY-NOTICES.txt')

        Compress-Archive -Force -Path "$stage\*" -DestinationPath "$dist\LingBaoControl-$version-$name-portable.zip"
        & $inno /Q "/DAppVersion=$version" "/DArch=$name" "/DSource=$stage" "/DOutput=$dist" packaging\installer.iss
    }

    $files = Get-ChildItem $dist -File | Where-Object Name -Like "LingBaoControl-$version-*" | Sort-Object Name
    $files | ForEach-Object { '{0}  {1}' -f (Get-FileHash $_).Hash.ToLower(), $_.Name } | Set-Content "$dist\SHA256SUMS.txt"
    $files | Format-Table Name, Length
}
finally {
    Pop-Location
}
