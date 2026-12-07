# Thiết kế trận · 10, 14, 01

**Đề xuất SA, chưa triển khai.** Thử 15 phút trên TUI với tiền đạo trước. Đo Vision độc lập song song, sau đó thử một trận đá cánh cùng số 9. [10](REQ_MATCH.md) · [14](REQ_PLAYER.md) · [01](REQ_STORIES.md) · [Ca tích hợp X04](GAMEPLAY_REQUIREMENTS.md). Mục 07 ngừng ở mức tra cứu.

## Điểm nối với Rust

| Bằng chứng trên thư mục làm việc 06/12/2026 | Hệ quả thiết kế |
|---|---|
| [sim.rs](../crates/goat-match/src/sim.rs) và [live.rs](../crates/goat-match/src/live.rs) khác HEAD 5fec7b0. `resume` chạy đến lựa chọn hoặc phút 90. `react` có phản ứng cùng phút. | Chốt bản nguồn tái hiện được trước. Tách bước tiến khỏi vòng tự chạy trong bản thử. Giữ nguyên đường gọi hiện hành đến khi duyệt tích hợp. |
| [goat-match](../crates/goat-match/Cargo.toml) dùng goat-core, goat-fixed, goat-rng. Pitch chưa mô hình hóa riêng từng người chuyền, nhận, kèm. | goat-core sở hữu định danh và phân công dùng chung. goat-match lấy bản chụp, trả sự kiện và kết quả. Không tạo phụ thuộc ngược từ core hoặc kéo cả thế giới vào trận. |
| [Bridge](../crates/goat-bridge/src/api.rs) `make_beat_choice` và [web](../crates/goat-web/src/lib.rs) `play_match_choice` nhận chỉ số. `moments.last()` chỉ phản ánh một phần diễn biến. | Gửi trễ vẫn có thể trúng nút ở lượt sau. Cần mã lượt, mã hành động và danh sách sự kiện, kể cả lúc không có lượt. |
| [TUI](../crates/goat-tui/src/main.rs) và [mô phỏng sự nghiệp](../crates/goat-tui/src/career_sim.rs) có nhiều nơi dựng đầu vào. | Dùng chung hàm dựng trận từ phân công. Kiểm riêng trường hợp chưa có lượt nào, tránh khởi tạo lại để lấy kết quả. |

## Mô hình và thứ tự xử lý đề xuất

Phạm vi một tiến trình, dữ liệu thử trong RAM. Thêm mô-đun thử trong goat-match, dùng lại contest, headspace, discipline và số cố định. Không cần sân liên tục, máy chủ hay định dạng save mới. Sân chia vùng dọc và hành lang trái/giữa/phải đủ cho ca cắt vào trong và bọc lót. Độ chính xác của thời điểm mở khe cần đối chứng ở M03.

