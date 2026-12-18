# Build and package Rusla locally on Windows (Portable .exe + Inno Setup .exe)
# without mutating tracked packaging templates (which keep the 0.0.0 sentinel).
$ErrorActionPreference = "Stop"

$RootDir = Split-Path -Parent $PSScriptRoot
$PreviousFlags = $env:CARGO_ENCODED_RUSTFLAGS
$PreviousCl = $env:CL
Push-Location $RootDir
try {
    $MetaJson = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    $Pkg = $MetaJson.packages | Where-Object { $_.name -eq "ctdozlite" } | Select-Object -First 1
    $Ver = $Pkg.version
    if (-not $Ver) {
        throw "Could not resolve ctdozlite version from Cargo.toml"
    }

    Write-Host "=== Building Rusla v$Ver ==="
    # Rust panic locations in dependencies can otherwise expose the builder's home directory.
    $Flags = @()
    if ($PreviousFlags) {
        $Flags += $PreviousFlags
    } elseif ($env:RUSTFLAGS) {
        $Flags += $env:RUSTFLAGS -split '\s+'
    }
    if ($env:USERPROFILE) {
        $Flags += "--remap-path-prefix=$env:USERPROFILE=/build"
        # The bundled Opus library also embeds __FILE__ in its native assertions.
        $env:CL = "$PreviousCl /d1trimfile:`"$env:USERPROFILE`"".Trim()
    }
    $Flags += "--remap-path-prefix=$RootDir=/src/rusla"
    $env:CARGO_ENCODED_RUSTFLAGS = $Flags -join [char]31
    cargo build --release --locked --bin ctdozlite
    if ($LASTEXITCODE -ne 0) { throw "Could not build Rusla v$Ver" }

    New-Item -ItemType Directory -Force -Path dist | Out-Null
    $PortableOut = "dist\Rusla.exe"
    Copy-Item "target\release\ctdozlite.exe" $PortableOut -Force
    Write-Host "=== Built $PortableOut ==="

    if (Get-Command iscc -ErrorAction SilentlyContinue) {
        $NumericVersion = ($Ver -split '[-+]')[0]
        iscc "/DMyAppVersion=$Ver" "/DMyAppNumericVersion=$NumericVersion" "packaging\windows\installer.iss"
        if ($LASTEXITCODE -ne 0) { throw "Could not build the Rusla installer" }
        $SetupOut = "dist\Rusla-$Ver-setup-windows-x86_64.exe"
        Move-Item "dist\Rusla-setup-windows-x86_64.exe" $SetupOut -Force
        Write-Host "=== Built $SetupOut ==="
    } else {
        Write-Warning "Inno Setup (iscc) not found in PATH; skipped setup installer generation."
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $PreviousFlags
    $env:CL = $PreviousCl
    Pop-Location
}
