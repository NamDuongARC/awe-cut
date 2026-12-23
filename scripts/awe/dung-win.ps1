#Requires -Version 7
# Dựng bản cài AWE Cut cho Windows x64 trên chính máy Windows (WINPC), từ thư mục gốc của repo:
#
#   pwsh -NoProfile -File scripts\awe\dung-win.ps1 [-CaiCongCu] [-BoVulkan] [-TargetDir D:\awecut-target]
#
# scripts/awe/dung-win-winpc.sh gọi script này qua ssh từ máy Mac. Ra stage\awecut-<ver>-windows-x86_64-setup.exe
# (Inno Setup) và .msi (WiX). Các bước chép từ job windows-x86_64 của .github/workflows/build-app.yml
# (workflow giữ nguyên để gộp Concat cho dễ; sửa ở đó thì sửa cả ở đây): LLVM, FFmpeg (BtbN LGPL),
# ONNX Runtime, Vulkan SDK, `cargo build --profile app`, gom thư mục, thử khói, quét lệnh CPU, làm bộ cài.
#
# Cần sẵn trên máy: Visual Studio Build Tools 2022 (C++), Git for Windows, rustup, cmake, PowerShell 7,
# Inno Setup 6, WiX (`wix` trên PATH, bản 5 hoặc 6). LLVM ở C:\llvm và Vulkan SDK ở C:\VulkanSDK:
# -CaiCongCu cài hai thứ này từ bản cài ghim trong scripts/ci/deps.lock (kiểm digest), như workflow.
# -KhoiMem: thử khói hỏng thì chỉ cảnh báo (ghi stage\THU-KHOI-HONG.txt), vẫn làm bộ cài.
# -BoVulkan: dựng không có ggml-vulkan.dll (whisper chỉ chạy CPU), khi máy không có Vulkan SDK.
# -TargetDir: thư mục target của cargo, mặc định D:\awecut-target (ổ C: của WINPC chật; bản dựng cần 20–30 GB),
# dựng qua ổ T: gắn vào nó (ổ T: phải trống).
# Thử khói trên CPU giả lập (Intel SDE) chỉ chạy khi máy có 7-Zip.
# FFmpeg và ONNX Runtime tải vào thư mục repo (cũng kiểm digest), không cài vào máy.
# Chưa ký Authenticode: AWE Cut chưa có chứng chỉ.
param(
  [switch]$CaiCongCu,
  [switch]$BoVulkan,
  [string]$TargetDir = "D:\awecut-target",
  [switch]$KhoiMem
)
$ErrorActionPreference = "Stop"
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$PSNativeCommandUseErrorActionPreference = $false
function Say($text) { Write-Host "`n▸ $text" }
$bash = "$env:ProgramFiles\Git\bin\bash.exe"
function Fetch($name, $out) {
  & $bash scripts/ci/fetch.sh $name $out
  if ($LASTEXITCODE -ne 0) { throw "tải $name hỏng" }
}

$root = (Get-Location).Path
if (-not (Test-Path "$root\src\Cargo.toml")) { throw "chạy từ thư mục gốc của repo AWE Cut" }
$version = (Select-String -Path src\Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches[0].Groups[1].Value
$target = "x86_64-pc-windows-msvc"
$arch = "x86_64"
$name = "awecut-$version-windows-$arch"
$ortVersion = "1.28.0"
Say "AWE Cut $version cho $target"

# ── Công cụ ─────────────────────────────────────────────────────────────
Say "kiểm công cụ"
if ($CaiCongCu -and -not (Test-Path C:\llvm\bin\libclang.dll)) {
  Say "cài LLVM vào C:\llvm"
  Fetch llvm-win64 llvm.exe
  Start-Process -Wait -FilePath .\llvm.exe -ArgumentList "/S", "/D=C:\llvm"
  Remove-Item llvm.exe -ErrorAction SilentlyContinue
}
if ($CaiCongCu -and -not $BoVulkan -and -not (Test-Path C:\VulkanSDK\Bin\glslc.exe)) {
  Say "cài Vulkan SDK vào C:\VulkanSDK"
  Fetch vulkan-sdk-win64 vulkan-sdk.exe
  Start-Process -Wait -FilePath .\vulkan-sdk.exe -ArgumentList "--root", "C:\VulkanSDK", "--accept-licenses", "--default-answer", "--confirm-command", "install"
  Remove-Item vulkan-sdk.exe -ErrorAction SilentlyContinue
}
$missing = @()
if (-not (Test-Path C:\llvm\bin\libclang.dll)) { $missing += "LLVM (C:\llvm; -CaiCongCu)" }
if (-not $BoVulkan -and -not (Test-Path C:\VulkanSDK\Lib\vulkan-1.lib)) { $missing += "Vulkan SDK (C:\VulkanSDK; -CaiCongCu, hoặc -BoVulkan)" }
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { $iscc = "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe" }
if (-not (Test-Path $iscc)) { $missing += "Inno Setup 6 (winget install JRSoftware.InnoSetup)" }
if (-not (Get-Command wix -ErrorAction SilentlyContinue)) { $missing += "WiX (wix trên PATH)" }
if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) { $missing += "rustup/cargo" }
if ($missing.Count) { throw "thiếu: $($missing -join '; ')" }

