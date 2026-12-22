# Builds dist\Velic_windows_x64-setup.exe. Needs Rust, Git's bash and NSIS.
$ErrorActionPreference = "Stop"
Set-Location "$PSScriptRoot\.."
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
cargo build --release --locked
if ($LASTEXITCODE) { exit 1 }
New-Item -ItemType Directory -Force dist\win | Out-Null
bash packaging/ffmpeg.sh win64 dist/win
if ($LASTEXITCODE) { exit 1 }
Copy-Item target\release\velic.exe dist\win\
Copy-Item LICENSE dist\win\LICENSE.txt
Copy-Item THIRD_PARTY.md dist\win\
$nsis = (Get-Command makensis -ErrorAction SilentlyContinue).Source
if (-not $nsis) { $nsis = "${env:ProgramFiles(x86)}\NSIS\makensis.exe" }
& $nsis /V2 "/DVERSION=$version" packaging\windows.nsi
if ($LASTEXITCODE) { exit 1 }
Get-ChildItem dist
