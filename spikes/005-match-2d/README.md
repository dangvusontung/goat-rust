Mở index.html trực tiếp trong trình duyệt. Bản thử độc lập tính đến lần chọn tiếp theo hoặc hết trận ở bước 0,2 giây, nội suy khi phát. Hai đội 4-3-3 tự chơi. Lọc việt vị khi chọn người nhận. Thủ môn cứu thua theo xác suất, chưa có va chạm cơ thể, thể lực, thẻ phạt, thay người hay bù giờ.

Nút Thử pha #10 mở pha luyện 7 giây. Chọn chạy sâu hoặc lùi, bấm lại một nhánh để phát từ đầu, hoặc Chọn lại để dừng ở đầu pha. Có tua và tốc độ 0.5×. Đổi tên #10 cạnh ★ trong phiên. Trận 90′ quay về trận đang chơi. Pha luyện dùng đội hình cố định, seed 52, điều chỉnh kèm người và ưu tiên chuyền cho #10 khi đường chuyền thoáng. Tính lại toàn pha sau mỗi lựa chọn. Lời tổng kết viết riêng cho hai kết quả. Chạy node test.cjs để kiểm tra.

Mặc định mở trận tương tác ở 30×. Khi đồng đội có bóng và #10 ở gần trung vệ, còn đứng đúng luật, trận có thể dừng để chọn chạy sâu hoặc lùi. Hai lần chọn chạy chỗ cách nhau ít nhất 8 phút. Tốc độ tối đa 1× trong 3 giây trước và 8 giây sau. Đồng đội tự chọn người nhận bóng. Đến pha chọn và thanh tua không vượt qua câu hỏi đang chờ. Chọn lại quay về quyết định gần nhất tại thời điểm đang xem và bỏ lịch sử sau đó. Mỗi lần tính lại dùng seed và các lựa chọn trước đó, chỉ giữ trong bộ nhớ.

Khi #10 nhận hoặc đoạt bóng trong trận, chọn đồng đội đúng luật trong 50 m bằng tên hoặc chạm sân rồi xác nhận Chuyền. Rê tối đa 2 giây theo hướng đã chọn rồi quyết định tiếp nếu còn bóng. Sút đến 35 m khi góc cho phép. Trên 25 m hiện Sút xa. Độ phân tán tăng theo cự ly. Giao bóng tự động. Bật AI xử lý khi có bóng để chỉ chọn chạy chỗ. Rust giữ nguyên trạng thái khi chờ, chỉ dựng lại lịch sử khi chọn lại. Chọn lại tắt tự động.

↗ cạnh tên cho biết có điểm chọc khe. Chạm người nhận để xem đường xanh tới vòng tròn và đường chạy nét đứt, rồi bấm Chọc khe. Chọn điểm trống 6–14 m phía trước người nhận, giới hạn đường bóng 50 m. Đối thủ có thể đuổi tới điểm đón hoặc cắt bóng.

1–2 cạnh tên cho phép bật tường với cầu thủ sân cách 3–22 m. Nét hồng đứt là đường chạy của #10, nét hồng liền là bóng trả về ô vuông. Đồng đội giữ bóng nếu lúc nhận đường trả bị khóa hoặc #10 việt vị. Cả hai lượt chuyền đều có thể bị cắt.

Khi dừng ở lượt của #10, chạm khoảng trống trước rồi chọn hành động cạnh điểm đó. Chạy tối đa 4,4 giây hoặc rê 2 giây về phía đích. Chuyền đến điểm trong 50 m cho đồng đội hợp lệ gần điểm nhất trong 18 m. Chạm tên đồng đội vẫn chọn người nhận như trước. Hủy bằng Esc hoặc Hủy. Mô phỏng chạy trong goat-match qua WebAssembly. JavaScript vẽ sân và xử lý thao tác.

## Build và kiểm tra

Giữ index.html, adapter.js và pitch-wasm.js cùng thư mục để mở ngoại tuyến qua file://. Sau khi sửa Rust, chạy từ thư mục này:

```sh
rustup target add wasm32-unknown-unknown
bash build.sh
cargo test -p goat-match --lib
node test.cjs
```

build.sh dùng Python 3 đóng gói module WASM vào pitch-wasm.js. Không chỉnh tay file sinh. Không cần server, npm hoặc wasm-bindgen CLI.

goat_match::pitch2d::Match::new(seed, interactive, drill) tạo phiên. drill là None cho trận dài, Some(true/false) cho bài chạy sâu/lùi. advance(None) trả các khung hình mới, sự kiện và câu hỏi đang chờ. point_options(x,y) tra lựa chọn hợp lệ tại tọa độ mét, không đổi trạng thái. advance(Some(&pick)) kiểm tra lại lựa chọn trước khi chạy tiếp. examples/pitch_web.rs chuyển yêu cầu JSON sang API này. Mỗi phiên dùng một WebAssembly.Instance. Chọn lại tạo phiên mới với seed và các quyết định trước đó. Dữ liệu không lưu qua lần tải trang. Module giữ số thực và RNG riêng của bản thử, chưa nối hệ thống sự nghiệp, save hoặc Flutter.

Trận dài có phát bóng sau sút chệch, phạt góc khi thủ môn đẩy bóng ra, ném biên sau phá bóng gần biên và đá phạt hoặc phạt đền sau tranh chấp. Core lấy mẫu các pha phá bóng và phạm lỗi, đặt lại vị trí ngay. Frame.dead đếm số nhịp còn lại trong 8 giây chuẩn bị, đồng hồ trận vẫn chạy. AI thực hiện, kể cả #10. Hết hiệp có thể cắt ngắn pha. Xem lại qua danh sách pha nổi bật.
