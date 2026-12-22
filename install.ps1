# Installs the latest Velic on Windows.
#
#   irm https://raw.githubusercontent.com/harshrastogii/velic/main/install.ps1 | iex
#
# Velic installs for your user only (no administrator needed) and keeps itself
# up to date after that.
$ErrorActionPreference = "Stop"
$ProgressPreference = "SilentlyContinue"  # downloads are far faster without the progress bar

if (-not [Environment]::Is64BitOperatingSystem) { throw "Velic needs 64-bit Windows." }

$name = "Velic_windows_x64-setup.exe"
$base = "https://github.com/harshrastogii/velic/releases/latest/download"
$setup = Join-Path $env:TEMP $name

Write-Host "Downloading Velic..." -ForegroundColor Cyan
Invoke-WebRequest -Uri "$base/$name" -OutFile $setup -UseBasicParsing
$sums = Join-Path $env:TEMP "velic-sums.txt"
Invoke-WebRequest -Uri "$base/SHA256SUMS.txt" -OutFile $sums -UseBasicParsing
$line = Get-Content $sums | Where-Object { $_ -match [regex]::Escape($name) } | Select-Object -First 1
$want = ("$line" -split '\s+')[0]
Remove-Item $sums -Force
if (-not $want -or (Get-FileHash $setup -Algorithm SHA256).Hash -ne $want) {
  Remove-Item $setup -Force
  throw "The download is damaged. Please try again."
}

Write-Host "Installing..." -ForegroundColor Cyan
$p = Start-Process -FilePath $setup -ArgumentList "/S" -Wait -PassThru
Remove-Item $setup -Force -ErrorAction SilentlyContinue
if ($p.ExitCode -ne 0) { throw "The installer stopped with code $($p.ExitCode)." }
Write-Host "Velic is installed. Find it in the Start menu." -ForegroundColor Green
