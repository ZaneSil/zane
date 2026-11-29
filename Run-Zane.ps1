# Starts the fork's own zane.exe with the tested performance profile.
#   .\Run-Zane.ps1
#   .\Run-Zane.ps1 -Fps 30 -Dlss quality -NoPreload
#   .\Run-Zane.ps1 -More @{VICTORY_FAST_CORES='1'}
#
# Every VICTORY_* switch except the path variables is removed before the start:
# an earlier run's switches (or a test of the upstream victory.exe) cannot leak
# into this one. The F1 menu still works; its saved unsafe switches are locked
# out by play.rs. Run from a normal window, not as administrator.

param(
    [string]$Exe = 'D:\Games\americas\Game\game_scarlett_master.exe',
    [string]$Runner = 'D:\Games\americas\Game\zane.exe',
    [ValidateSet('low', 'medium', 'high', 'ultra')][string]$Quality = 'medium',
    [ValidateRange(1, 240)][int]$Fps = 30,
    [ValidateSet('off', 'dlaa', 'quality', 'balanced', 'performance', 'ultraperformance')][string]$Dlss = 'quality',
    [ValidateSet('1440', '1080to1440', '4k')][string]$Res = '1440',
    [ValidateSet('auto', 'dlss', 'fsr', 'fsr4')][string]$FgType = 'dlss',
    [switch]$NoPreload,
    [switch]$DryRun,
    [switch]$Detached,
    [string]$HomeDir = '',
    [object[]]$More = @()
)

$ErrorActionPreference = 'Stop'
if (-not (Test-Path -LiteralPath $Runner)) { throw "No runner: $Runner" }
if (-not (Test-Path -LiteralPath $Exe)) { throw "No title: $Exe" }

if (-not $HomeDir) { $HomeDir = Join-Path $env:LOCALAPPDATA 'victory' }
New-Item -ItemType Directory -Force -Path $HomeDir | Out-Null
$logs = Join-Path $HomeDir 'logs'
New-Item -ItemType Directory -Force -Path $logs | Out-Null
$before = @(Get-ChildItem -LiteralPath $logs -Filter 'victory-nvidia-play-*.log' -ErrorAction SilentlyContinue | ForEach-Object Name)

# Path-like values are the only ones carried in. play.rs clears the rest again.
$kept = @(
    'VICTORY_HOME', 'VICTORY_ADAPTER', 'VICTORY_CONFIG', 'VICTORY_GAME_DIR',
    'VICTORY_CACHE_DIR', 'VICTORY_DATA_DIR', 'VICTORY_STREAMLINE_DIR',
    'VICTORY_FIDELITYFX_DIR', 'VICTORY_LOG', 'VICTORY_ALLOW_MODDED',
    'VICTORY_MENU_PAD', 'VICTORY_NATIVE_MOUSE', 'VICTORY_MOUSE_SENS',
    'VICTORY_MOUSE_INVERT_Y', 'VICTORY_WHEEL_SENS', 'VICTORY_WHEEL_SCROLL_INVERT',
    'VICTORY_VEHICLE_AUTO_CENTER', 'VICTORY_PROMPTS'
)
$preserved = @{}
foreach ($v in @(Get-ChildItem Env:VICTORY_*)) {
    if ($kept -contains $v.Name) { $preserved[$v.Name] = $v.Value } else { Remove-Item -LiteralPath "Env:$($v.Name)" }
}
foreach ($k in $preserved.Keys) { Set-Item -Path "Env:$k" -Value $preserved[$k] }
$env:VICTORY_HOME = (Resolve-Path -LiteralPath $HomeDir).ProviderPath

$nvidia = if ($env:VICTORY_STREAMLINE_DIR) { $env:VICTORY_STREAMLINE_DIR } else { Join-Path $env:VICTORY_HOME 'nvidia-sdk\Streamline\bin\x64' }
if (Test-Path -LiteralPath (Join-Path $nvidia 'sl.interposer.dll')) {
    $env:VICTORY_STREAMLINE_DIR = (Resolve-Path -LiteralPath $nvidia).ProviderPath
}

$title = (Resolve-Path -LiteralPath $Exe).ProviderPath
$argv = @(
    'play', $title,
    '--quality', $Quality,
    '--series-s',
    '--res', $Res,
    '--dlss', $Dlss,
    '--fg-type', $FgType,
    '--fps', [string]$Fps
)
if (-not $NoPreload) { $argv += '--preload' }
foreach ($item in $More) {
    foreach ($pair in ("$item" -split ',(?=\s*VICTORY_[A-Z0-9_]+\s*=)')) {
        if ($pair -match '^\s*(VICTORY_[A-Z0-9_]+)\s*=(.*)$') {
            $argv += @('--set', "$($Matches[1])=$($Matches[2].Trim())")
        } else {
            Write-Warning "Ignoring -More ``$pair``: expected NAME=VALUE."
        }
    }
}

$hash = (Get-FileHash -LiteralPath $Runner -Algorithm SHA256).Hash
Write-Host "runner  $Runner"
Write-Host "sha256  $hash"
Write-Host "profile $Quality / series-s / $Res / dlss $Dlss / $Fps fps / fg-type $FgType"
Write-Host "args    $($argv -join ' ')"
if ($DryRun) { exit 0 }

$workdir = (Get-Item -LiteralPath $Runner).DirectoryName
if ($Detached) {
    $proc = Start-Process -FilePath $Runner -ArgumentList $argv -WorkingDirectory $workdir -PassThru
    Write-Host "pid     $($proc.Id)"
    for ($i = 0; $i -lt 20; $i++) {
        $new = @(Get-ChildItem -LiteralPath $logs -Filter 'victory-nvidia-play-*.log' -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Name } | Sort-Object LastWriteTimeUtc)
        if ($new.Count -gt 0) { break }
        Start-Sleep -Milliseconds 250
    }
    if ($new.Count -gt 0) { Write-Host "log     $($new[-1].FullName)" }
    exit 0
}

Push-Location $workdir
try {
    & $Runner @argv
    $code = $LASTEXITCODE
} finally {
    Pop-Location
}

$new = @(Get-ChildItem -LiteralPath $logs -Filter 'victory-nvidia-play-*.log' -ErrorAction SilentlyContinue | Where-Object { $before -notcontains $_.Name } | Sort-Object LastWriteTimeUtc)
if ($new.Count -gt 0) { Write-Host "log     $($new[-1].FullName)" }
exit $code
