<#
.SYNOPSIS
    Installe la commande `wg` (Workspace Guardian) pour l'utilisateur courant, utilisable depuis cmd,
    PowerShell ou Windows Terminal.

.DESCRIPTION
    1. Compile `wg.exe` en mode release (sauf -SkipBuild).
    2. Copie le binaire dans %LOCALAPPDATA%\WorkspaceGuardian\bin.
    3. Ajoute ce dossier au PATH de l'utilisateur s'il n'y figure pas (aucun droit administrateur requis).
    Relancer le script met simplement le binaire à jour.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\install-cli.ps1
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\install-cli.ps1 -Uninstall
#>
[CmdletBinding()]
param(
    [switch]$SkipBuild,
    [switch]$Uninstall
)

$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path -Parent $PSScriptRoot
$installDir = Join-Path $env:LOCALAPPDATA 'WorkspaceGuardian\bin'
$userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
$pathEntries = @($userPath -split ';' | Where-Object { $_ })

if ($Uninstall) {
    if (Test-Path $installDir) { Remove-Item -LiteralPath $installDir -Recurse -Force }
    $kept = $pathEntries | Where-Object { $_ -ne $installDir }
    [Environment]::SetEnvironmentVariable('Path', ($kept -join ';'), 'User')
    Write-Host "wg désinstallé. Ouvrez un nouveau terminal pour que le PATH soit relu."
    return
}

if (-not $SkipBuild) {
    Write-Host 'Compilation de wg.exe (release)…'
    cargo build --release -p wg-cli --manifest-path (Join-Path $repoRoot 'Cargo.toml')
    if ($LASTEXITCODE -ne 0) { throw 'La compilation de wg-cli a échoué.' }
}

$binary = Join-Path $repoRoot 'target\release\wg.exe'
if (-not (Test-Path $binary)) {
    $binary = Join-Path $repoRoot 'target\debug\wg.exe'
}
if (-not (Test-Path $binary)) { throw "wg.exe introuvable : lancez le script sans -SkipBuild." }

New-Item -ItemType Directory -Force -Path $installDir | Out-Null
Copy-Item -LiteralPath $binary -Destination (Join-Path $installDir 'wg.exe') -Force

if ($pathEntries -notcontains $installDir) {
    [Environment]::SetEnvironmentVariable('Path', (($pathEntries + $installDir) -join ';'), 'User')
    Write-Host "Ajouté au PATH utilisateur : $installDir"
}

Write-Host "wg installé dans $installDir"
Write-Host 'Ouvrez un nouveau terminal puis essayez :  wg packs   ·   wg verifier   ·   wg liberer'
