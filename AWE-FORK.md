# AWE Cut: ghi chú fork

AWE Cut là fork "mềm" của [Concat](https://github.com/jub0t/Concat): chỉ đổi những gì người dùng nhìn thấy
và các địa chỉ server, còn tên crate, tên module và cấu trúc code giữ nguyên như Concat.
Nhờ vậy gộp bản mới từ Concat vẫn nhẹ. Đừng đổi tên crate `concat-*` hay package Cargo `concat` (vẫn `cargo run -p concat`);
riêng tệp chạy đã đổi thành `awecut`.

## Remote

| Remote | Địa chỉ | Dùng để |
|---|---|---|
| `origin` | `git@github.com:NamDuongARC/awe-cut.git` | repo AWE Cut (công khai, AGPL) |
| `upstream` | `https://github.com/jub0t/concat` | Concat gốc, chỉ để kéo bản mới |

## Những gì đã đổi

| Chỗ | Đổi thành | Tệp |
|---|---|---|
| Tiêu đề cửa sổ, tên trong exe Windows | AWE Cut | `ui/app.slint`, `concat/build.rs` |
| Chuỗi giao diện, 27 ngôn ngữ | "Concat" → "AWE Cut" (trừ vài chuỗi nói về dự án Concat) | `scripts/awe/rebrand_locales.py` |
| Icon | kéo cắt dải phim, cùng bảng màu với AWE Creative Studio; bản riêng cho cỡ 32 px trở xuống; bản có lề cho macOS | `assets/brand/awecut/*` (bản vẽ) → `scripts/awe/make_icon.py` → `assets/icons/*`, `assets/icons/mac/*`, `assets/concat_logo_512.png` |
| Kênh cập nhật | releases của `NamDuongARC/awe-cut` | `concat-host/src/updates.rs` |
| Link trang chủ, repo, ghi chú phát hành | repo AWE Cut | `concat/src/panes/start.rs` |
| Đăng nhập | tài khoản studio.awe.vn (chung với AWE Creative Studio): `HUB = "https://studio.awe.vn"`, client `awecut-desktop` (`awecut-android` để sẵn), Keychain `vn.awe.cut.hub`; nút tài khoản hiện lại | `concat-host/src/account.rs`, `ui/title-bar.slint`, `ui/app.slint` |
| Thư viện gói hiệu ứng (Concat Hub) | tắt khi Hub là studio.awe.vn, vì cloud AWE không có API gói; chỉ đồng bộ khi `CONCAT_HUB` trỏ tới một Concat Hub (`Hub::has_library`) | `studio/speech.rs` |
| Giọng đọc tiếng Việt (ElevenLabs) và phụ đề Scribe, trả bằng credit | xem mục "Tài khoản và credit" dưới đây | `concat-host/src/cloud.rs`, `concat-speech/src/tts.rs`, `concat-speech/src/scribe.rs`, `panes/account.rs`, `panes/speech.rs`, `panes/captions.rs` |
| Thư mục dữ liệu | `vn.awe.cut`, không chuyển dữ liệu của Concat sang | `concat-host/src/dirs.rs` |
| Thư mục dự án mặc định | `Desktop/AWE Cut` | `concat/src/panes/start.rs` |
| Tên tệp trong thư mục dự án | `awecut.json`, `project.awecut`, `awecut.lock`; dự án tạo trước đó giữ nguyên `concat.json`, `project.concat`, `concat.lock` và vẫn mở được. Dự án mới không mở được bằng AWE Cut 1.0.0 hay Concat. Nội dung tệp vẫn là định dạng của Concat | `concat-host/src/projects.rs`, `session.rs`, `lock.rs` |
| Tệp chạy | `awecut` (Windows `awecut.exe`), `[[bin]]` trong `src/crates/concat/Cargo.toml`; app id Linux `awecut` | `Cargo.toml`, `platform.rs` |
| Đóng gói | Mac `AWE Cut.app` (bundle id `vn.awe.cut`); Windows cài vào thư mục `awecut`, AppId/UpgradeCode mới; Linux gói `awecut`, `/opt/awecut`, `/usr/bin/awecut`; tệp phát hành `awecut-<ver>-…`; manifest trỏ releases của fork | `build-app.yml`, `release.yml`, `assets/windows/*`, `assets/linux/nfpm.yaml`, `assets/arch/PKGBUILD`, `flake.nix`, `scripts/models.py`, `scripts/ci/*` |
| Màn hình khởi động | bỏ thẻ link web, GitHub, Discord, Documentation, Report a problem; còn Keyboard shortcuts | `ui/start.slint` (`Links.desk`, `Links.news`) |
| Dòng build, nhật ký, tên MCP hiển thị, User-Agent, lời giới thiệu MCP gửi agent | AWE Cut | `machine.rs`, `concat-log`, `concat-mcp/protocol.rs`, `sysinfo.rs` |
| CI trên fork | smoke và quét lệnh CPU theo tên `awecut`, nhật ký Windows ở `vn.awe.cut`; bot CLA chỉ chạy trên repo Concat; bản phát hành không dựng APK, ghi chú phát hành nói AWE Cut và cảnh báo khi chưa ký | `scripts/ci/isa-allow.txt`, `smoke-windows.ps1`, `terms.yml`, `release.yml`, `.github/release-notes.sh` |
| Tiếng Việt khi xử lý lời nói | từ đệm (gợi ý, người dùng tự chọn cắt) và từ láy được giữ khi cắt chỗ nói lặp; từ không để cuối dòng phụ đề; từ dựa câu trước và từ móc câu khi chọn short. Mỗi chỗ là một mục `"vi"` thêm vào cuối bảng có sẵn, đánh dấu `AWE Cut:` | `concat-footage/src/fillers.rs` (`PHRASES`, `DOUBLED_VI`), `concat-speech/src/words.rs` (`LEANING`), `concat-footage/src/moments.rs` (`TONGUES`) |
| Whisper | thêm `large-v3-turbo-q5_0` (574 MB, không có trên mirror của Concat nên tải thẳng từ Hugging Face, ghim cùng commit); tiếng Việt được đưa trước một câu có tên phần mềm của AWE làm gợi ý (`glossary`) | `concat-speech/src/transcribe.rs` (`KNOWN_MODELS`, `glossary`), `models/manifest.toml`, `panes/settings.rs` (5 chấm cho turbo) |
| Tự hạ nhạc khi có lời | Âm thanh › "Tự hạ khi có lời" trên clip nhạc: nghe các clip khác (bộ dò giọng, dùng chung kho với Transcript), đặt keyframe âm lượng thấp hơn 12 dB dưới mỗi đoạn có lời, một bước hoàn tác. Phần lõi ở tệp riêng | `concat-footage/src/duck.rs`, `concat/src/studio/duck.rs`, `ui/inspector/awe-duck.slint`, một dòng mỗi tệp ở `config-pane.slint`, `seat.slint`, `editor.slint`, `lib.rs`, `studio.rs`, `publish.rs`; chuỗi `duck.*` trong 27 locale |
| Số phiên bản | dãy số riêng của AWE Cut, bắt đầu từ 1.0.0 (Nam chốt 23/12/2026); tag `awe-v<số>`. Bản 0.2.14 đầu tiên mang số của Concat. Gộp bản Concat mới thì giữ dòng `version` của AWE | `src/Cargo.toml` (`[workspace.package]`) |
| README | README của AWE Cut; README của Concat ở `README.concat.md` | |

Giữ nguyên có chủ ý:
- **Model AI** vẫn tải từ Hugging Face và mirror `jub0t/Concat` release `models-v1` (`concat-host/src/models.rs`).
  Khi phát hành rộng, nên dựng mirror riêng (workflow `models.yml`) để không dựa vào băng thông của Concat.
- **Thư viện âm thanh** vẫn từ `concatapp/assets` (hiển thị là "Concat sounds").
- **Concat API**: tên giao thức, `$id` của schema, tên server MCP `concat`, biến môi trường `CONCAT_*`.
- **Hướng dẫn, tài liệu** vẫn link tới concatapp.com.

## Tài khoản và credit (giai đoạn 3)

AWE Cut đăng nhập bằng tài khoản studio.awe.vn kiểu nhập mã (device code) của Concat. Đăng nhập rồi thì có thêm:

- **Giọng tiếng Việt (máy chủ AWE)**: họ giọng `Family::Cloud`, model id `elevenlabs-cloud`. Danh sách giọng lấy từ
  `GET /v1/elevenlabs/v1/voices` của cloud; mỗi giọng có số `i32` tính từ `voice_id` (FNV, từ 1.000.000.000) để
  nhớ giọng đã chọn giữa các lần mở. Đọc bằng `POST /v1/elevenlabs/v1/text-to-speech/{voice}/with-timestamps?output_format=pcm_24000`,
  model `eleven_v3`, `voice_settings.stability = 1.0` (giống Creative Studio), chữ dài thì cắt theo `maxChars` của bảng giá.
- **Scribe (máy chủ AWE)**: model phụ đề `scribe-cloud`. Âm thanh 16 kHz mono gửi dạng WAV qua
  `POST /v1/elevenlabs/v1/speech-to-text` (multipart, `model_id=scribe_v1`), mỗi lượt tối đa 8 phút, cắt ở chỗ lặng nhất.
  Chạy trong tiến trình chính (không qua tiến trình con như whisper) để app đọc được lỗi 402.
- **Giá và số dư**: bảng giá từ `GET /v1/price-list` (công khai), số dư từ `GET /v1/wallet`. Ước tính hiện ở dòng dưới
  ô chữ của sheet đọc giọng và ở tên model Scribe; số dư hiện trong menu tài khoản (làm mới mỗi lần mở menu).
- **Nạp credit**: cloud không có trang web nạp, nên làm như Creative Studio: menu tài khoản liệt kê các gói từ
  `GET /v1/topup/packages`; bấm một gói thì `POST /v1/topup/orders` (có `Idempotency-Key`) rồi mở `checkout_url` của PayOS
  trong trình duyệt. Lỗi của cloud (503 `TOPUP_DISABLED`, 409 quá nhiều đơn chờ...) hiện nguyên lời tiếng Việt của cloud.

Luật của cloud được giữ: không có khoá nhà cung cấp trong app; giá do cloud tính (app chỉ ước tính, đọc
`X-Awe-Price-Vnd`); mỗi lượt tốn tiền gửi `Idempotency-Key` = `awecut-{tts|stt}-{sha256 của model, giọng, tham số, chữ hoặc
tệp, số thứ tự đoạn}-{nonce của lượt}`. Nonce riêng cho từng lượt vì cloud không lưu kết quả: gửi lại đúng key cũ thì
nhận 409 `ALREADY_DONE` mà không có âm thanh. Mất kết nối thì gửi lại một lần với cùng key. Lỗi 402 báo bằng lời
(tiếng Việt khi giao diện tiếng Việt) và chỉ tới menu tài khoản để nạp; 401 thì hỏi lại `/api/app/v1/me`; 426 mở trang tải.
AWE Cut không gửi `X-Awe-App`, vì số phiên bản của nó khác Creative Studio và sẽ bị chặn 426 nhầm.

Chưa đăng nhập: không có model nào ở trên, mọi tính năng chạy trên máy vẫn như cũ.

Đã thử với cloud thật ngày 22/12/2026 (cloud bản `17f99eb`): Nam đăng nhập và đọc giọng tiếng Việt chạy tốt.

## Chưa làm

- Nạp credit chưa thử với PayOS thật; chưa có màn theo dõi đơn nạp (số dư chỉ cập nhật khi mở lại menu tài khoản
  hoặc sau một lượt đọc).
- Chuỗi giao diện mới chỉ có tiếng Anh và tiếng Việt; các ngôn ngữ khác đang để tiếng Anh.
- ~~Đóng gói chưa chạy thử trên CI~~: xong, xem mục "CI và phát hành" bên dưới.
  `maintainer` trong `nfpm.yaml` cố ý để `AWE`, không ghi email.
- ~~Lời giới thiệu MCP gửi agent (`concat-mcp`) vẫn nói "Concat"~~: xong.
- **Ký số Windows**: bản dựng trên máy đã ký Developer ID và công chứng cho Mac; Windows chưa có chứng chỉ Authenticode.
  Trên GitHub Actions (đang tắt) repo chưa có secret nào, nên bản Mac từ CI chỉ ký ad-hoc, chưa notarize
  (Gatekeeper chặn lần mở đầu), bản Windows không ký (SmartScreen cảnh báo, Smart App Control chặn).
  Cần: Apple Developer ID (`APPLE_CERTIFICATE_P12`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`,
  `APPLE_ID`, `APPLE_TEAM_ID`, `APPLE_APP_PASSWORD`) và chứng chỉ Authenticode
  (`WINDOWS_CERTIFICATE_PFX`, `WINDOWS_CERTIFICATE_PASSWORD`). Thêm vào secret của repo là workflow tự ký.
- Android và iOS (`android-native/`, package `app.concat.editor`, tệp `Concat-*.apk` trong `mobile.yml`).
- Công tắc "New effects from AWE Cut" trong Cài đặt không còn tác dụng (studio.awe.vn không có thư viện gói); nên ẩn.
- Các README dịch trong `docs/README.*.md` vẫn là của Concat.

## Dựng bản cài trên máy

GitHub Actions của repo đã tắt (hạn mức miễn phí không đủ, Nam quyết 22/12/2026). Bản cài dựng tay, ra `dist/`
(git bỏ qua). Các bước chép từ `build-app.yml`, nên khi sửa workflow thì sửa luôn script.

- **Mac Apple Silicon**: `scripts/awe/dung-mac.sh` trên máy Mac arm64 → `dist/awecut-<ver>-macos-arm64.dmg`.
  Dựng FFmpeg LGPL (lần đầu), chạy `cargo build --profile app`, gói `.app`, ký Developer ID "Bao Dao Huu (4T32X5U9L9)"
  với hardened runtime, làm dmg, công chứng bằng khoá API ở `~/.awe-signing/notary.env` (dùng chung với Creative Studio),
  gắn vé, rồi thử khói trên `.app` và trên app trong dmg. `AWE_MAC_ADHOC=1` để ký tạm và bỏ công chứng.
  Cần brew `cmake pkgconf libvpx svt-av1 opus dav1d dylibbundler`.
  Trên macOS 27 + Xcode 27, proc-macro bị strip thì dyld không nạp được ("mis-aligned LINKEDIT string pool"), và
  rustc báo E0463 `can't find crate for zerocopy_derive/slint_macros`. Đây cũng là lỗi E0463 của profile `quick`.
  Script đặt `CARGO_PROFILE_APP_BUILD_OVERRIDE_STRIP=false`; với `cargo dev` đặt `CARGO_PROFILE_QUICK_BUILD_OVERRIDE_STRIP=false`.
  Lần dựng đầu mất ~16 phút trên M1 Pro.
- **Windows x64**: `scripts/awe/dung-win-winpc.sh [-KhoiMem]` trên Mac. Script gửi nhánh hiện tại sang WINPC bằng git bundle,
  chạy `scripts/awe/dung-win.ps1` ở `C:\Users\AWE\projects\awe-cut`, rồi kéo `-setup.exe` (Inno) và `.msi` (WiX) về `dist/`.
  WINPC đã cài sẵn LLVM (`C:\llvm`), Vulkan SDK (`C:\VulkanSDK`), Inno Setup 6 (theo người dùng), PowerShell 7, Rust 1.95.0.
  Target của cargo nằm ở `D:\awecut-target`, gắn thành ổ `T:` (subst). CMake dùng Ninja trong môi trường vcvars64,
  vì với CMake 4 thì đường dẫn tlog của MSBuild vượt 260 ký tự. Lần dựng đầu mất ~28 phút.
  Qua ssh, `--smoke-export` không tạo được swapchain (DXGI 0x887A0022, không có màn hình tương tác). `-KhoiMem` cho
  lỗi thử khói chỉ thành cảnh báo (`stage\THU-KHOI-HONG.txt`); phải thử khói lại trong phiên có người đăng nhập.
  Chưa ký Authenticode: chưa có chứng chỉ.
- Thử khói giả lập CPU cũ (Intel SDE) chỉ chạy khi WINPC có 7-Zip; hiện chưa cài nên bỏ qua.

## CI và phát hành (GitHub Actions, đang tắt)

- `build-app.yml` (chạy tay: `gh workflow run build-app.yml -R NamDuongARC/awe-cut --ref <nhánh>`) dựng
  4 bản: Mac arm64 (`.dmg`), Linux x86_64/aarch64 (`.deb`, `.rpm`, `.AppImage`, `.pkg.tar.zst`),
  Windows x86_64 (`-setup.exe` của Inno, `.msi` của WiX). Mỗi bản được mở thử (`--version`, `--smoke`,
  `--smoke-export`) trước khi tải lên. Artifact tên `awecut-<platform>-<arch>`, giữ trong lượt chạy.
  Một lượt mất khoảng 1–2 giờ.
- **Mac Intel tạm bỏ** (Nam duyệt ngày 22/12/2026). Lượt build đầu (run 51029258530), máy `macos-15-intel`
  hỏng ở bước "Codec libraries (macOS)": Homebrew không còn gói dựng sẵn (bottle) cho Intel, nên phải tự dựng
  khoảng 12 gói từ mã nguồn rồi hỏng ở `brew link`. Mac Intel lại là phần nhỏ người dùng và là máy chậm nhất
  (Concat phải dùng thin LTO riêng cho nó). Đã bỏ dòng ma trận, bước "ONNX Runtime (Intel macOS)",
  "Thin LTO (Intel macOS)", phần chép `libonnxruntime.dylib` nạp lười, dòng dmg x86_64 trong `scripts/models.py`
  và bảng tải trong `.github/release-notes.sh`. `scripts/ci/onnxruntime.sh` và `deps.lock` còn giữ mục
  `osx-x86_64` cho dễ gộp từ Concat.
  Muốn làm lại sau: dựng chéo `--target x86_64-apple-darwin` trên máy arm64 (`macos-15`), FFmpeg và thư viện codec
  dựng cho x86_64 (Homebrew Intel cài dưới `/usr/local` chạy qua Rosetta: `arch -x86_64 /usr/local/bin/brew`,
  hoặc tự dựng libvpx, svt-av1, opus, dav1d bằng `src/scripts/ffmpeg-macos.sh` với `-arch x86_64`), lấy lại
  ONNX Runtime 1.23.2 nạp lười như Concat; smoke test chạy qua Rosetta. Hoặc ghép một bản universal bằng `lipo`.
  Xem lại các bước đã bỏ trong lịch sử của `build-app.yml` (commit trước "drop the Intel Mac").
- Thiếu secret ký số thì bước ký tự bỏ qua (Mac ký ad-hoc, Windows không ký), không làm đỏ build.
- `release.yml` chạy khi push tag `v*` khớp version trong `src/Cargo.toml` (`v0.2.14` hoặc `v0.2.14-<hậu tố>`),
  chạy `ci.yml` rồi `build-app.yml`, và tạo **bản nháp** GitHub Release; người duyệt bấm Publish.
  Tag có gạch nối là pre-release, trình cập nhật trong app bỏ qua. Repo fork đã mang sẵn các tag `v0.2.x`
  của Concat, nên tag của AWE Cut phải khác chúng.
- Android (`mobile.yml`) vẫn là app Concat, không dựng trong bản phát hành (biến repo `AWE_ANDROID=true` để bật lại).

## Gộp bản mới từ Concat

```sh
git fetch upstream
git switch main
git merge upstream/main
```

Khi xung đột ở `src/crates/concat/locales/*.json`, lấy bản của upstream rồi chạy lại script:

```sh
git checkout --theirs src/crates/concat/locales/
python3 scripts/awe/rebrand_locales.py
python3 scripts/awe/rebrand_locales.py --check
```

Xung đột ở các tệp code trong bảng trên thì giữ phần AWE (tên, địa chỉ). Icon xung đột thì chạy lại
`python3 scripts/awe/make_icon.py`. Sau đó `cd src && cargo test -p concat-host -p concat-log` và mở app thử.

## Giấy phép

Toàn bộ là AGPL-3.0-or-later. Mọi thay đổi phát hành ra ngoài phải được push lên repo công khai này.
Không gộp code đóng của AWE (Creative Studio, cloud credit) vào cùng chương trình: chỉ gọi qua MCP hoặc JSON-RPC.
