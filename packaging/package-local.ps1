# Build and package Zola locally on Windows (Portable .exe + Inno Setup .exe)
# without mutating tracked packaging templates (which keep the 0.0.0 sentinel).
$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
Push-Location $RootDir
try {
    $MetaJson = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $Pkg = $MetaJson.packages | Where-Object { $_.name -eq "ctdozlite" } | Select-Object -First 1
    $Ver = $Pkg.version
    if (-not $Ver) {
        throw "Could not resolve Zola package version from Cargo.toml"
    }

    Write-Host "=== Building Zola v$Ver ==="
    cargo build --release --locked --bin zola

    $PortableDir = "dist\Zola-portable"
    New-Item -ItemType Directory -Force -Path $PortableDir | Out-Null
    Copy-Item "target\release\zola.exe" (Join-Path $PortableDir "zola.exe") -Force
    foreach ($dll in @("libstdc++-6.dll", "libgcc_s_seh-1.dll", "libwinpthread-1.dll")) {
        $dllPath = Join-Path "C:\tools\mingw64\bin" $dll
        if (Test-Path $dllPath) {
            Copy-Item $dllPath (Join-Path $PortableDir $dll) -Force
        }
    }
    foreach ($lic in @("LICENSE-MIT", "LICENSE-APACHE")) {
        if (Test-Path $lic) {
            Copy-Item $lic (Join-Path $PortableDir $lic) -Force
        }
    }
    Write-Host "=== Built $PortableDir ==="

    $IsccCmd = Get-Command iscc -ErrorAction SilentlyContinue
    if (-not $IsccCmd) {
        foreach ($candidate in @(
            "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
            "C:\Program Files\Inno Setup 6\ISCC.exe",
            (Join-Path $env:LOCALAPPDATA "Programs\Inno Setup 6\ISCC.exe")
        )) {
            if (Test-Path $candidate) {
                $IsccCmd = $candidate
                break
            }
        }
    }
    if ($IsccCmd) {
        & $IsccCmd "/DMyAppVersion=$Ver" "packaging\windows\installer.iss"
        Write-Host "=== Built dist\Setup-Zola.exe ==="
    } else {
        Write-Warning "Inno Setup (ISCC.exe) not found; skipped setup installer generation."
    }
} finally {
    Pop-Location
}
