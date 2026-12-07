# Become the GOAT · Yêu cầu gameplay

06/12/2026 · Đặc tả BA để chọn và nghiệm thu bản thử · [Bản ý tưởng gốc](GAMEPLAY_IDEAS.md)

**Câu hỏi sản phẩm** — Người chơi có đọc được dấu hiệu, hiểu cái giá của lựa chọn và dùng trải nghiệm vừa qua để quyết định lần sau không? Hiện chưa có kết quả chơi thử đủ để kết luận. Kiểm tra luật bằng các ca đối chứng, rồi quan sát người chơi trước khi mở rộng.

**Cách đọc** — Giữ số ý tưởng gốc. FR là yêu cầu chức năng, AC là tiêu chí nghiệm thu. BR và TC chỉ có nghĩa trong BRD được dẫn. “Đã thống nhất” áp dụng cho hướng thiết kế, chưa phê duyệt công thức, chi phí, ngưỡng hoặc thay đổi save. Hiện trạng căn cứ trên commit 5fec7b0 và các thay đổi có sẵn trong thư mục làm việc. Bộ tài liệu này không thay đổi roadmap.

## Tra cứu theo ý tưởng

| Mục | Trạng thái theo bản gốc | Điều cần chứng minh trong bản thử |
|---|---|---|
| [01 · Số 9 học cách chơi](REQ_STORIES.md#01--số-9-học-cách-bạn-chơi) | Đề xuất | Đổi thói quen làm đổi đường chạy, người chơi đọc được phản ứng hậu vệ |
| [02 · Người kế nhiệm](REQ_STORIES.md#02--người-kế-nhiệm-thành-đồng-đội) | Đề xuất | So cơ hội đá và phối hợp sau ba trận, có thể trở lại |
| [03 · Nếu ở lại](REQ_CAREER.md#03--thử-một-ngã-rẽ-chuyển-nhượng) | Đề xuất | Chạy hai bản sao một mùa, sự nghiệp gốc nguyên vẹn |
| [04 · Lương và lời hứa](REQ_CAREER.md#04--đổi-lương-lấy-cam-kết-về-vai-trò) | Đề xuất | Theo dõi đúng vai và quyền khi CLB thất hứa |
| [05 · Lần đầu lên tuyển](REQ_STORIES.md#05--lần-đầu-khoác-áo-tuyển) | Đề xuất | Tải CLB theo sang tuyển và lúc trở về |
| [06 · Đối thủ về chung đội](REQ_STORIES.md#06--đối-thủ-cùng-thế-hệ-đề-nghị-chơi-chung) | Đề xuất | Chỉ gợi ý khi có đề nghị thật từ đúng CLB |
| [07 · Dừng từ phút 60](REQ_MATCH.md) | Đã thay bằng 10 | Không có hạng mục triển khai riêng |
| [08 · Giảm tải sớm](REQ_CAREER.md#08--giảm-tải-trong-một-đợt-tua) | Đề xuất | Không hạ hai lần, trả đúng tải gốc |
| [09 · Hợp đồng tuổi 33](REQ_CAREER.md#09--so-hợp-đồng-ở-tuổi-33) | Đề xuất | Cùng kỳ so sánh, tách phần được bảo đảm |
| [10 · Can thiệp theo diễn biến](REQ_MATCH.md) | Đã thống nhất hướng | 15 phút, cùng seed, đổi đường chạy làm đổi diễn biến |
| [11 · Giáo án và HLV cá nhân](REQ_CAREER.md#1112--giáo-án-hlv-cá-nhân-và-người-đại-diện) | Đã thống nhất hướng | Tuần hai trận vẫn tập đúng một lần, mở khóa độc lập với thuê |
| [12 · Người đại diện](REQ_CAREER.md#1112--giáo-án-hlv-cá-nhân-và-người-đại-diện) | Đề xuất | Giữ quyền ký và đề nghị gốc, không quay lại kết quả hay thu phí lặp |
| [13 · Nhiều vị trí](REQ_PLAYER.md#13--xin-thử-vị-trí) | Đã thống nhất hướng | Ghi nhận vai thực đá, giữ sở trường và độ quen cũ |
| [14 · Nhìn và chuyền](REQ_PLAYER.md#14--nhận-ra-khe-chuyền) | Đề xuất kiểm thử | Tách nhận biết, thực hiện, dứt điểm và đúng người sở hữu Vision |
| [15 · Trách nhiệm chiến thuật](REQ_PLAYER.md#15--xin-nhận-và-trao-lại-trách-nhiệm) | Đã duyệt hướng | Nhận hoặc trao lại làm đổi hành vi đội khi giữ nguyên vị trí |
| [16 · Cùng giành suất](REQ_PLAYER.md#16--tập-cùng-một-đồng-đội-để-giành-suất) | Đã duyệt hướng | Tập đôi có chi phí cơ hội và không bảo đảm đội hình |

## Khi ghép các bản thử

Các quy tắc dưới đây là đề xuất tích hợp của BA. Có thể dựng dữ liệu trong RAM để thử từng phần trước. [BRD trận](BRD_MATCH_FLOW.md) và [BRD dịch vụ sự nghiệp](BRD_CAREER_SERVICES.md) giữ các luật nền cùng quyết định còn mở.

| Ca tích hợp | Điểm dễ sai | Kỳ vọng khi kiểm tra |
|---|---|---|
| X01 · 02, 04, 13, 15, 16 | HLV chấp nhận cho thử nhưng cầu thủ không vào sân | Không tăng lần ra sân, kinh nghiệm vai hay lần đá cặp. Xét riêng trận đủ điều kiện của lời hứa. Đổi nhiệm vụ không đổi vị trí. Báo xung đột vai trước khi xin thử, không âm thầm sửa cam kết |
| X02 · 05, 08, 11, 16 | Tua qua tuần có trận CLB, trận tuyển và tập đôi | Một lịch năng lượng theo thứ tự thời gian. Tập đôi chiếm thời lượng trong ngân sách tuần. Không cộng hai lần tăng trưởng hoặc hỗ trợ HLV. Tuần nghỉ không xóa giáo án |
| X03 · 03, 04, 06, 09, 12 | Xem so sánh, thử nhánh rồi ký qua đại diện | Xem và thử không đổi đề nghị, tiền hoặc RNG gốc. Kiểm tra lại hạn và CLB lúc ký. Chỉ bản đã ký có hiệu lực, giữ điều khoản vai đã xác nhận, thu đúng một lần |
| X04 · 01, 10, 14–16 | Số 9 đã tập đôi chạy sớm nhưng người chuyền không thấy | Ghi riêng ý định chạy, nhận biết và kết quả. Không cộng kiến tạo từ đường chạy. Hết trận xóa ký ức 01, không xóa lịch sử tập đôi 16 |
| X05 · 02, 06, 16 | Người đá cặp đổi CLB hoặc giải nghệ | Dừng đề nghị xếp đôi không còn hợp lệ. Giữ thành tích đã ghi theo danh tính và khoảng thời gian cùng đội, không chuyển sang người mang cùng số áo |

## Quyết định trước khi mở rộng

1. **Chọn phép thử.** Theo bản gốc, thử 10 trước rồi 01 nếu tập trung vào trận. Nếu ưu tiên ngoài sân, thử 04 với đội hình dựng sẵn. 14 có thể kiểm tra độc lập. Chưa xếp các mục còn lại vào lịch phát triển.
2. **Kiểm tra luật.** QA ghi phiên bản, trạng thái đầu, seed, thao tác và kết quả kỳ vọng cho từng AC. Lặp cùng đầu vào phải khớp. Cặp đổi một biến phải chỉ ra sự kiện đầu tiên khác nhau. Nhánh không xuất hiện hoặc không có lần ra sân phải được báo riêng.
3. **Kiểm tra trải nghiệm.** Hỏi sau lượt chơi dấu hiệu nào đã được nhớ, quyết định nào làm đổi lựa chọn sau và người chơi có tự thử nhánh kia không. Ghi số người trả lời đúng theo nhật ký trên tổng người đã gặp tình huống. Báo riêng số chưa gặp. Chưa đặt ngưỡng hấp dẫn.
4. **Xin quyết định tích hợp.** Chủ dự án chốt luật đội hình, thời gian, tiền, cách giải quyết cam kết xung đột và phạm vi dữ liệu lâu dài. Nếu đổi save, cần phương án đọc save cũ và ca lưu/tải giữa kỳ không mất quyền, thu tiền lặp hay chạy lại sự kiện. Việc thay bộ điều phối trận hoặc lưu lịch sử để quay lại khi giải nghệ cần duyệt riêng.