- **Đầu vào bất biến** gồm phiên bản luật, seed, mã trận, mốc kết thúc, sức mạnh từng tuyến, chiến thuật, đội hình theo mã cầu thủ, vị trí/bên/vai thực chơi và chỉ số. Trong RAM dùng đội hình dựng sẵn. Khi tích hợp, kiểm mã không trùng, người thuộc đúng đội, không dùng số áo làm định danh.
- **Trạng thái trận** gồm phút, nhịp, thứ tự sự kiện tăng dần, mã đợt bóng, chủ bóng, vùng và đích di chuyển, sức, tâm lý, thẻ, người trên sân, tỷ số, trí nhớ từng người và lựa chọn đang mở. Mỗi phút có số nhịp hữu hạn do cấu hình thử quy định. Hành động làm tiến nhịp. Sự kiện cùng nhịp được xử lý theo thứ tự ổn định, không lặp theo thứ tự bảng băm.
- **Một bước** cập nhật cách lên bóng theo tỷ số, quân số, thời gian và sức từng tuyến. Xác định ai còn kịp tới, nhiệm vụ bọc lót trước ý định chạy cặp, sau đó xác định khe, điều đã thấy và phương án. Chỉ hỏi khi có tác động, dấu hiệu và hai đánh đổi khác nhau. Tính cách, ức chế và kiềm chế lọc phản ứng khả thi. Tự đá xếp hạng cùng tập bằng quy tắc tất định, hòa thì dùng thứ tự mã hành động. Không rút kết quả trước lựa chọn.
- **Phân xử** ghi tác nhân, chi phí, phản ứng và bàn/thẻ đúng lúc. Hủy các hệ quả đã mất tiền đề, xét lại khả thi ở nhịp tiếp. Sau nhịp cuối xử lý hết hệ quả tức thời đã phát sinh, cắt phần vượt mốc, chỉ tổng kết một lần. Không gọi cơ chế cộng bàn cuối trận của nhánh sinh pha.
- **14** tính khe từ quỹ đạo, người kèm và sức ép. Khoảng mở bao gồm nhịp mở, loại nhịp đóng. Độ khó và Vision của người cầm bóng xác định độ trễ nhận biết. Khe đã biết và còn mở mới cho nhả bóng. Tách lựa chọn, độ chính xác theo người chuyền, cắt bóng, khống chế của người nhận và cú sút. Dùng [RngSource](../crates/goat-rng/src/lib.rs) với bộ giá trị thử cố định theo từng bước cho mỗi seed để nhánh bỏ lỡ không làm lệch phép đo bước sau. Trong trận chỉ phân xử bước thực sự xảy ra.
- **01** lưu kiểu xử lý gần nhất, chuỗi liên tiếp và thói quen theo cặp cánh–số 9. Chỉ cập nhật sau hành động hợp lệ đã chứng kiến, kể cả chuyền bị cắt. Hai lần cùng kiểu đổi ý định ở pha sau. Dùng phản ứng thật của người kèm rồi áp dụng 14. Xóa cặp khi một người rời sân và khi kết thúc trận. Giữ lịch tập 16 riêng. Trí nhớ người kèm cũng theo từng người quan sát.

### Hợp đồng điều khiển

`Running → Waiting → Running → Finished`. Có thể đi thẳng từ Running đến Finished. Rust trả lô sự kiện đến ranh giới phút, lượt hoặc hết đoạn. Tua gộp nhiều lô và giữ mọi điểm dừng. Đồng hồ giao diện chỉ điều chỉnh tốc độ trình bày. Lệnh tiến mang phiên và số bước kỳ vọng. Lệnh chọn mang phiên, mã trận, lượt và hành động. Phiên mới phải vô hiệu hóa lệnh từ lần mở cũ, kể cả cùng seed.

Kiểm lệnh và cập nhật phiên trong cùng vùng khóa. Lệnh sai, trễ, trùng, đọc màn hình hoặc chờ không tiến giờ hay RNG. Trả trạng thái hiện hành. Lưu số thứ tự sự kiện cuối đã hiển thị để tránh báo lặp. Nhật ký QA đầy đủ có phiên bản, đầu vào, thao tác, lý do, thay đổi và trạng thái RNG. Màn hình chỉ nhận dữ kiện cầu thủ có thể biết. Khi so phát lại bỏ mã phiên giao diện và thời gian thực. Tắt nhật ký chi tiết khi tua sự nghiệp, giữ thống kê kết quả đủ để đối chiếu.

## Task theo phụ thuộc

Mỗi dòng là một đầu việc. Tệp mới là gợi ý. Các đường dẫn mô-đun M01–05, M07 nằm trong `crates/goat-match/src/`. AC dẫn về tài liệu BA ở đầu trang. Phạm vi “toàn bộ” yêu cầu chạy lại cả các biến thể trong bảng BA.

