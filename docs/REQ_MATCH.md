# 10 · Khi nào trận cần cầu thủ?

[Danh mục](GAMEPLAY_REQUIREMENTS.md) · [Ý tưởng 10](GAMEPLAY_IDEAS.md) · [BR và TC gốc](BRD_MATCH_FLOW.md) · [Thiết kế](MATCH.md)

Người chơi cần đọc được vì sao mình có cơ hội và hành động vừa rồi đã thay đổi đợt bóng thế nào. Một đoạn không có lượt nào vẫn hợp lệ. Một lần chạy chỗ có ích ngay cả khi đồng đội khác nhận bóng. **07 đã được thay thế**. Không dùng phút 60, cách biệt bàn hay số lượt mục tiêu để buộc dừng trận.

## Bằng chứng và phần cần bổ sung

Đối chiếu ngày 06/12/2026. Mô tả trong mục 10 đúng với luồng sinh pha ở commit 5fec7b0. Bản làm việc đã có thêm nhánh live chưa commit. Chưa có căn cứ coi toàn bộ BRD đã hoàn tất.

| Yếu tố | Đọc được trong bản làm việc | Cần bổ sung hoặc chứng minh |
|---|---|---|
| Đồng hồ và tỷ số | [sim.rs](../crates/goat-match/src/sim.rs) chọn nhánh từ thư viện. [live.rs](../crates/goat-match/src/live.rs) có vòng phút đến 90 và phản ứng cùng phút | Giới hạn 15 phút độc lập, hiển thị tiến trình khi không có lượt, tỷ số chi phối cách chơi |
| Thế trận | `resume` dùng chênh sức mạnh đội, thẻ đỏ, quyền bóng, vùng bóng, khoảng cách tới vùng của nhóm vai | Sức mạnh theo tuyến, độ cao hàng thủ, áp sát người chuyền, quân số hai bên, di chuyển theo chiến thuật |
| Tác nhân | Trait, tâm lý, thể lực ảnh hưởng cơ hội. Có chạy, hỗ trợ, áp sát, bọc lót và hành vi người kèm | Danh tính, vị trí tương đối, tầm quan sát và kỹ năng từng người. Phân biệt biết, chọn và thực hiện đường chuyền theo 14 |
| Điều khiển | `advance_beat` kiểm tra chỉ số lựa chọn live. `pick` chọn tự động | Chặn gửi lại khi chỉ số vẫn hợp lệ ở lượt sau. So nhật ký chơi tay, tua và tự đá |

Đã chạy `cargo test --offline -p goat-match --lib live::` trên bản làm việc, 5/5 đạt. Các phép thử bao gồm lặp cùng seed, phản ứng theo tính cách, can ngăn, người kèm và Vision. Chưa nghiệm thu giao diện, toàn bộ TC hay sức hấp dẫn.

## Phạm vi và luồng

**Thử độc lập** trong RAM, phút 1–15, một tiền đạo, sân chia vùng. BA đề xuất hai cách lên bóng trực diện và phối hợp ngắn. Thay riêng độ cao hàng thủ hoặc sức ép trong ca đối chứng. Dùng trạng thái dựng sẵn cho ca hiếm. Giữ luật phân xử kỹ năng, sức, tâm lý và kỷ luật để kiểm tra lại. Không cần bộ cảnh JSON.

**Trận đầy đủ** mới nối lịch, đội hình, thay người, tổng kết và thưởng sự nghiệp. Mốc hết trận do luật giải cung cấp. Bù giờ, hiệp phụ, thay bộ điều phối và lưu giữa trận cần quyết định riêng.

| ID | Quy tắc chức năng |
|---|---|
| FR10.1 | Rust tiến từng phút, xử lý sự kiện theo thứ tự trong phút. Từ sức mạnh tuyến, chiến thuật, quân số, tỷ số và thời gian còn lại xác định sức ép và hướng lên bóng. Từ quyền bóng, vùng, khoảng trống và đường chạy xác định ai kịp tham gia. Có thể không có sự kiện nổi bật. |
| FR10.2 | Xét khả thi theo vị trí thực chơi, khoảng cách và thời gian trước khi xét tâm lý, tính cách, kỹ năng. Chỉ hiện tín hiệu cầu thủ biết, gồm tư thế người kèm, hướng chạy hoặc áp lực. Hai lựa chọn phải khác ít nhất một hệ quả có thể hiểu trước như tốn sức, bỏ trống khu vực hoặc mất cơ hội phối hợp. Không rút trước kết quả để quyết định có hỏi. |
| FR10.3 | Khi dừng, trả phút, tỷ số, tín hiệu, hành động và mã lượt. Chờ vô hạn trong thời gian thực. Chỉ nhận một hành động thuộc đúng trận và lượt đang mở. Sai, trễ hoặc trùng thì giữ nguyên thời gian, trạng thái và RNG, trả lượt hiện hành hoặc trạng thái đã kết thúc. |
| FR10.4 | Phân xử bằng kỹ năng đúng người, sức, tâm lý, đối thủ trực tiếp, trọng tài khi có vi phạm và RNG trận. Ghi phản ứng, chi phí, bàn hợp lệ, thẻ và quân số trước sự kiện tiếp. Loại cơ hội đã mất, xét lại từ trạng thái mới, kể cả cùng phút. Chỉ người chứng kiến hoặc được báo mới dùng ký ức trong trận. |
| FR10.5 | Tua chỉ rút ngắn thời gian hiển thị, gom các thay đổi quan trọng từ lượt trước. Tự đá chọn theo tính cách và thói quen trong cùng tập khả thi. Đề xuất tách ngẫu nhiên chọn tự động khỏi ngẫu nhiên phân xử để nhập tay lại đúng chuỗi. |
| FR10.6 | Đề xuất cho bản thử kết thúc sau các sự kiện có thời điểm trong phút 15. Xử lý trọn hành động đang chờ và hệ quả tức thời, kể cả bàn hay thẻ. Mỗi phản ứng phải tiến thêm một nhịp hữu hạn trong phút. Cắt đợt bóng còn dở khi nhịp kế vượt mốc, không tự gán mất bóng, cú sút hay bàn. Tổng kết một lần từ nhật ký. |

