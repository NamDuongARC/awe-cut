#!/usr/bin/env bash
# Dựng bản cài AWE Cut cho Mac Apple Silicon ngay trên máy này, rồi để vào dist/:
#
#   scripts/awe/dung-mac.sh            # ký Developer ID, công chứng, gắn vé
#   AWE_MAC_ADHOC=1 scripts/awe/dung-mac.sh   # ký tạm (ad-hoc), không công chứng: thử nhanh
#
# Ra dist/awecut-<phiên bản>-macos-arm64.dmg. Các bước chép từ job macos-arm64 của
# .github/workflows/build-app.yml (workflow giữ nguyên để gộp Concat cho dễ; sửa ở đó thì sửa cả ở đây):
# FFmpeg LGPL dựng từ mã nguồn (src/scripts/ffmpeg-macos.sh), `cargo build --profile app`, gói .app,
# chép dylib vào Frameworks (dylibbundler), ký, làm dmg, công chứng, thử khói (scripts/ci/smoke-macos.sh).
#
# Cần: Xcode Command Line Tools; brew: cmake pkgconf libvpx svt-av1 opus dav1d dylibbundler;
# toolchain Rust theo src/rust-toolchain.toml (rustup tự tải).
# Ký: chứng chỉ "Developer ID Application: $MAC_IDENTITY" trong login keychain.
# Công chứng: khoá API App Store Connect ở ~/.awe-signing/notary.env (AWE_NOTARY_KEY=<đường dẫn .p8>,
# AWE_NOTARY_KEY_ID, AWE_NOTARY_ISSUER), dùng chung với AWE Creative Studio và AWE CAD. Không in giá trị khoá.
set -euo pipefail

MAC_IDENTITY="${MAC_IDENTITY:-Bao Dao Huu (4T32X5U9L9)}"
NOTARY_ENV="${NOTARY_ENV:-$HOME/.awe-signing/notary.env}"
ADHOC="${AWE_MAC_ADHOC:-0}"
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"

TARGET=aarch64-apple-darwin
ARCH=arm64
[ "$(uname -m)" = arm64 ] || { echo "✗ script này dựng bản arm64 trên Mac Apple Silicon" >&2; exit 1; }
VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' src/Cargo.toml | head -1)
DIST="$ROOT/dist"
WORK="$DIST/mac"
APP="$WORK/AWE Cut.app"
DMG="$DIST/awecut-$VERSION-macos-$ARCH.dmg"
say() { printf '\n▸ %s\n' "$*"; }

# ── Kiểm trước ─────────────────────────────────────────────────────────
say "kiểm công cụ"
missing=()
for tool in cmake pkgconf libvpx svt-av1 opus dav1d dylibbundler; do
  brew list --versions "$tool" >/dev/null 2>&1 || missing+=("$tool")
