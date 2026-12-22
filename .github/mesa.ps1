# Build machines have no graphics card. This puts Mesa's software OpenGL next
# to a Velic that is only started for a test; it is never shipped.
param([string]$Folder)
$ErrorActionPreference = "Stop"
$v = "26.3.2"
curl.exe -sSfL --retry 5 --retry-all-errors -o mesa.7z "https://github.com/pal1000/mesa-dist-win/releases/download/$v/mesa3d-$v-release-msvc.7z"
if ($LASTEXITCODE) { exit 1 }
7z x mesa.7z -omesa -y | Out-Null
if ($LASTEXITCODE) { exit 1 }
Copy-Item mesa\x64\opengl32.dll, mesa\x64\libgallium_wgl.dll $Folder
Remove-Item -Recurse mesa, mesa.7z
