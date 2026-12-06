# Sáu dự án mã nguồn mở và khả năng ứng dụng trong GOAT

06/12/2026 · Khảo sát mã và tài liệu, chưa tích hợp. Rust 5fec7b0 cùng thay đổi cục bộ, Flutter ở ../flutter-rust/app. Chỉ Flame có trong hai lockfile. Flutter 3.44.8, ràng buộc Dart ^3.12.2, rustc 1.97.1. Đáp ứng mức SDK tối thiểu chưa chứng minh giải được toàn bộ phụ thuộc hay build trên thiết bị.

## Phục vụ quyết định sự nghiệp mùa đầu

[Open Football](https://github.com/ZOXEXIVO/open-football) · Apache-2.0 · tham khảo, không nhúng engine. Các điểm đọc tại revision 6c474208:

- [Chọn đội hình](https://github.com/ZOXEXIVO/open-football/blob/6c47420800a228a0ffcb6c79d6630c27c5f3a83b/src/core/src/match/squad/selection/competitive.rs). Đề xuất GOAT xét từng ô đội hình, độ hợp vai và người cạnh tranh. Thử cặp đã tập chung bằng cách so hai đội hình hợp lệ. HLV giải thích vì sao chọn hoặc từ chối. Mỗi người chỉ chiếm một ô.
- [Chuyển nhượng](https://github.com/ZOXEXIVO/open-football/blob/6c47420800a228a0ffcb6c79d6630c27c5f3a83b/src/core/src/club/transfers/strategy.rs). Về sau dùng cùng nhu cầu đội hình để tìm vị trí thiếu người và phân biệt mượn với mua. Giữ lịch, thị trường và RNG của GOAT.
- [Thống kê giải](https://github.com/ZOXEXIVO/open-football/blob/6c47420800a228a0ffcb6c79d6630c27c5f3a83b/src/core/src/league/awards/appearances.rs). Dùng chung dữ liệu ra sân cho giải thưởng, thống kê mùa và Legacy. Phân biệt không ra sân với ra sân nhận điểm 0.

[Proptest](https://github.com/proptest-rs/proptest) · MIT hoặc Apache-2.0 · thêm vào dev-dependencies khi triển khai. Sinh seed và chuỗi lệnh hợp lệ theo trạng thái. Chạy lại từ đầu khi rút gọn, lưu seed cùng chuỗi tối giản thành ca hồi quy. Bắt đầu ở goat-save với lưu/tải giữa hai trận và so kết quả sau cùng chuỗi lệnh. Kiểm cả chốt mùa rồi giải nghệ không cộng đôi. Sau đó thêm ST → LM → LB và kiểm vai thực chơi. Giữ bài đối chứng Vision và mô phỏng dài.

## Hiển thị trên Flutter

[Flame](https://github.com/flame-engine/flame) · MIT · đã khóa 1.38.2. AttackGame trong lib/screens/attack_demo.dart là điểm tái sử dụng. ActiveBeatDto thiếu tọa độ, ID đồng đội, đường chạy và loại hành động. Bắt đầu bằng sơ đồ vùng sân. Đề xuất Rust xuất trạng thái trước/sau và các lựa chọn được phép nhìn thấy, Flutter nội suy hoạt ảnh và gửi lựa chọn về Rust. Tránh suy diễn từ chuỗi tiếng Anh hoặc vẽ lộ khe chuyền. Kiểm cùng seed và thao tác trên giao diện chữ/2D cho cùng kết quả, kể cả khi bỏ qua hoạt ảnh.

[FL Chart](https://github.com/imaNNeo/fl_chart) · MIT · [1.3.2](https://pub.dev/packages/fl_chart/versions/1.3.2) yêu cầu Dart ≥3.6.2, Flutter ≥3.27.4. Lưu bản tổng kết theo mùa trước khi reset bộ đếm trong goat-core, xuất qua bridge. Vẽ bàn và kiến tạo theo mùa. Phong độ cần chuỗi mẫu riêng theo tuần, không lấy điểm trận thay thế. Save cũ thiếu lịch sử hiển thị khoảng trống. Kiểm giải nghệ giữa mùa, không trùng bản ghi khi tải lại.

[DiceBear](https://github.com/dicebear/dicebear) · engine MIT, kiểm giấy phép từng bộ hình. Thử [dicebear_core](https://pub.dev/packages/dicebear_core) ở Flutter với style đóng gói cục bộ. Khóa phiên bản engine, style và tùy chọn. Seed ghép world_seed và mã cầu thủ bền vững, thêm thế hệ nếu tái sử dụng ID. Không dùng tên, CLB hay RNG mô phỏng. Chỉ tạo ảnh đang hiển thị, giới hạn cache. Kiểm offline, đổi CLB, tải save, cầu thủ tái sinh. Cùng seed giúp giữ mặt, không bảo đảm hai ID khác nhau có mặt khác nhau.

## Kiểm thử thiết bị

[Patrol](https://github.com/leancodepl/patrol) · Apache-2.0 · [4.12.0](https://pub.dev/packages/patrol/versions/4.12.0) yêu cầu Dart ≥3.8, Flutter ≥3.32. Giữ widget test và FRB test. Thử integration_test cho luồng trong app, thêm Patrol nếu cần điều khiển giao diện hệ điều hành. Khi đó ghim CLI tương thích, cấu hình native runner và build đúng thư viện Rust cho ABI máy thử. Dùng Key cho nút Flutter, cung cấp nút tương đương cho tương tác trên canvas. Kiểm tạo cầu thủ → đối chiếu CLB → đá hết trận → lưu → mở lại → tải → so CLB, điểm và lịch. Tách kiểm khởi động lạnh thành hai lượt chạy nếu cần.

Trước khi phân phối, rà soát giấy phép phụ thuộc, tài sản và thông báo bản quyền đi kèm. Các phép thử trên là đề xuất, chưa chạy.

## Giấy phép khi phát hành GOAT

Giấy phép mã nguồn của sáu dự án cho phép bán game và giữ mã nguồn GOAT riêng. Kết luận này chỉ áp dụng cho phần mã thuộc các giấy phép dưới đây. Đã kiểm tra giấy phép gốc và gói Flame 1.38.2 đang cài. Chưa kiểm kê toàn bộ phụ thuộc, tài sản hoặc nội dung bản phát hành.

| Dự án | Giấy phép mã nguồn | Cách áp dụng cho GOAT |
|---|---|---|
| [Flame](https://github.com/flame-engine/flame/blob/HEAD/LICENSE) | MIT | Kèm toàn văn giấy phép của gói 1.38.2, gồm Copyright (c) 2021 Blue Fire. Không cần logo trên màn mở game. |
| [FL Chart](https://github.com/imaNNeo/fl_chart/blob/HEAD/LICENSE) | MIT | Nếu tích hợp, lấy thông báo và giấy phép từ đúng phiên bản đóng gói. |
| [DiceBear](https://github.com/dicebear/dicebear/blob/HEAD/LICENSE) | MIT | Nếu đóng gói thư viện, giữ thông báo MIT. Kiểm tra quyền dùng bộ hình ngay cả khi chỉ xuất ảnh sẵn. |
| [Open Football](https://github.com/ZOXEXIVO/open-football/blob/HEAD/LICENSE) | Apache 2.0 | Chỉ học ý tưởng và tự viết độc lập thì không cần kèm giấy phép repo. Nếu đưa mã gốc hoặc bản sửa vào game, áp dụng nghĩa vụ phân phối bên dưới. |
| [Proptest](https://github.com/proptest-rs/proptest/blob/HEAD/proptest/Cargo.toml) | MIT hoặc Apache 2.0 | Có thể chọn MIT nếu phân phối. Dự kiến chỉ dùng để kiểm thử. |
| [Patrol](https://github.com/leancodepl/patrol/blob/HEAD/LICENSE) | Apache 2.0 | Kiểm tra cả thành phần native có đi kèm bản phát hành hay không. |

### Nghĩa vụ khi phân phối

- [MIT](https://opensource.org/license/mit) yêu cầu giữ thông báo bản quyền và cấp phép trong mọi bản sao hoặc phần đáng kể của mã. GOAT nên kèm nguyên văn tệp giấy phép, gồm cả phần miễn trừ trách nhiệm.
- [Apache 2.0, mục 4 và 6](https://www.apache.org/licenses/LICENSE-2.0) yêu cầu cung cấp bản giấy phép, đánh dấu rõ trong từng tệp đã sửa và giữ các thông báo liên quan trong mã nguồn phái sinh nếu phân phối mã nguồn. Nếu bản gốc có `NOTICE`, chuyển tiếp các ghi công liên quan ở nơi người nhận đọc được. Giấy phép không cấp quyền chung đối với thương hiệu.
- [Bộ hình DiceBear](https://www.dicebear.com/licenses/) có điều khoản riêng. Ưu tiên [CC0](https://creativecommons.org/publicdomain/zero/1.0/) nếu muốn dùng hình không cần ghi công. Với [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), ghi công tác giả, giữ các thông báo được cung cấp, dẫn nguồn và giấy phép, nêu thay đổi nếu có. Kiểm tra điều khoản riêng của các bộ hình khác.
- Công cụ chỉ dùng nội bộ thường không cần ghi trong game nếu không phân phối thành phần nào của công cụ. Kiểm tra bản build thực tế trước khi loại Proptest hoặc Patrol khỏi danh sách.

## Checklist trước khi phát hành GOAT

- [ ] Chốt phiên bản phát hành. Đối chiếu `Cargo.lock`, `pubspec.lock`, thư viện native và mã chép vào dự án với từng bản build. Liệt kê cả phụ thuộc gián tiếp được phân phối, kể cả mã liên kết tĩnh trong thư viện Rust.
- [ ] Lưu nguồn, phiên bản hoặc commit, giấy phép, chủ bản quyền và `NOTICE` của từng thành phần. Dùng tệp đi kèm phiên bản phát hành vì các liên kết HEAD ở trên có thể thay đổi.
- [ ] Kiểm kê riêng bộ hình, phông chữ, âm thanh, dữ liệu giải đấu, logo CLB và ảnh cầu thủ. Lưu bằng chứng quyền sử dụng thương mại và phân phối. Giấy phép engine Open Football không tự xác nhận các quyền này.
- [ ] Đóng gói giấy phép và ghi công để đọc offline. Đề xuất đặt ở **Cài đặt → Giấy phép nguồn mở** và thêm mục ghi công tài sản. Bổ sung thủ công phần Rust, native hoặc tài sản mà Flutter chưa liệt kê.
- [ ] Cài bản release từ APK/AAB hoặc bản iOS tương ứng. Tắt mạng, mở mục giấy phép, đối chiếu danh sách và toàn văn với hồ sơ đã lưu. Kiểm tra riêng Flame, thông báo Apache và ghi công bộ hình nếu có.
- [ ] Lưu kết quả kiểm tra theo mã bản build. Nếu thiếu thông báo hoặc chưa rõ quyền phân phối, xử lý, thay thế hoặc loại thành phần đó trước khi gửi lên cửa hàng.

## Cập nhật thử nghiệm Flame · 06/12/2026

Match → Play interactive hiển thị sơ đồ theo ActiveBeatDto.pitch_zone (0–4 từ khung thành nhà tới khung thành đối phương) và situation. Chấm ở tâm vùng chỉ nơi diễn ra pha. Thiếu vùng thì giữ giao diện chữ. Nút Flutter gửi lựa chọn về Rust. Cần build lại bridge cùng bindings mới.
