# Prerequisite check for Intel Copilot+ PCs. Read-only.
$os = Get-CimInstance Win32_OperatingSystem
$build = [int]$os.BuildNumber
Write-Host "OS: $($os.Caption) build $build"
if ($build -lt 26100) {
    Write-Warning "Windows 11 24H2 (build 26100) or later is required."
}
$cpu = Get-CimInstance Win32_Processor | Select-Object -First 1
Write-Host "CPU: $($cpu.Name)"
$npu = Get-PnpDevice -PresentOnly | Where-Object {
    $_.Class -eq 'NeuralProcessor' -or $_.Class -eq 'ComputeAccelerator' -or
    $_.FriendlyName -match 'NPU|Neural|AI Boost'
}
if ($npu) {
    $npu | ForEach-Object { Write-Host "NPU: $($_.FriendlyName) [$($_.Status)]" }
} else {
    Write-Warning "No Intel NPU device found. This app targets Intel Copilot+ PCs only."
}
$vc = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64' -ErrorAction SilentlyContinue
if ($vc -and $vc.Installed -eq 1) {
    Write-Host "VC++ x64 runtime: $($vc.Version)"
} else {
    Write-Warning "Microsoft Visual C++ x64 Redistributable not found."
}
