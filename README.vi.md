<p align="center"><img src="packaging/linux/deskzoo.svg" width="112" alt="DeskZoo"></p>

<h1 align="center">DeskZoo</h1>

<p align="center"><a href="README.md">English</a> · Tiếng Việt</p>

<p align="center">Thú cưng sống trên desktop của bạn. Tự vẽ, tự thêm.<br>
<em>A desktop pet overlay for Windows and Linux X11, with your own sprites.</em></p>

DeskZoo là bản fork của [Khoai Fish](https://github.com/khoai-tay-lab/khoai-fish), giấy phép [MIT](LICENSE). App viết bằng Rust, chạy dưới dạng lớp phủ trong suốt. Cài mới sẽ **chưa có con nào**, bạn tự thêm.

<p align="center"><img src="docs/demo.gif" width="640" alt="Mèo, chó và thỏ đi lại trên desktop, một con bị nhấc lên và mang đi"></p>
<p align="center"><sub>Dựng từ chính bộ mô phỏng và hình thú của app, trên một desktop giả. Thú nghỉ, đi lại, và có thể bị nhấc lên rồi thả xuống.</sub></p>

## Cửa sổ cài đặt

<p align="center"><img src="docs/ui-pets.png" width="720" alt="Trang Thú có xem trước trực tiếp"></p>
<p align="center"><img src="docs/ui-actions.png" width="720" alt="Chỉnh hành động của thú"></p>

## Tính năng

- **Sáu thú có sẵn:** mèo, chó, thỏ, cáo, heo và hamster, thêm bằng một cú bấm từ thư viện thú.
- Thêm thú từ một ảnh PNG, mỗi hàng là một hành động (**hình ảnh hiện chỉ hiển thị trên Windows**).
- Sửa hành động, tốc độ khung, chiều cao hiển thị ngay trong cửa sổ cài đặt.
- Phản ứng với chuột và thức ăn, sống theo folder và cửa sổ đang mở.
- Thú ghép từ ký tự cho ai không muốn vẽ, và ba kiểu có sẵn trong mã nguồn: cá, trang trại, thú cưng.

## Chạy

Build từ mã nguồn (cần Rust bản stable mới):

```sh
cargo build --release
```

File chạy nằm trong `target/release/`:

- `deskzoo-ui`: cửa sổ cài đặt (tiếng Việt và tiếng Anh).
- `deskzoo --daemon`: chạy thú trên màn hình.

Trên Ubuntu/Debian cần thêm:

```sh
sudo apt-get install -y libx11-dev libxrender-dev libxfixes-dev libgtk-3-dev \
  libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev
```

Linux yêu cầu phiên **X11** có compositor. Wayland và XWayland không được hỗ trợ.

## Thêm thú từ ảnh

1. Chuẩn bị PNG nền trong suốt, con vật quay mặt sang **phải**, chân chạm đáy khung.
2. Xếp mỗi hành động trên một hàng, các khung đều nhau từ trái sang.
3. Đặt tên theo cỡ khung, ví dụ `meo_16x12.png`. Không ghi cỡ thì khung được coi là hình vuông.
4. Trong `deskzoo-ui`, bấm **Thêm thú (PNG)**, rồi **Lưu & Áp dụng**.

Ba hàng đầu được đặt tên `walk`, `sit`, `sleep`, các hàng sau là `action3`, `action4`… Muốn thử ngay thì dùng [`cat_16x12.png`](assets/examples/cat_16x12.png) và [`cat5_16x12.png`](assets/examples/cat5_16x12.png).

Giới hạn: khung tối đa 128×128 px, cả tấm tối đa 2048×2048 px.

### Hành động

Mỗi thú có một file `pets/<tên thư mục>/pet.json` cạnh file cấu hình:

```json
{
  "frame": [16, 12],
  "height": 60,
  "faces_left": false,
  "actions": {
    "walk": { "row": 0, "frames": 2, "fps": 7, "moving": true, "weight": 4, "seconds": 5 },
    "sit":  { "row": 1, "frames": 1 },
    "eat":  { "row": 3, "frames": 2, "fps": 3, "when": "food" }
  }
}
```

| Trường | Ý nghĩa |
|---|---|
| `row`, `frames`, `fps` | Hàng trong ảnh, số khung, tốc độ |
| `moving` | Con vật vẫn di chuyển khi làm hành động này |
| `weight`, `seconds` | Thời gian mỗi vòng là `weight × seconds` |
| `when` | `cursor`, `food`, `click` hoặc `held`; bỏ trống thì chạy theo lịch |
| `height` | Chiều cao trên màn hình (px); bỏ trống thì tự chọn |

Thêm hành động bằng ảnh một hàng qua nút **Thêm hành động (PNG)**. Đổi tên thú trong UI không làm mất hình.

## Tắt app

Bấm chuột phải vào biểu tượng DeskZoo ở khay hệ thống (cạnh đồng hồ) rồi chọn **Thoát**. Menu này cũng mở cửa sổ cài đặt. Nếu không thấy biểu tượng, bấm mũi tên **^** để hiện các biểu tượng ẩn. Cũng có thể chạy `deskzoo.exe --stop` hoặc dùng nút dừng trong cửa sổ cài đặt.

## Chơi với thú

Bấm giữ vào thú để nhấc lên, kéo đi bất cứ đâu trên màn hình rồi thả ra. Bấm nhanh một cái thì thú nhảy lên. Muốn thú có phản ứng riêng thì dùng các kiểu `click` và `held` ở trên. Chuột chỉ bị giữ lại khi con trỏ nằm trên thú, các chỗ khác thì bấm xuyên qua tới ứng dụng như bình thường.

## Dữ liệu

| | Windows | Linux |
|---|---|---|
| Cấu hình và thú | `%APPDATA%\deskzoo\` | `~/.config/deskzoo/` |
| Trạng thái | `%LOCALAPPDATA%\deskzoo\state.json` | `~/.local/state/deskzoo/state.json` |

## Tuỳ chọn dòng lệnh

```sh
deskzoo --daemon [--config PATH] [--species PATH] [--debug-windows]
deskzoo --stop
```

`--species` nạp danh sách loài từ file (ví dụ `assets/themes/farm.json`) và **bỏ qua** danh sách trong cửa sổ cài đặt.

## Chưa có

- Hình ảnh thú trên lớp phủ Linux.
- Sự kiện ngoài chuột và thức ăn.
- Tự cập nhật (đã tắt).

## Phát triển

```sh
cargo test
```
