# Build a self-contained distribution folder + zip for Windows x64.
#
# Contents:
#   app.exe (Rust verification app)
#   models/real-cugan/*.onnx(.data)  (5 denoise levels, SHA-256 pinned)
#   runtime/*.dll                    (ONNX Runtime + OpenVINO EP DLLs, if supplied)
#   tools/m1_benchmark.py
#   README.md / DESIGN.md / MODEL_CANDIDATES.md
#
# The Intel NPU driver itself is NOT bundled: it must come from the PC
# vendor / Intel driver package. The installer checks for it instead.
#
# Usage (on Windows, from the repository root):
#   .\packaging\build-package.ps1
#   .\packaging\build-package.ps1 -RuntimeDir C:\path\to\ort-openvino-dlls
#   .\packaging\build-package.ps1 -SkipCargoBuild
param(
    [string]$Version = "0.0.1",
    [string]$RuntimeDir = "",
    [switch]$SkipCargoBuild
)
$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $PSScriptRoot
$Dist = Join-Path $Root "dist\SmoothUp-$Version"

if (-not $SkipCargoBuild) {
    Push-Location $Root
    cargo build --release -p app
    Pop-Location
}

if (Test-Path $Dist) { Remove-Item $Dist -Recurse -Force }
New-Item -ItemType Directory -Force -Path $Dist | Out-Null
New-Item -ItemType Directory -Force -Path "$Dist\models\real-cugan" | Out-Null
New-Item -ItemType Directory -Force -Path "$Dist\runtime" | Out-Null
New-Item -ItemType Directory -Force -Path "$Dist\tools" | Out-Null

Copy-Item "$Root\target\release\app.exe" "$Dist\SmoothUp.exe"
Copy-Item "$Root\README.md", "$Root\DESIGN.md", "$Root\MODEL_CANDIDATES.md" $Dist
Copy-Item "$Root\tools\m1_benchmark.py" "$Dist\tools\"
Copy-Item "$PSScriptRoot\check-prereqs.ps1" $Dist

# Download the five Real-CUGAN models with pinned hashes (same set as
# tools/m1_benchmark.py). Kept in the package so first run needs no network.
$Base = "https://huggingface.co/hugglyberry/upscale-and-refine-models/resolve/main"
$Models = @{
    "realcugan-2x-no-denoise.onnx"       = "0977c97fa6d175d380bc30428d27fe724c071c3a73cac4e22b7cbeaa09c30fd8"
    "realcugan-2x-no-denoise.onnx.data"  = "3a3a54d8d80fb356d3fe8b84498764ad59584d0bcfcb1e70eb6259825fa9be97"
    "realcugan-2x-conservative.onnx"     = "fd5c4d19df08d2e722c3a497ed31d9f0c9594f0b7c6609bc9f57e38a858bd4d9"
    "realcugan-2x-conservative.onnx.data"= "ea46f6ea5b88b24774bd58df084c6b0497b343bcb703694c1edf6ce6537f4009"
    "realcugan-2x-denoise1x.onnx"        = "1727d1bf26eadc34ccaa71d2f7ee123fefe99e06a6fcb4366788932f18e4fcba"
    "realcugan-2x-denoise1x.onnx.data"   = "d9dde9d0db6b21ba0376cd1e496ab64988852c6307919a85b399996520ac238c"
    "realcugan-2x-denoise2x.onnx"        = "f818db3208fa2577572f57bbfde28d80efcf5feed6f648b9474c09d517ab354a"
    "realcugan-2x-denoise2x.onnx.data"   = "559670364e0e20e2029b769947d9b65cc35cfef3049ed8947cb9dcad352a0c0f"
    "realcugan-2x-denoise3x.onnx"        = "c747bf1eef66d4b8088163a1f3755d340158a267ec78bf46baa92f973a50932c"
    "realcugan-2x-denoise3x.onnx.data"   = "f4c895aa6add259fd0552939b157b40087bf0671dd632eca65bc918d07fcf383"
}
foreach ($name in $Models.Keys) {
    $dest = "$Dist\models\real-cugan\$name"
    Invoke-WebRequest "$Base/$name" -OutFile $dest
    $hash = (Get-FileHash $dest -Algorithm SHA256).Hash.ToLower()
    if ($hash -ne $Models[$name]) {
        throw "SHA-256 mismatch for $name`n  expected $($Models[$name])`n  actual   $hash"
    }
}

if ($RuntimeDir) {
    Copy-Item "$RuntimeDir\*.dll" "$Dist\runtime\" -ErrorAction Stop
    Write-Host "Bundled runtime DLLs from $RuntimeDir"
} else {
    Write-Warning "No -RuntimeDir supplied: runtime/ is empty. The M1 Python benchmark needs 'pip install "onnxruntime>=1.23" onnxruntime-ep-openvino numpy' on the target PC."
}

$Zip = Join-Path $Root "dist\SmoothUp-$Version-win-x64.zip"
if (Test-Path $Zip) { Remove-Item $Zip -Force }
Compress-Archive -Path "$Dist\*" -DestinationPath $Zip
Write-Host "Package folder: $Dist"
Write-Host "Package zip:    $Zip"