$env:PATH = "C:\llvm\bin;$env:PATH"
$env:LIBCLANG_PATH = "C:\llvm\bin"
if (-not $BoVulkan) {
  $env:VULKAN_SDK = "C:\VulkanSDK"
  $env:PATH = "C:\VulkanSDK\Bin;$env:PATH"
}

# Giống phần env của build-app.yml (hàng `ggml: variants`).
$env:GGML_NATIVE = "OFF"
$env:GGML_BACKEND_DL = "ON"
$env:GGML_CPU_ALL_VARIANTS = "ON"
$env:GGML_VULKAN = if ($BoVulkan) { "OFF" } else { "ON" }
foreach ($v in "GGML_AVX2", "GGML_FMA", "GGML_F16C", "GGML_BMI2") { Set-Item "env:$v" "OFF" }

# ── FFmpeg, ONNX Runtime ────────────────────────────────────────────────
$deps = "$root\deps-win"
New-Item -ItemType Directory -Force $deps | Out-Null
if (-not (Test-Path "$deps\ffmpeg\bin")) {
  Say "FFmpeg (BtbN, LGPL, shared)"
  # Đường dẫn tương đối, gạch chéo xuôi: với `\` sha256sum của Git Bash in thêm `\` trước mã băm.
  Fetch ffmpeg-win64 deps-win/ffmpeg-win.zip
  Remove-Item -Recurse -Force "$deps\ffdl" -ErrorAction SilentlyContinue
  Expand-Archive "$deps\ffmpeg-win.zip" -DestinationPath "$deps\ffdl"
  Move-Item (Get-ChildItem "$deps\ffdl" -Directory | Select-Object -First 1).FullName "$deps\ffmpeg"
  Remove-Item -Recurse -Force "$deps\ffdl", "$deps\ffmpeg-win.zip"
}
$env:FFMPEG_DIR = "$deps\ffmpeg"
$env:PATH = "$deps\ffmpeg\bin;$env:PATH"

$ortDir = "$root\onnxruntime-win-x64-$ortVersion"
if (-not (Test-Path "$ortDir\lib\onnxruntime.dll")) {
  Say "ONNX Runtime $ortVersion"
  & $bash scripts/ci/onnxruntime.sh win-x64
  if ($LASTEXITCODE -ne 0) { throw "tải ONNX Runtime hỏng" }
}
if (-not (Test-Path "$ortDir\lib\onnxruntime.lib")) { throw "$ortDir\lib\onnxruntime.lib không có" }
$env:ORT_LIB_LOCATION = "$ortDir\lib"
$env:ORT_PREFER_DYNAMIC_LINK = "1"
$env:ORT_DIR = $ortDir
$env:PATH = "$ortDir\lib;$env:PATH"

