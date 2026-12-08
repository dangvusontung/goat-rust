# Bàn giao Become the GOAT · 06/12/2026
v1 · Lead GOAT · Chờ duyệt

## Cập nhật sau bản v1 ngày 06/12/2026

Đã sửa GAP1 bằng cách dùng chung seed khi chọn CLB và tạo sự nghiệp. Flutter hỗ trợ 14 vai trò hoặc tự chọn. App hiển thị lại lời bình Rust trong trận tương tác. Độ khớp giữa lời bình và hành động ở GAP2 còn cần kiểm tra. Cờ bàn thắng phản ánh sự kiện của đội.

[Xem nhật ký và kết quả kiểm tra](devlog/2026-12-06.md). Các mục bên dưới ghi lại bản v1 trước lần sửa này, kể cả kết quả thử APK.

## Tiêu chí trước triển khai (bắt buộc)
- AC1. Khởi tạo bằng bridge build từ nguồn hiện tại, giữ kiểm tra hash. Tạo, lưu/tải, chơi hết trận và qua mùa.
- AC2. Trước khi bấm thấy thuộc tính và độ khó từng phương án. Sau khi bấm thấy phút, lựa chọn, thành/bại, thay đổi điểm và lời bình Rust. Giữ lịch sử tới FT, xóa khi bắt đầu trận mới.
- AC3. Pha thất bại hoặc điểm không đổi vẫn được ghi. Đổi tab giữa trận rồi quay lại tiếp tục được. Cùng seed và thao tác cho cùng kết quả.

**Điều chỉnh AC2 sau chơi thử.** Seed 277005170, ST mặc định, tập thêm Finishing, pha đầu Lay it off thành công +6 nhưng lời bình nói đánh đầu ra ngoài. Pha rê tiếp theo lại tả cắt bóng. Bỏ lời bình và moments tự do trong trận tương tác, thay bằng tỷ số, bàn/thẻ theo cờ Rust và phong độ trước → sau ở FT. Auto vẫn dùng moments. Giữ tiếng Anh theo màn sự nghiệp. Nhật ký chỉ ở RAM, không đổi save hay RNG. Rời tab giữ trận, chặn thoát/lưu khi đang đá, khác quy ước tự đá trong CLIENT-IMPL §7.

## Phiên bản và chạy lại
Rust feature/web-auto-advance 5fec7b0 (ahead 1), Flutter main 0f8325b + cây làm việc. Có sẵn WIP task vai trò, web/assets và spike 004, các màn Flutter, asset, Flame, pubspec, test FRB, benchmark. Giữ nguyên, chưa commit. ~/goat-design và ~/goat-100k không có Git ở gốc.

- Rust chạy `cargo run -p goat-tui --bin goat-tui`, kiểm tra `./scripts/test.sh`, build `cargo build -p goat-bridge`.
- Trong ~/projects/flutter-rust/app chạy `flutter pub get`, `flutter test`, `flutter analyze`, `flutter test benchmark/career_test.dart`, `flutter run -d emulator-5554` (đổi ID theo flutter devices). Chrome dùng mock. Android debug x64 qua JDK 21, trong android chạy `./gradlew --offline :app:assembleDebug -Ptarget-platform=android-x64` nếu cache sẵn.
- Trước sửa, test/frb_bridge_test.dart ưu tiên rust/target/debug/deps, khác hướng dẫn README. SHA-256 đầu 242784e96509 trùng bản 100k. Ép GOAT_BRIDGE_LIB tới goat-rust/target/debug/libgoat_bridge.so (5fdf34ab7efa) gây lỗi hash −288706209 / 1006663269. Đã dùng bindings từ goat-rust/app/lib/src/rust, FRB 2.9.0 cả hai phía, test mặc định nguồn Rust. APK còn lỗi dlopen do Cargokit lấy tên package. Đổi package wrapper trong rust/Cargo.toml trùng stem goat_bridge. Hash FRB chỉ kiểm giao thức, cần build lại khi đổi luật.

