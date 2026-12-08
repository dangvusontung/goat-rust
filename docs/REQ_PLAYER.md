# Quyền chủ động của cầu thủ từ mùa đầu · 13–16

Người chơi cần thấy đề nghị của mình đổi cách đội chơi ra sao, kể cả trong trận hòa không bàn thắng. Bản thử đạt mục tiêu khi tái hiện được khác biệt về khu vực hoạt động, thời điểm chạy hoặc phương án chuyền trong các ca đối chứng dưới đây. HLV CLB giữ quyền xếp đội hình.

[Ý tưởng gốc](GAMEPLAY_IDEAS.md#chủ-động-định-hình-sự-nghiệp-từ-mùa-đầu) và [Design Bible](DESIGN_BIBLE.md#playing-multiple-positions) xác nhận hướng 13, 15, 16. Mục 14 là đề xuất kiểm chứng mô phỏng. Các bảng cụ thể hóa hướng thiết kế thành yêu cầu chức năng (FR) và ca nghiệm thu (AC) cho bản thử. Những quy tắc bổ sung và ngưỡng thử bên dưới là đề xuất BA. Các ca đích chưa được chạy.

## Căn cứ và điều kiện chung

- [Cầu nối Rust](../crates/goat-bridge/src/api.rs) khởi tạo MatchSetup từ pc_position và default_role() ở hai nơi. [Mô phỏng](../crates/goat-match/src/sim.rs) có mảng kinh nghiệm theo vai, hàm award_familiarity_xp xét thuộc tính của lựa chọn. Cần kiểm cả phần cộng kinh nghiệm cuối trận khi đưa vai được giao vào trận.
- [Pitch](../crates/goat-match/src/live.rs) dùng trạng thái đồng đội chung cho một số diễn biến. Mục 14–16 cần biết đúng người đang chạy, chuyền, bọc lót và rời sân. Chỉ thay lời tường thuật sẽ không đủ để nghiệm thu.
- [BRD trận đấu](BRD_MATCH_FLOW.md) §§9–10 và BR-02–06, BR-08–12 áp dụng cho cả bốn mục. [BRD sự nghiệp](BRD_CAREER_SERVICES.md#9-chủ-động-từ-mùa-đầu) giữ các quyết định còn mở về thời lượng, đánh giá, chi phí và nhận lời.

**AC-P01 · Hai chế độ.** Chạy từng ca trên sân ở chế độ trực tiếp và tự đá. Cùng phiên bản, trạng thái, seed và hành động thì cùng tập phương án và kết quả. Chỉ dừng khi có dấu hiệu và ít nhất hai lựa chọn khả thi có đánh đổi. Thời gian mô phỏng đứng yên trong lúc chờ. Xét lại phương án sau mỗi hành động hoặc thay người. Nhật ký kiểm thử giữ thời điểm, người tham gia, vị trí, vai và lý do mở/đóng phương án. Màn hình chỉ hiện dấu hiệu cầu thủ biết tại thời điểm đó.

**AC-P02 · Lưu và tính một lần (đề xuất).** Lưu/tải sau phản hồi của HLV, sau buổi tập và sau trận. Đối chiếu với lượt chạy liên tục. Phân công, tiến độ thử, cặp, thời gian tập và kinh nghiệm phải khớp. Gửi lại cùng thao tác không trừ thời gian hay cộng kết quả lần hai. Với bản lưu cũ thiếu dữ liệu, giữ sở trường và độ quen vai, dùng vai mặc định đến khi có phân công mới, chưa có trách nhiệm hay cặp.

## 13 · Xin thử vị trí

Một CLB, các vị trí ngoài sân, đổi giữa các trận. Chưa xét cho mượn, đổi sở trường vĩnh viễn hay chuyển vị trí giữa trận. [Quy tắc trên sân](MATCH.md#multi-position-match-assignments)

| Yêu cầu | Ca nghiệm thu |
|---|---|
| FR13.1 · Từ mùa đầu, trước khi chốt đội hình, xem chỗ đội đang thiếu, mức quen vai và triển vọng ra sân nếu đợi sở trường. Gửi vị trí, bên sân và vai tương thích. HLV đồng ý, từ chối có lý do hoặc đề nghị vào thay người. | AC13.1 · Dựng ba phản hồi. Từ chối giữ phân công cũ. Người chơi có thể từ chối phương án dự bị. Nếu nhận, hiển thị vai dự kiến và chỉ áp dụng từ lúc vào sân. Tổ hợp không hợp lệ không được gửi. |
| FR13.2 · Lưu riêng sở trường và phân công từng trận. LM thuộc WM bên trái, LB thuộc FB bên trái. Vị trí và vai ảnh hưởng vùng xuất phát, trọng số tình huống, đóng góp công/thủ. | AC13.2 · Chạy ST → LM → LB → ST cùng mùa, có một vai khác mặc định. Kiểm bên trái, vùng, trọng số và đóng góp trong dữ liệu trận theo phân công. ST vẫn có thể phòng ngự. Sở trường luôn là ST. |
| FR13.3 · Cộng kinh nghiệm trận cho vai thực chơi, tập cho vai thực tập. Giữ phần tích lũy của vai khác. | AC13.3 · Lưu/tải sau LM. Đá LB rồi trở lại ST, so sánh từng vai trước/sau trận. Vai ST giữ phần đã có. Dự bị không vào sân nhận 0 kinh nghiệm trận. |

## 14 · Nhận ra khe chuyền

[Phép đo hiện trạng](MATCH.md#vision-and-passing--live-engine-check-2026-12-06) đã chạy lại bằng `cargo test --offline -p goat-match --lib vision_passing_probe -- --nocapture`. Trong vùng 4, trên 1.000 seed, tăng Vision từ 30 lên 90, giữ ShortPassing = 30, vẫn có 488 lượt được căng ngang. Số lần đồng đội ghi bàn tăng từ 129 lên 284. Khi chỉ tăng ShortPassing, số lần chuyền giữ bóng thành công tăng từ 469 lên 762. Căng ngang gộp chuyền và dứt điểm. Chưa có hành động chọc khe riêng để đo nhận biết.

**Thiết kế thử đề xuất.** Dựng thế hai đánh một với cùng quỹ đạo, sức ép và khoảng thời gian khe mở. Ghép cặp seed 0–999, giữ nguyên các lần rút ngẫu nhiên ở từng bước. Lặp lại khi điều khiển người chuyền và khi điều khiển người chạy.

| Yêu cầu | Ca nghiệm thu |
|---|---|
| FR14.1 · Ghi riêng lúc mở, đóng, nhận ra và nhả bóng theo nhịp mô phỏng. Vision của người giữ bóng chi phối nhận biết. | AC14.1 · Với khe khó, Vision 90 cho độ trễ trung bình thấp hơn 30. Tính lượt bỏ lỡ bằng toàn bộ thời gian khe mở và báo riêng tỷ lệ bỏ lỡ. Đổi riêng Vision người chạy, giữ quỹ đạo, thời điểm nhận ra không đổi. Khe đóng suốt thì 0 lượt chọc khe hợp lệ. |
| FR14.2 · Sau nhận biết, người giữ bóng có thể chuyền nếu khe còn mở. Khi điều khiển người chạy, đồng đội tự quyết. | AC14.2 · Giữ bóng thêm một nhịp làm khe đóng thì phương án biến mất. Chờ ở màn hình lựa chọn không làm khe đóng. Chạy đúng chỗ vẫn có thể không nhận bóng. |
| FR14.3 · Ghi riêng bóng đến điểm nhận trong tầm khống chế, nhận thành công và kết quả sút. Dùng kỹ năng của từng người tham gia. | AC14.3 · Với đường ngắn, cố định Vision và nhịp nhả bóng. Tăng ShortPassing 30 → 90 giữ nguyên thời điểm nhận ra và tăng tỷ lệ đưa bóng tới điểm nhận trên cùng tập lượt đã chuyền. Có ca nhận được rồi sút trượt. Lượt bị cắt không có kết quả sút từ đường chuyền đó. |

## 15 · Xin nhận và trao lại trách nhiệm

Thử quyền phát động phản công khi giữ nguyên vị trí và vai. [Phép thử chiến thuật](MATCH.md#tactical-responsibility-and-partnerships)

| Yêu cầu | Ca nghiệm thu |
|---|---|
| FR15.1 · Từ mùa đầu, xin HLV giao việc. Hiện phản hồi, phạm vi áp dụng, thời điểm xét lại và quyền xin trả. | AC15.1 · HLV từ chối có lý do thì giữ lối chơi cũ. Được giao thử thì màn trước trận cho biết khi nào có thể phát động. |
| FR15.2 · Khi đoạt bóng trong phạm vi được giao, tiền đạo chạy sớm, một người lùi bọc lót. Người chơi đọc chuyển động để chuyền sớm hay giữ bóng. | AC15.2 · Cùng pha phản công đủ người, so sánh có/không có quyền. Ghi thời điểm chạy, vị trí bọc lót và phương án chuyền. Giữ bóng qua thời điểm thuận lợi thì tiền đạo bị kèm lại, người bọc lót còn ở sau, giảm lựa chọn phía trước. |
| FR15.3 · HLV đánh giá các pha thực tế để mở rộng, giới hạn hoặc thu hồi. Giải thích bằng pha tạo cơ hội hoặc mất bóng khiến đội bị phản công. | AC15.3 · Dựng mỗi kết luận và kiểm phạm vi ở trận kế. Trả quyền trước trận kế thì pha đối chứng trở về hành vi cơ sở. Không có pha đủ điều kiện thì hoãn đánh giá. |

**Đề xuất thử.** Xét lại sau ba trận có pha đủ điều kiện. Thử ban đầu ở giữa sân, mở rộng sang phần sân nhà, giới hạn khi thiếu người bọc lót. Nếu đổi vai theo 13, HLV xác nhận lại tính phù hợp trước trận. Chưa chốt ngưỡng đánh giá.

## 16 · Tập cùng một đồng đội để giành suất

Thử tại CLB hiện tại. Tách đồng ý tập của đồng đội khỏi quyết định xếp cả hai của HLV.

| Yêu cầu | Ca nghiệm thu |
|---|---|
| FR16.1 · Từ mùa đầu, so sánh đồng đội theo vai, lịch rảnh, tuổi và thời gian còn ở CLB nếu đã biết. Thấy buổi tập phải nhường trước khi mời. | AC16.1 · Còn một buổi, có một đàn anh đã báo giải nghệ và một cầu thủ trẻ. Chọn một người, hoàn tất buổi thì hết lượt. Lời mời bị từ chối hoặc hủy trước buổi không tốn lượt. |
| FR16.2 · Lưu mức phối hợp theo định danh hai cầu thủ. Sau tập có thể xin đá chung. HLV giải thích quyết định. Chỉ áp dụng phối hợp khi cả hai trên sân. | AC16.2 · Giữ vai, thuộc tính, trách nhiệm và seed. Trước/sau tập, kiểm một pha đổi nhịp chạy tạo khe có thể khai thác. HLV chỉ chọn một người hoặc thay bạn tập ra thì người khác không hưởng phối hợp của cặp. |
| FR16.3 · Dùng các pha phối hợp tạo cơ hội hoặc thất bại làm căn cứ cho lần chọn đội kế tiếp. Khi có lời mời chuyển đội, cho xem thời gian đá chung và đóng góp để cân nhắc ở lại. | AC16.3 · Cùng kết quả trận nhưng hai lịch sử phối hợp khác nhau thì lý do xét cặp phản ánh từng lịch sử. Người chơi vẫn được chuyển đi. Khi một người rời đội hoặc giải nghệ, giữ lịch sử và dừng đề nghị đá chung. |

**Đề xuất thử.** Một buổi chung thay một buổi đã lên lịch ở 11, tuân thủ giảm tải ở 08. Kiểm tra lại sức khỏe và lịch cả hai khi buổi bắt đầu. Chưa chốt tiêu chí nhận lời, tốc độ học và trọng số chọn đội.

## Phép thử kết hợp

**AC-P03 · Tách nguyên nhân.** Với cùng phân công 13, chạy bốn tổ hợp bật/tắt quyền 15 và có/chưa tập cặp 16. Một đồng đội không thể vừa bọc lót vừa chạy nhận bóng trong cùng nhịp. Đề xuất ưu tiên nhiệm vụ bọc lót, rồi tính khe từ vị trí thực và áp dụng 14. Khi cả hai hiệu ứng cùng có mặt, ghi đóng góp của mỗi người một lần cho mỗi hành động. Thử thêm khi người bọc lót bị đuổi. Chỉ giữ phương án còn khả thi với quân số mới.

**Chơi thử.** Cho người chơi dự đoán trước pha bóng ai sẽ chạy, ai bọc lót, rồi chỉ ra nguyên nhân bỏ lỡ sau pha. Ghi số người trả lời đúng trên tổng số người chơi từng ca. Nếu họ nhầm việc không thấy khe với chuyền hỏng, sửa dấu hiệu và phản hồi trước khi cân chỉnh chỉ số.
