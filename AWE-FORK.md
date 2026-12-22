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
| Icon | bản tạm, chữ AWE CUT trên nền teal #008b88 | `scripts/awe/make_icon.py` → `assets/icons/*`, `assets/concat_logo_512.png` |
| Kênh cập nhật | releases của `NamDuongARC/awe-cut` | `concat-host/src/updates.rs` |
| Link trang chủ, repo, ghi chú phát hành | repo AWE Cut | `concat/src/panes/start.rs` |
| Đăng nhập | tài khoản studio.awe.vn (chung với AWE Creative Studio): `HUB = "https://studio.awe.vn"`, client `awecut-desktop` (`awecut-android` để sẵn), Keychain `vn.awe.cut.hub`; nút tài khoản hiện lại | `concat-host/src/account.rs`, `ui/title-bar.slint`, `ui/app.slint` |
| Thư viện gói hiệu ứng (Concat Hub) | tắt khi Hub là studio.awe.vn, vì cloud AWE không có API gói; chỉ đồng bộ khi `CONCAT_HUB` trỏ tới một Concat Hub (`Hub::has_library`) | `studio/speech.rs` |
| Giọng đọc tiếng Việt (ElevenLabs) và phụ đề Scribe, trả bằng credit | xem mục "Tài khoản và credit" dưới đây | `concat-host/src/cloud.rs`, `concat-speech/src/tts.rs`, `concat-speech/src/scribe.rs`, `panes/account.rs`, `panes/speech.rs`, `panes/captions.rs` |
| Thư mục dữ liệu | `vn.awe.cut`, không chuyển dữ liệu của Concat sang | `concat-host/src/dirs.rs` |
| Thư mục dự án mặc định | `Desktop/AWE Cut` | `concat/src/panes/start.rs` |
| Tệp chạy | `awecut` (Windows `awecut.exe`), `[[bin]]` trong `src/crates/concat/Cargo.toml`; app id Linux `awecut` | `Cargo.toml`, `platform.rs` |
| Đóng gói | Mac `AWE Cut.app` (bundle id `vn.awe.cut`); Windows cài vào thư mục `awecut`, AppId/UpgradeCode mới; Linux gói `awecut`, `/opt/awecut`, `/usr/bin/awecut`; tệp phát hành `awecut-<ver>-…`; manifest trỏ releases của fork | `build-app.yml`, `release.yml`, `assets/windows/*`, `assets/linux/nfpm.yaml`, `assets/arch/PKGBUILD`, `flake.nix`, `scripts/models.py`, `scripts/ci/*` |
| Màn hình khởi động | bỏ thẻ link web, GitHub, Discord, Documentation, Report a problem; còn Keyboard shortcuts | `ui/start.slint` (`Links.desk`, `Links.news`) |
| Dòng build, nhật ký, tên MCP hiển thị, User-Agent | AWE Cut | `machine.rs`, `concat-log`, `concat-mcp/protocol.rs`, `sysinfo.rs` |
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

## Chưa làm

- Nạp credit chưa thử với PayOS thật; chưa có màn theo dõi đơn nạp (số dư chỉ cập nhật khi mở lại menu tài khoản
  hoặc sau một lượt đọc).
- Các route đăng nhập thiết bị (`/api/auth/device/*`, `/api/app/v1/me`, `/api/app/v1/sign-out`) đã viết ở repo cloud
  (commit `36578d9`) nhưng chưa deploy lên studio.awe.vn lúc viết (trả 404): đăng nhập thật và một lượt đọc giọng
  tiếng Việt chưa thử, mới có test với cloud giả.
- Chuỗi giao diện mới chỉ có tiếng Anh và tiếng Việt; các ngôn ngữ khác đang để tiếng Anh.

- Đóng gói đã đổi tên nhưng **chưa chạy thử trên CI**: lần phát hành đầu cần chạy `build-app.yml` và sửa lỗi nếu có.
  `maintainer` trong `nfpm.yaml` đang để `AWE`, chưa có email.
- `docs/MCP.md` đã đổi đường dẫn; lời giới thiệu MCP gửi agent (`concat-mcp`) vẫn nói "Concat".
- Android và iOS (`android-native/`, package `app.concat.editor`, tệp `Concat-*.apk` trong `mobile.yml`).
- Công tắc "New effects from AWE Cut" trong Cài đặt không còn tác dụng (studio.awe.vn không có thư viện gói); nên ẩn.
- Icon thật do nhóm thiết kế vẽ.
- Các README dịch trong `docs/README.*.md` vẫn là của Concat.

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