## Vòng chơi và bằng chứng
| Bước | Mức xác minh và hệ quả |
|---|---|
| Tạo và tập | Bấm Android, chọn ST, thêm Finishing, Set routine → Advance week. Vị trí, CLB, seed, trọng tâm và tải tập là đầu vào thật. Chưa đo chênh tăng trưởng theo giáo án. Vai trò tùy chọn Rust chưa có ở Flutter. |
| Trận | Android và widget 390×844 với Rust thật. Test đổi Table → Match, 15 pha → FT → Table. Trước sửa chỉ có tên nút và lời bình bên dưới pha kế. |
| Hết mùa và chuyển | Test Dart–Rust, seed 44 không có đề nghị mùa 1, nhận HNK Kresovar cuối mùa 2, sang mùa 3 đúng CLB. Chưa bấm màn tổng kết/chuyển. |
| Giải nghệ | Bot Dart–Rust ở lại, tự đá, gọi retire tuổi 40. Chưa kiểm chứng giao diện cuối sự nghiệp hay tuổi giải nghệ tự nhiên. |
| Prototype | Widget bấm cả hai nhánh Flame và chơi lại. Chuyền ghi bàn, sút bị bắt, cố định như ~/goat-design/pha-bong.ink, không nối sự nghiệp. Spike 004 JS chạy node headless-check.js riêng. Chưa chơi TUI/web hay chạy bộ BMad. |

**Luật đọc từ nguồn.** crates/goat-match/src/contest.rs dùng chênh thuộc tính và độ khó, thể lực, tâm thế và RNG. Ví dụ minh họa khi có cả hai nút trong assets/beats.json, chuyền ngắn 62 đối độ khó 35 thuận hơn rê 40 đối 55. Với rê 80 và chuyền 35, đột phá thuận hơn. Đây không phải % thành công. crates/goat-core/src/state.rs cập nhật phong độ bằng 85% cũ + 15% điểm trận nếu điểm > 0. crates/goat-bridge/src/api.rs get_transfer_offers cần phong độ ≥55 và tuổi <34, vẫn có thể không có đề nghị. Flutter khó thấy liên hệ này. World, Money & Life còn là placeholder.

**Đo hồi quy.** Tải cùng save trước trận, lặp phương án đầu hai lần khớp chuỗi lựa chọn, thành/bại, điểm và tỷ số. So với luôn chọn cuối (tỷ số/điểm) ở seed 42 là 3–1/94 so với 2–0/100, 43 là 4–3/84 so với 3–2/71, 44 là 3–2/58 so với 1–3/16. Không suy ra chiến thuật tối ưu. Kiểm 200 log cũ có 100.000 seed riêng, đều tuổi 40 và 950 vòng. Bot cũ đếm mỗi playRound. Bot mới đếm nhánh có rating khác rỗng và SUSPENDED, kể cả điểm 0 (khác pc_season_matches). Seed 42/43/44 ra sân 920/917/920 trong 950 vòng mỗi lượt. Không ngoại suy sang bản cũ.

**Bản cuối.** Pixel 6 API 34, APK cài và APK giao trùng SHA-256 đầu 89e9bcdc243e. Chỉ có libgoat_bridge.so x64 (3ee44c54d047), trùng bản Gradle sau strip, nạp qua RustLib.init. Đã bấm Save, khởi động lại, Load Career, đá thắng 4–2, điểm 74, phong độ 50 → 53, vào trận sau sạch nhật ký. GIF ghép ảnh thật, lược các pha giữa. Rust qua 6 bước, Flutter 10/10, analyze sạch, benchmark 3/3. Chưa thử ARM, save đời cũ, mất tiến trình giữa trận hay đo riêng pha delta 0 trên UI.

## Quyết định và rủi ro
1. DEC1 đã làm phản hồi trong trận thật. Người chơi cân nhắc thuộc tính trước khi bấm và đối chiếu từng pha ở FT. Chi phí thấp, chưa chứng minh tăng chơi lại.
2. GAP1 cao × cao. Seed trên chọn Marlow Albion lại vào Ellsworth Albion. list_clubs dùng PICKER_WORLD_SEED, new_game dùng seed riêng. Ưu tiên cho chọn CLB theo đúng thế giới, thử đổi seed và đối chiếu tên, giải, sức mạnh khi vào sân.
3. GAP2 cao × cao. Pha 6′ đang cầm bóng vẫn có Jockey him và đội ghi bàn. Pha 84′ hai đội đều ghi bàn. Cờ là sự kiện trong khoảng mô phỏng, không chứng minh cầu thủ ghi bàn. Thử giới hạn lựa chọn theo quyền kiểm soát bóng ở một nhóm pha rồi ghép lời bình đúng hành động. Hoãn số 9 vì demo tách rời.

Giả thuyết H1. Lặp 15 pha, kết quả khó giải thích và mùa không có đề nghị có thể làm mất động lực. Mời 5 người chơi một trận, hỏi lại sau 10 phút, ghi số người nhớ đúng một lựa chọn và hệ quả, số tự tải lại thử nhánh khác. Mục tiêu thử nghiệm 4/5 nhớ, 3/5 chơi lại. Chưa có dữ liệu người chơi.
