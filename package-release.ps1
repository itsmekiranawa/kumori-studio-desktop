$ErrorActionPreference = "Stop"

Write-Host "==> Building Kumori Studio (Release)..." -ForegroundColor Cyan
cargo build --release -p gpui-app --bin KumoriStudio

$distDir = Join-Path $PSScriptRoot "dist"
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

$exeSrc = Join-Path $PSScriptRoot "target\release\KumoriStudio.exe"
$exeDst = Join-Path $distDir "KumoriStudio.exe"

if (-not (Test-Path $exeSrc)) {
    throw "Binary tidak ditemukan: $exeSrc"
}

Copy-Item $exeSrc $exeDst -Force
Write-Host "==> Selesai: $exeDst" -ForegroundColor Green

$ffmpeg = Get-Command ffmpeg -ErrorAction SilentlyContinue
if ($ffmpeg) {
    Write-Host "==> FFmpeg terdeteksi: $($ffmpeg.Source)" -ForegroundColor Green
} else {
    Write-Host "==> PERINGATAN: ffmpeg tidak ditemukan di PATH. Letakkan ffmpeg.exe di folder dist/ agar Export MP4 jalan." -ForegroundColor Yellow
}
