<p align="center">
  <img src="assets/icons/concat_logo_256.png" alt="AWE Cut" width="100" />
</p>

<h1 align="center">AWE Cut</h1>
<h3 align="center">Phần mềm dựng video có AI của Trường Thiết Kế và Công Nghệ AWE, dựa trên Concat.</h3>

> **AWE Cut là một fork của [Concat](https://github.com/jub0t/Concat)**, trình dựng video mã nguồn mở của Jareer Abdullah.
> AWE Cut không phải bản chính thức của Concat, và dự án Concat không làm ra, không bảo trợ hay bảo trì AWE Cut.
> "Concat" và logo Concat là nhãn hiệu của chủ dự án Concat ([TRADEMARK.md](TRADEMARK.md)).

## AWE Cut là gì

Một trình dựng video chạy hoàn toàn trên máy (macOS, Windows, Linux): cắt ghép nhiều track, phụ đề tự động bằng Whisper,
đọc giọng (TTS), tách nền, keyframe, hiệu ứng, xuất H.264/HEVC/AV1 tới 4K. Có sẵn máy chủ MCP (`concat --mcp`)
để Claude và các agent AI khác dựng video, và API JSON-RPC cho script.

AWE Cut là bộ máy dựng cho các công cụ video AI của AWE (Creative Studio, kênh video của MKT, khoá Sản xuất video AI).
Phần AI chạy trên cloud của AWE nằm ở Creative Studio, là chương trình riêng, gọi AWE Cut qua MCP hoặc JSON-RPC.

## Khác gì Concat

- Tên, icon và tiêu đề cửa sổ là AWE Cut (icon hiện là bản tạm).
- Bản cập nhật lấy từ [releases của repo này](https://github.com/NamDuongARC/awe-cut/releases), không lấy từ Concat.
- Tắt đăng nhập Concat Hub và thư viện hiệu ứng tải từ Hub: đó là dịch vụ riêng của dự án Concat.
- Dữ liệu và cài đặt nằm ở thư mục `vn.awe.cut`, tách khỏi Concat nếu máy cài cả hai.
- Dự án mới mặc định lưu ở `Desktop/AWE Cut`.

Model AI vẫn tải từ nơi Concat chỉ định (Hugging Face và bản mirror của Concat trên GitHub). Hướng dẫn và tài liệu API
vẫn là của Concat tại [concatapp.com](https://concatapp.com/docs), vì bộ máy vẫn là bộ máy của Concat.

Danh sách thay đổi, cách gộp bản mới từ Concat và các script đổi tên nằm ở [AWE-FORK.md](AWE-FORK.md).

## Build từ mã nguồn

Cần Rust 1.93 trở lên, thư viện phát triển FFmpeg 7+, cmake và trình biên dịch C++ (macOS: `brew install ffmpeg`).

```sh
cd src
cargo run -p concat          # mở cửa sổ AWE Cut
cargo build --profile app -p concat   # bản build để phát hành
cargo test
```

Chi tiết build cho Windows và Linux: [README.concat.md](README.concat.md#build-from-source) và [CONTRIBUTING.md](CONTRIBUTING.md).

## Giấy phép

AWE Cut là phần mềm tự do theo **[GNU AGPL-3.0-or-later](LICENSE)**, cả phần code của Concat lẫn phần AWE sửa và thêm.
Ai nhận AWE Cut hoặc dùng nó qua mạng đều có quyền lấy toàn bộ mã nguồn tại repo này.

Các tệp [LICENSE-FREE.md](LICENSE-FREE.md) và [LICENSE-COMMERCIAL.md](LICENSE-COMMERCIAL.md) là những lựa chọn giấy phép
mà chủ dự án Concat đưa ra cho code của Concat. AWE không đưa ra các giấy phép đó cho AWE Cut: phần AWE thay đổi chỉ theo AGPL.

Phần mềm, font và model của bên thứ ba giữ giấy phép riêng: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

README gốc của Concat: [README.concat.md](README.concat.md).