| ID | Phụ thuộc | Phạm vi / tệp | Yêu cầu và nghiệm thu | Đầu ra để đóng task |
|---|---|---|---|---|
| M01 | — | `sim.rs`, `live.rs`, bộ dữ liệu thử và kiểu đầu vào | FR10.1, FR10.4–5, AC10.5, AC-P01 | Ghi bản nguồn, lệnh và kết quả kiểm tra gốc. Chốt mã cầu thủ, phân công, thứ tự sự kiện và nhật ký. Có ca tiền đạo, hai đánh một và ca không lượt. |
| M02 | M01 | `flow.rs` mới, đồng hồ, vòng lệnh, tổng kết | FR10.1–6, AC10.1, AC10.3–5 | Kiểm nhịp cuối 15, hai lượt cùng phút, gửi trễ vẫn trùng chỉ số, hai lệnh đồng thời và phát lại tự đá. Trùng nhật ký và RNG. |
| M03 | M01 | `passing.rs` mới, phép đo hai đánh một | FR14.1–3, AC14.1–3 | Seed 0–999 ghép cặp ở hai vai. Xuất độ trễ kể cả bỏ lỡ, tỷ lệ bỏ lỡ, tỷ lệ tới đích trên cùng tập nhả bóng. Đạt các đối chứng 30/90, khe đóng và cú sút trượt của BA. |
| M04 | M02, M03 | `flow.rs`, `passing.rs`, `contest.rs` | FR10.1–4, AC10.1–3, AC10.9, AC14.2 | Hai lối lên bóng. Mỗi biến của AC10.2 và AC10.9 có cặp nhật ký chỉ ra sự kiện đầu tiên khác. Khi chờ chọn khe đứng yên. |
| M05 | M02 | `discipline.rs`, `headspace.rs`, trí nhớ người kèm | FR10.2–5, AC10.4, AC10.6–8 | Kiểm đến muộn, ngăn thành công, đổi thứ tự nút, đổi người kèm và đỏ. Truy thẻ về đúng người và hành vi. |
| M06 | M04, M05 | Lệnh thử riêng trong `crates/goat-tui`, kiểm thử goat-match | FR10.1–6, AC10.1–9, AC-P01 | Chơi 15 phút thường/tua/tự đá không JSON. So nhật ký, đo chờ, ghi lý do người chơi hiểu hoặc bỏ lỡ. Ca thay người thật chuyển M08. |
| M07 | M06 | `partnership.rs` mới, TUI thử một trận riêng | FR01.1–3, AC01.1–3, FR-S, AC-S | Dựng hai phản ứng trung vệ và thay số 9. Đếm đúng chuỗi, không rò trí nhớ. Báo tỷ lệ đọc dấu hiệu và đổi cách xử lý trên số người gặp cả hai. |
| M08 | M06 | `sim.rs`, kết quả trong goat-core, TUI và `career_sim.rs` | FR10.1–6, AC10.4–5, AC-P01–02 | Sau duyệt, nối đội hình và lịch thật, thay người, đỏ, vai thực đá. Không tái chạy trận không lượt. Gửi lại kết quả không cộng sức, kinh nghiệm hoặc thống kê hai lần. |
| M09 | M08 | Bridge, web, [giao diện web](../web/index.html), [binding Dart](../app/lib/src/rust/api.dart) | FR10.2–5, AC10.3–5, AC14.2, AC-P01 | Sinh lại binding từ Rust. So nhật ký TUI, bridge và WASM cùng đầu vào. Thử gửi trễ, mất phản hồi, đọc lại và hết trận không lượt. API cũ không nhận lệnh vào phiên mới. |

**Điều kiện mở rộng.** M02 và M03 làm song song. M05 có thể làm cùng M04 nếu tách tệp. M08 cần chủ dự án duyệt thay điều phối, luật hết trận và đầu vào đội hình thật. Chỉ bật 01 khi M07 đạt và được chọn. Khi có 13, 15, 16 chạy thêm AC-P03 và X04 trước phát hành. Giữ đường gọi cũ để quay lại trước khi mở trận mới, cấm đổi bộ mô phỏng giữa trận. Lưu giữa trận, chuyển đổi save và trí nhớ qua mùa cần quyết định riêng.
