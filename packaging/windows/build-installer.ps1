param(
    [Parameter(Mandatory=$true)][string]$Binary,
    [Parameter(Mandatory=$true)][string]$MkvToolNixDir,
    [Parameter(Mandatory=$true)][string]$MpvDir,
    [Parameter(Mandatory=$true)][string]$OutputDir,
    [string]$Compiler = 'ISCC.exe'
)
$ErrorActionPreference = 'Stop'
$project = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$versionLine = Get-Content (Join-Path $project 'Cargo.toml') | Where-Object { $_ -match '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"' } | Select-Object -First 1
if ($versionLine -notmatch '^version\s*=\s*"([0-9]+\.[0-9]+\.[0-9]+)"') { throw 'Versao invalida no Cargo.toml.' }
$version = $Matches[1]
foreach ($path in @($Binary, (Join-Path $MkvToolNixDir 'mkvmerge.exe'), (Join-Path $MkvToolNixDir 'mkvextract.exe'), (Join-Path $MkvToolNixDir 'mkvpropedit.exe'), (Join-Path $MpvDir 'libmpv-2.dll'), (Join-Path $MpvDir 'LICENSE.LGPL'))) {
    if (-not (Test-Path -LiteralPath $path -PathType Leaf)) { throw "Arquivo necessario ausente: $path" }
}
New-Item -ItemType Directory -Path $OutputDir -Force | Out-Null
$output = (Resolve-Path -LiteralPath $OutputDir).Path
$stage = Join-Path $output ('mkvtoolbox-installer-' + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $stage, (Join-Path $stage 'ferramentas') -Force | Out-Null
try {
    Copy-Item -LiteralPath $Binary -Destination (Join-Path $stage 'MKVToolbox.exe')
    foreach ($tool in @('mkvmerge.exe', 'mkvextract.exe', 'mkvpropedit.exe')) {
        Copy-Item -LiteralPath (Join-Path $MkvToolNixDir $tool) -Destination (Join-Path $stage 'ferramentas')
    }
    # Copie tambem as bibliotecas, dados e licencas da distribuicao oficial.
    foreach ($name in @('data', 'doc', 'locale')) {
        $source = Join-Path $MkvToolNixDir $name
        if (Test-Path -LiteralPath $source) { Copy-Item -LiteralPath $source -Destination (Join-Path $stage 'ferramentas') -Recurse }
    }
    Get-ChildItem -LiteralPath $MkvToolNixDir -File -Filter '*.dll' | Copy-Item -Destination (Join-Path $stage 'ferramentas')
    Copy-Item -LiteralPath (Join-Path $MpvDir 'libmpv-2.dll'), (Join-Path $MpvDir 'LICENSE.LGPL') -Destination (Join-Path $stage 'ferramentas')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'LICENSE.LGPL-3.0'), (Join-Path $PSScriptRoot 'LICENSE.GPL-3.0') -Destination (Join-Path $stage 'ferramentas')
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'THIRD-PARTY.md'), (Join-Path $project 'assets\locales\LICENCA-CLDR.txt') -Destination $stage
    Copy-Item -LiteralPath (Join-Path $project 'assets\icons\lucide\LICENSE') -Destination (Join-Path $stage 'LICENSE-LUCIDE')
    & $Compiler "/DStageDir=$stage" "/DOutputDir=$output" "/DAppVersion=$version" (Join-Path $PSScriptRoot 'MKVToolbox.iss')
    if ($LASTEXITCODE -ne 0) { throw "Compilacao do instalador falhou: $LASTEXITCODE" }
} finally {
    if ((Split-Path -Parent $stage) -eq $output) { Remove-Item -LiteralPath $stage -Recurse -Force }
}