done
if [ ${#missing[@]} -gt 0 ]; then
  echo "✗ thiếu gói brew: ${missing[*]}  (brew install ${missing[*]})" >&2
  exit 1
fi
if [ "$ADHOC" != 1 ]; then
  security find-identity -v -p codesigning | grep -qF "Developer ID Application: $MAC_IDENTITY" \
    || { echo "✗ không có chứng chỉ 'Developer ID Application: $MAC_IDENTITY' (ký tạm: AWE_MAC_ADHOC=1)" >&2; exit 1; }
  [ -f "$NOTARY_ENV" ] || { echo "✗ thiếu $NOTARY_ENV (khoá API công chứng)" >&2; exit 1; }
fi

# Giống phần env của build-app.yml.
export MACOSX_DEPLOYMENT_TARGET=12.0
export GGML_NATIVE=OFF GGML_BACKEND_DL=OFF GGML_VULKAN=OFF GGML_CPU_ALL_VARIANTS=OFF
export GGML_AVX2=OFF GGML_FMA=OFF GGML_F16C=OFF GGML_BMI2=OFF

# ── FFmpeg ─────────────────────────────────────────────────────────────
# Dựng một lần; dựng lại khi xoá src/vendor/ffmpeg/macos hoặc khi AWE_FFMPEG_REBUILD=1.
FFMPEG="$ROOT/src/vendor/ffmpeg/macos"
if [ "${AWE_FFMPEG_REBUILD:-0}" = 1 ] || [ ! -f "$FFMPEG/lib/libavcodec.dylib" ]; then
  say "dựng FFmpeg LGPL (vài phút)"
  src/scripts/ffmpeg-macos.sh "$FFMPEG"
fi
export FFMPEG_DIR="$FFMPEG"
# Proc-macro (và build script) không strip: trên macOS 27 + Xcode 27, dylib proc-macro lớn bị strip ra
# "mis-aligned LINKEDIT string pool", dyld không nạp, rustc báo E0463 "can't find crate for `zerocopy_derive`"
# (cũng là lỗi E0463 slint_macros của profile quick). Chỉ là công cụ lúc dựng, không vào bản cài;
# tệp chạy awecut vẫn strip như profile app viết.
export CARGO_PROFILE_APP_BUILD_OVERRIDE_STRIP=false
# ggml hỏi `@available(macOS 15, *)`; dưới deployment target đó câu hỏi cần compiler-rt (xem build-app.yml).
export RUSTFLAGS="-C link-arg=$(xcrun clang --print-file-name=libclang_rt.osx.a)"

# ── Dựng ───────────────────────────────────────────────────────────────
say "cargo build --profile app ($TARGET, AWE Cut $VERSION; lần đầu mất cỡ một giờ)"
(cd src && cargo build --profile app -p concat --target "$TARGET")
BIN="$ROOT/src/target/$TARGET/app/awecut"
[ -x "$BIN" ] || { echo "✗ không thấy $BIN" >&2; exit 1; }

# ── Gói .app ───────────────────────────────────────────────────────────
say "gói $APP"
rm -rf "$WORK"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources" "$APP/Contents/Frameworks"
cp "$BIN" "$APP/Contents/MacOS/awecut"

iconset="$WORK/AWECut.iconset"
mkdir "$iconset"
icons=assets/icons/mac
cp "$icons/awecut_16.png" "$iconset/icon_16x16.png"
cp "$icons/awecut_32.png" "$iconset/icon_16x16@2x.png"
cp "$icons/awecut_32.png" "$iconset/icon_32x32.png"
cp "$icons/awecut_64.png" "$iconset/icon_32x32@2x.png"
cp "$icons/awecut_128.png" "$iconset/icon_128x128.png"
cp "$icons/awecut_256.png" "$iconset/icon_128x128@2x.png"
cp "$icons/awecut_256.png" "$iconset/icon_256x256.png"
cp "$icons/awecut_512.png" "$iconset/icon_256x256@2x.png"
cp "$icons/awecut_512.png" "$iconset/icon_512x512.png"
cp "$icons/awecut_1024.png" "$iconset/icon_512x512@2x.png"
iconutil -c icns "$iconset" -o "$APP/Contents/Resources/AWECut.icns"
rm -rf "$iconset"

cat > "$APP/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>AWE Cut</string>
  <key>CFBundleDisplayName</key><string>AWE Cut</string>
  <key>CFBundleIdentifier</key><string>vn.awe.cut</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleExecutable</key><string>awecut</string>
  <key>CFBundleIconFile</key><string>AWECut</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>${MACOSX_DEPLOYMENT_TARGET}</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
  <key>LSApplicationCategoryType</key><string>public.app-category.video</string>
  <key>NSHumanReadableCopyright</key><string>AGPL-3.0-or-later. See THIRD_PARTY_NOTICES.md.</string>
  <key>NSMicrophoneUsageDescription</key><string>AWE Cut records voiceovers from your microphone.</string>
</dict>
</plist>
PLIST

dylibbundler -od -b \
  -x "$APP/Contents/MacOS/awecut" \
  -d "$APP/Contents/Frameworks" \
  -p @executable_path/../Frameworks
if otool -L "$APP/Contents/MacOS/awecut" | grep -E '/opt/homebrew|/usr/local'; then
  echo "✗ tệp chạy còn nạp thư viện ngoài bundle" >&2; exit 1
fi
if otool -L "$APP/Contents/MacOS/awecut" | grep libonnxruntime; then
  echo "✗ tệp chạy nối ONNX Runtime lúc mở (#333)" >&2; exit 1
fi
scripts/ci/check-min-os.sh "$APP" "$MACOSX_DEPLOYMENT_TARGET"

# ── Ký ─────────────────────────────────────────────────────────────────
if [ "$ADHOC" = 1 ]; then
  say "ký tạm (ad-hoc)"
  codesign --force --deep -s - "$APP"
else
  IDENTITY="Developer ID Application: $MAC_IDENTITY"
  say "ký $IDENTITY, hardened runtime"
  # Frameworks trước, rồi tệp chạy, rồi bundle: mỗi chữ ký phủ phần bên dưới.
  find "$APP/Contents/Frameworks" -name '*.dylib' -exec \
    codesign --force --options runtime --timestamp -s "$IDENTITY" {} \;
  # Hardened runtime khoá micro nếu app không khai là có thu âm (giọng đọc).
  entitlements="$WORK/awecut.entitlements"
  printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>' \
    '<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">' \
    '<plist version="1.0"><dict><key>com.apple.security.device.audio-input</key><true/></dict></plist>' \
    > "$entitlements"
  codesign --force --options runtime --timestamp --entitlements "$entitlements" -s "$IDENTITY" "$APP/Contents/MacOS/awecut"
  codesign --force --options runtime --timestamp --entitlements "$entitlements" -s "$IDENTITY" "$APP"
  codesign --verify --deep --strict "$APP"
fi

# ── Thử khói bản .app ──────────────────────────────────────────────────
say "thử khói (--version, --smoke, --smoke-export)"
scripts/ci/smoke-macos.sh "$APP"

# ── dmg, công chứng ────────────────────────────────────────────────────
say "làm $DMG"
rm -f "$DMG"
for attempt in 1 2 3 4 5; do
  if hdiutil create -volname "AWE Cut" -srcfolder "$APP" -ov -format UDZO "$DMG" >/dev/null; then break; fi
  [ "$attempt" = 5 ] && { echo "✗ hdiutil không làm được dmg" >&2; exit 1; }
  sleep $((attempt * 5))
done

if [ "$ADHOC" != 1 ]; then
  codesign --force --timestamp -s "$IDENTITY" "$DMG"
  set -a
  # shellcheck disable=SC1090
  . "$NOTARY_ENV"
  set +a
  : "${AWE_NOTARY_KEY:?notary.env thiếu AWE_NOTARY_KEY}" "${AWE_NOTARY_KEY_ID:?}" "${AWE_NOTARY_ISSUER:?}"
  say "công chứng (Apple, vài phút)"
  xcrun notarytool submit "$DMG" --key "$AWE_NOTARY_KEY" --key-id "$AWE_NOTARY_KEY_ID" \
    --issuer "$AWE_NOTARY_ISSUER" --wait | tee "$WORK/notary.log"
  grep -q "status: Accepted" "$WORK/notary.log" || { echo "✗ Apple không nhận công chứng (xem $WORK/notary.log)" >&2; exit 1; }
  xcrun stapler staple "$DMG"
  xcrun stapler validate "$DMG"
  spctl -a -vvv -t open --context context:primary-signature "$DMG" 2>&1 || true
fi

# Thử lại từ chính dmg: gắn ổ, chạy khói trên app bên trong.
say "thử khói app trong dmg"
mnt=$(mktemp -d)
hdiutil attach -nobrowse -readonly -mountpoint "$mnt" "$DMG" >/dev/null
trap 'hdiutil detach -quiet "$mnt" 2>/dev/null || true' EXIT
scripts/ci/smoke-macos.sh "$mnt/AWE Cut.app"
[ "$ADHOC" = 1 ] || spctl -a -vvv -t exec "$mnt/AWE Cut.app"

ls -lh "$DMG"
echo "▸ xong: $DMG"
