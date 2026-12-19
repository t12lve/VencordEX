# VencordEX Auto-Patch & Discord Launcher
# Delegue a VencordEX.exe --service : le service Rust verifie Discord, applique
# VencordInstallerCli si une mise a jour a efface le patch, puis lance Discord.

param(
    [Parameter(ValueFromRemainingArguments = $true)]
    [string[]]$DiscordArgs
)

$ErrorActionPreference = "SilentlyContinue"

$scriptDir = $PSScriptRoot
$exePath = Join-Path $scriptDir "VencordEX.exe"

if (-not (Test-Path $exePath)) {
    $appDataExe = Join-Path $env:APPDATA "Vencord\VencordEX.exe"
    if (Test-Path $appDataExe) {
        $exePath = $appDataExe
    } else {
        $prodExe = Join-Path $scriptDir "..\prod\VencordEX.exe"
        if (Test-Path $prodExe) {
            $exePath = (Resolve-Path $prodExe).Path
        }
    }
}

if (-not (Test-Path $exePath)) {
    Write-Warning "VencordEX.exe est introuvable. Executez install-shortcut.ps1 pour l'installer."
    exit 1
}

$arguments = @("--service")
if ($DiscordArgs -and $DiscordArgs.Count -gt 0) {
    $arguments += $DiscordArgs
}

Start-Process -FilePath $exePath -ArgumentList $arguments -WindowStyle Hidden
exit 0
