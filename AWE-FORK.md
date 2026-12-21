# AWE Cut: ghi chú fork

AWE Cut là fork "mềm" của [Concat](https://github.com/jub0t/Concat): chỉ đổi những gì người dùng nhìn thấy
và các địa chỉ server, còn tên crate, tên module và cấu trúc code giữ nguyên như Concat.
Nhờ vậy gộp bản mới từ Concat vẫn nhẹ. Đừng đổi tên crate `concat-*` hay binary `concat`.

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
| Concat Hub (đăng nhập, gói hiệu ứng) | tắt; nút tài khoản ẩn | `concat-host/src/account.rs`, `ui/title-bar.slint`, `studio/speech.rs` |
| Thư mục dữ liệu | `vn.awe.cut`, không chuyển dữ liệu của Concat sang | `concat-host/src/dirs.rs` |
| Thư mục dự án mặc định | `Desktop/AWE Cut` | `concat/src/panes/start.rs` |
| Màn hình khởi động | bỏ thẻ link web, GitHub, Discord, Documentation, Report a problem; còn Keyboard shortcuts | `ui/start.slint` (`Links.desk`, `Links.news`) |
| Dòng build, nhật ký, tên MCP hiển thị, User-Agent | AWE Cut | `machine.rs`, `concat-log`, `concat-mcp/protocol.rs`, `sysinfo.rs` |
| README | README của AWE Cut; README của Concat ở `README.concat.md` | |

Giữ nguyên có chủ ý:
- **Model AI** vẫn tải từ Hugging Face và mirror `jub0t/Concat` release `models-v1` (`concat-host/src/models.rs`).
  Khi phát hành rộng, nên dựng mirror riêng (workflow `models.yml`) để không dựa vào băng thông của Concat.
- **Thư viện âm thanh** vẫn từ `concatapp/assets` (hiển thị là "Concat sounds").
- **Concat API**: tên giao thức, `$id` của schema, tên server MCP `concat`, biến môi trường `CONCAT_*`.
- **Hướng dẫn, tài liệu** vẫn link tới concatapp.com.

## Chưa làm

- Đóng gói và phát hành: `.github/workflows/build-app.yml` (Info.plist macOS: tên, bundle id, mô tả micro),
  `assets/windows/concat.iss` + `concat.wxs`, `assets/linux/nfpm.yaml`, `flake.nix`. Tên tệp release phải
  khớp với cách `updates.rs` đọc manifest thì cập nhật trong app mới chạy.
- Android và iOS (`android-native/`, package `app.concat.editor`).
- Công tắc "New effects from AWE Cut" trong Cài đặt không còn tác dụng khi Hub tắt; nên ẩn.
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