### Bảng quyết định theo thứ tự ưu tiên

| Điều kiện đầu tiên đúng | Xử lý |
|---|---|
| Đã hết đoạn hoặc hết trận | Đóng lượt, trả tổng kết |
| Đang chờ một lựa chọn | Giữ nguyên lượt theo FR10.3 |
| Cầu thủ ngoài sân, chưa đến kịp hoặc không thể tác động | Tự tiến, vẫn báo sự kiện quan trọng |
| Dưới hai phương án phân biệt được hoặc thiếu dấu hiệu quan sát | Tự phân xử, ghi lý do không hỏi khi thử nghiệm |
| Đủ điều kiện và đang tự đá | Rust chọn rồi phân xử |
| Đủ điều kiện và chơi tay, kể cả tua | Dừng trước hành động, kể cả không bóng hoặc phòng ngự |

## Nghiệm thu

Mã BR/TC trong bảng thuộc BRD trận. Các ca dưới đây là yêu cầu kiểm chứng. Mỗi cặp đối chứng giữ nguyên seed và mọi yếu tố ngoài biến nêu trong ca.

| AC · FR | BR / TC | Cho trước | Khi | Kỳ vọng |
|---|---|---|---|---|
| AC10.1 · 1–2 | 01,03 / 01 | Phút yên, một lựa chọn, hai nút cùng hệ quả hoặc thiếu dấu hiệu | Chạy từng biến thể | Không hỏi, thời gian tiến |
| AC10.2 · 1–4 | 02–04,08 / 02,03,09 | Tiền đạo và người chuyền | Đổi riêng chạy sâu/làm tường, độ cao, sức ép rồi lối lên bóng | Với mỗi biến tìm ít nhất một cặp đổi người nhận, vùng hoặc lượt kế. Nếu người chuyền quay về, ghi sức đã tốn, không quy lỗi chuyền cho người chạy |
| AC10.3 · 2–4 | 03,04,06 / 04,05 | Đường chạy dẫn đến nhận bóng cùng phút | Chờ, chọn sai, chọn đúng rồi gửi lại lệnh cũ | Chỉ lệnh đúng tác động một lần. Có lượt mới khi nhận bóng. Nhánh mất bóng bỏ lượt nhận, xét phòng ngự |
| AC10.4 · 1,4,6 | 01,03–05 / 06,07 | Bàn sát mốc, đợt bóng chưa xong hoặc cầu thủ rời sân | Tiến đến hết đoạn | Tỷ số bằng số bàn hợp lệ, không hỏi sau mốc. Đỏ giảm quân số, thay người hợp lệ giữ quân số. Cả hai hết lượt cá nhân. Thử thay người khi tích hợp |
| AC10.5 · 3–5 | 06,07,11 / 08,14 | Không có cảnh JSON, có nhật ký tự đá | Nhập lại hành động ở hai tốc độ | Trùng thứ tự, phút, lựa chọn, phản ứng, sức, thẻ, tỷ số và RNG phân xử cuối |
| AC10.6 · 2,4,5 | 03,09,11 / 10,15,16 | Xô xát sát bên, ức chế cao hơn kiềm chế | Đổi nét nóng tính, rồi tăng kiềm chế, rồi thử đứng xa | Sát bên, nóng tính có đẩy hoặc ghìm. Bình tĩnh hoặc đủ kiềm chế có can ngăn. Xa chỉ gọi hoặc chạy tới. Nét bảo vệ ưu tiên chạy khi tự đá, người chơi vẫn chọn được cả hai |
| AC10.7 · 2–4 | 03–05,10 / 11,12 | Đồng đội sắp đẩy trả | Đến kịp, đến muộn, kéo ra thất bại, hoặc tự đẩy sau đổi thứ tự nút | Hỏi lại nếu còn kịp. Ngăn thành công hủy đẩy và thẻ liên quan. Đến muộn bỏ phương án ngăn. Xét thẻ đúng người đã vi phạm |
| AC10.8 · 2,4 | 02,09,12 / 13 | Người kèm thấy cú ngoặt | Gặp lại rồi đổi sang người chưa biết | Báo khóa trong, mở biên nếu trống, giữ cú ngoặt nếu khả thi. Người mới không thừa hưởng ký ức |
| AC10.9 · 1,4 | 02,05 / bổ sung | Hai bản sao gần cuối trận | Đổi riêng tỷ số, rồi riêng quân số | Tìm cặp cho mỗi biến có thay đổi cách áp sát hoặc lên bóng trước lần dứt điểm tiếp theo |

Lưu vết thử nghiệm theo phiên bản, seed, phút, thứ tự trong phút, đợt bóng, người hành động, tín hiệu, lựa chọn, phản ứng và trạng thái trước/sau. Đo giây chờ dài nhất và trung vị giữa các lượt, ghi riêng đoạn không có lượt. Hỏi người chơi vì sao trận dừng và đường chạy đã thay đổi điều gì. Nếu chỉ đọc được kết quả cuối, sửa tín hiệu rồi thử lại trước khi mở rộng. Chủ dự án cần duyệt hai lối chơi, quy tắc hết đoạn và phạm vi tích hợp.