# ── Dựng ────────────────────────────────────────────────────────────────
# Đường dẫn của MSBuild cho bộ dựng shader Vulkan bên dưới target vượt 260 ký tự ngay cả dưới
# D:\awecut-target (MSB4018 trên WINPC): dựng qua ổ T: gắn vào $TargetDir, như workflow (subst T:).
New-Item -ItemType Directory -Force $TargetDir | Out-Null
$drive = "T:"
if (Test-Path "$drive\") {
  if (-not ((subst) -match "^$drive\\: =>")) { throw "ổ $drive đang dùng cho việc khác" }
  subst $drive /D | Out-Null
}
subst $drive $TargetDir
if (-not (Test-Path "$drive\")) { throw "subst không gắn được $drive vào $TargetDir" }
$env:CARGO_TARGET_DIR = "$drive\"
# CMake dựng bằng Ninja, không bằng MSBuild: với CMake 4 (thư mục thử biên dịch CMakeScratch\TryCompile-…) tlog
# của MSBuild cho bộ dựng shader Vulkan dài 264 ký tự ngay dưới T:\ (MSB4018), quá 260 khi Windows chưa bật
# LongPathsEnabled. Ninja không ghi tlog. Ninja cần môi trường MSVC (cl trên PATH): lấy từ vcvars64.bat.
# Dưới Ninja crate cmake tự viết CMAKE_CXX_FLAGS, mất /EHsc mặc định của CMake; đặt lại qua CXXFLAGS.
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products * -property installationPath
$vcvars = "$vs\VC\Auxiliary\Build\vcvars64.bat"
if (-not (Test-Path $vcvars)) { throw "không thấy $vcvars" }
foreach ($line in cmd /c "`"$vcvars`" >nul 2>&1 && set") {
  if ($line -match '^([^=]+)=(.*)$') { Set-Item -Path "env:$($Matches[1])" -Value $Matches[2] }
}
if (-not (Get-Command cl.exe -ErrorAction SilentlyContinue)) { throw "vcvars64 không đưa cl.exe lên PATH" }
if (-not (Get-Command ninja -ErrorAction SilentlyContinue)) { throw "thiếu ninja trên PATH" }
$env:CMAKE_GENERATOR = "Ninja"
$env:CXXFLAGS = "-EHsc"
# Thư mục dựng whisper của lượt trước bằng MSBuild không đổi sang Ninja được (CMake báo khác generator): xoá.
Get-ChildItem "$TargetDir\$target\app\build\whisper-rs-sys-*\out\build\CMakeCache.txt" -ErrorAction SilentlyContinue |
  Where-Object { Select-String -Path $_.FullName -Pattern '^CMAKE_GENERATOR:INTERNAL=Visual Studio' -Quiet } |
  ForEach-Object { Remove-Item -Recurse -Force $_.Directory.FullName }
# Ổ subst chỉ thấy được trong phiên đăng nhập đã gắn nó: node MSBuild còn sống từ lượt ssh trước không thấy T:
# (MSB4025 "Could not find a part of the path T:\..."), nên không dùng lại node.
$env:MSBUILDDISABLENODEREUSE = "1"
try {
  Say "cargo build --profile app vào $TargetDir qua $drive (lần đầu mất cỡ một giờ)"
  Push-Location src
  cargo build --profile app -p concat --target $target
  if ($LASTEXITCODE -ne 0) { throw "cargo build hỏng ($LASTEXITCODE)" }
  Pop-Location
} finally {
  subst $drive /D | Out-Null
}
$out = "$TargetDir\$target\app"

# ── Gom thư mục ─────────────────────────────────────────────────────────
Say "gom stage\$name"
$dir = "stage\$name"
Remove-Item -Recurse -Force stage -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $dir | Out-Null
Copy-Item "$out\awecut.exe" $dir
Copy-Item "$env:FFMPEG_DIR\bin\*.dll" $dir
Copy-Item "$ortDir\lib\*.dll" $dir
$built = Get-ChildItem "$out\build\whisper-rs-sys-*\out\bin\ggml-cpu-x64.dll" |
  Sort-Object LastWriteTime -Descending | Select-Object -First 1
if (-not $built) { throw "whisper-rs-sys không cài ggml-cpu-x64.dll" }
Copy-Item "$($built.DirectoryName)\whisper.dll", "$($built.DirectoryName)\ggml*.dll" $dir
foreach ($module in "x64", "sandybridge", "haswell") {
  if (-not (Test-Path "$dir\ggml-cpu-$module.dll")) { throw "thiếu ggml-cpu-$module.dll" }
}
if (-not $BoVulkan -and -not (Test-Path "$dir\ggml-vulkan.dll")) { throw "thiếu ggml-vulkan.dll" }
Copy-Item LICENSE, THIRD_PARTY_NOTICES.md $dir
$crt = Get-ChildItem "$vs\VC\Redist\MSVC\*\x64\Microsoft.VC14*.CRT" -Directory |
  Sort-Object FullName -Descending | Select-Object -First 1
if (-not $crt) { throw "không thấy thư mục Visual C++ redistributable x64 trong $vs" }
$dumpbin = & $vswhere -latest -products * -find "VC\Tools\MSVC\**\bin\Host*\*\dumpbin.exe" | Select-Object -First 1
foreach ($pass in 1, 2) {
  foreach ($pe in Get-ChildItem $dir -File -Include *.exe, *.dll -Recurse) {
    foreach ($line in & $dumpbin /nologo /dependents $pe.FullName) {
      $dll = $line.Trim()
      if ($dll -match "\.dll$" -and (Test-Path "$($crt.FullName)\$dll") -and -not (Test-Path "$dir\$dll")) {
        Copy-Item "$($crt.FullName)\$dll" $dir
      }
    }
  }
}
Get-ChildItem $dir | Format-Table Name, Length

# ── Thử ─────────────────────────────────────────────────────────────────
Say "thử khói (--version, --smoke, --smoke-export)"
# Qua ssh, tiến trình không ở màn hình tương tác: cửa sổ lên được (--smoke) nhưng `--smoke-export` không tạo được
# swapchain (DXGI 0x887A0022). -KhoiMem: lỗi thử khói chỉ là cảnh báo, vẫn làm bộ cài; phải thử khói lại
# trong phiên có người đăng nhập màn hình trước khi phát bản.
try {
  & scripts/ci/smoke-windows.ps1 -Bundle $dir
  if (-not $?) { throw "thử khói hỏng" }
} catch {
  if (-not $KhoiMem) { throw }
  Write-Warning "THỬ KHÓI HỎNG (bỏ qua vì -KhoiMem): $_"
  "smoke-failed: $_" | Out-File -FilePath stage\THU-KHOI-HONG.txt
}

$sevenZip = "$env:ProgramFiles\7-Zip\7z.exe"
if (Test-Path $sevenZip) {
  Say "thử --version trên CPU Ivy Bridge giả lập (Intel SDE)"
  Fetch sde-win sde.tar.xz
  & $sevenZip x -y sde.tar.xz | Out-Null
  & $sevenZip x -y -osde sde.tar | Out-Null
  $sde = (Get-ChildItem sde -Recurse -Filter sde.exe | Select-Object -First 1).FullName
  & scripts/ci/smoke-windows.ps1 -Bundle $dir -Sde $sde
  if (-not $?) { throw "thử khói trên Ivy Bridge giả lập hỏng" }
} else {
  Write-Host "(bỏ thử trên Ivy Bridge giả lập: máy không có 7-Zip để mở Intel SDE)"
}

Say "quét lệnh CPU mới hơn AVX"
& $bash scripts/ci/isa-scan.sh "stage/$name"
if ($LASTEXITCODE -ne 0) { throw "quét lệnh CPU hỏng" }

# ── Bộ cài ──────────────────────────────────────────────────────────────
Say "Inno Setup"
& $iscc "/DVersion=$version" "/DArch=x64compatible" "/DSuffix=$arch" "/DStage=$root\$dir" "/DOut=$root\stage" assets\windows\concat.iss
if ($LASTEXITCODE -ne 0) { throw "Inno Setup hỏng ($LASTEXITCODE)" }
if (-not (Test-Path "stage\$name-setup.exe")) { throw "không có stage\$name-setup.exe" }

Say "WiX"
wix build -arch x64 -pdbtype none -d "Version=$version" -d "Root=$root" -d "Stage=$root\$dir" -o "stage\$name.msi" assets\windows\concat.wxs
if ($LASTEXITCODE -ne 0) { throw "WiX hỏng ($LASTEXITCODE)" }
if (-not (Test-Path "stage\$name.msi")) { throw "không có stage\$name.msi" }

Get-ChildItem stage -File | Format-Table Name, Length
Say "xong: stage\$name-setup.exe, stage\$name.msi (chưa ký Authenticode)"
