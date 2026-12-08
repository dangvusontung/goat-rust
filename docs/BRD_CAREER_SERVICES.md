# Yêu cầu nghiệp vụ · Giáo án, HLV cá nhân và người đại diện

v0.1 · 06/12/2026 · Lead GOAT và BA · Bản nháp chờ chủ dự án duyệt
Căn cứ [ý tưởng 11–12](GAMEPLAY_IDEAS.md#L79), [Design Bible §2, §5, §8](DESIGN_BIBLE.md), Rust 5fec7b0.

## 1. Mục tiêu

Người chơi đặt giáo án một lần, dùng tiền phát triển chuyên môn hoặc thuê người đàm phán. Họ thấy cái giá trước khi ký và kết quả sau đó. Tuần bình thường không đòi xác nhận. Không thuê ai vẫn tập và tự thương lượng được.

## 2. Yêu cầu đích

Các BR là Must trừ nơi ghi Should. Các giá trị và quy tắc thử ở mục 3 chưa chốt.

| ID | Quyền người chơi và trách nhiệm của game |
|---|---|
| BR-01 | Chọn kỹ năng, cường độ, đổi bất cứ lúc nào. Giáo án áp dụng một lần mỗi tuần đủ điều kiện kể cả tự đá, tua, tuần hai trận. Nghỉ chủ động một tuần rồi tự trở về. Tôn trọng chấn thương và giảm tải khi kiệt sức. |
| BR-02 | Có thể đặt mốc xem lại theo tháng. Nhắc một lần trước mốc, không chặn lịch. Bỏ qua thì giáo án tiếp tục. Báo tiến bộ tích lũy trong đợt. |
| BR-03 | Hai nghề đều có cấp địa phương mở sẵn. HLV cao hơn xét kỹ năng chuyên môn HOẶC OVR. Đại diện xét danh tiếng chuyên môn cầu thủ HOẶC OVR. Hiện tiến độ, kiểm tra từ lúc tạo và mỗi lần cập nhật, kể cả tua. Mở một lần, giữ suốt sự nghiệp, độc lập với tiền, không tự thuê. |
| BR-04 | Trước khi thuê HLV thấy chuyên môn, dư địa phát triển, thời hạn, tổng phí và tiền còn lại. Hỗ trợ đúng kỹ năng đang tập, không vượt tiềm năng. Đổi giáo án lệch chuyên môn thì nhắc. Báo tổng tiến bộ, chỉ quy phần riêng cho HLV khi đo được. |
| BR-05 | Nhắc trước hạn HLV một lần, không tự gia hạn. Hết hạn ngừng hỗ trợ và nghĩa vụ phí mới. Giáo án tiếp tục. |
| BR-06 | Tự thương lượng hoặc giao đại diện ưu tiên lương hay thời hạn, kèm mức tối thiểu. Chuyên môn ảnh hưởng khả năng đạt nhượng bộ trong giới hạn CLB. Không tạo thêm lời mời. Tự thương lượng có cùng phạm vi điều khoản. |
| BR-07 | Luôn thấy đề nghị gốc, kết quả, hạn trả lời, lương, số năm, tuổi hết hạn, phí và tổng thu nhập bảo đảm sau phí. Đánh dấu dưới ngưỡng. Đại diện không được ký, từ chối, giấu đề nghị hoặc gây sức ép. Dừng tua trước khi mất quyền quyết định. Hết kỳ chấm dứt ủy quyền. |
| BR-08 | Chỉ thu hoa hồng một lần khi ký phương án do đại diện thương lượng. Không thu khi tự ký bản gốc, không có đề nghị, bị từ chối hoặc hết hạn. Không dùng thương lượng lặp để đổi kết quả ngẫu nhiên. |
| BR-09 | Phân biệt tiền mặt, nghĩa vụ đã cam kết, thu nhập tương lai và vốn kinh doanh. Xem trước không trừ tiền. Không tính trùng lương, phí hoặc hiệu quả gói HLV. Thiếu tiền không mất quyền thuê. |
| BR-10 | Rust quyết định kết quả. Cùng trạng thái, seed, ngày hiệu lực và lựa chọn thì tua và đi từng bước phải khớp. Tải lại giữ giáo án, mốc nhắc, quyền thuê, hợp đồng, thương lượng và khoản thu chi. |
| BR-11 | Should · Gộp thông báo cùng ngày, tóm tắt tiến bộ, phí và số tuần được hỗ trợ. Không quy toàn bộ tiến bộ cho HLV. |

## 3. Giả định thử, chưa phê duyệt

- AS-01. Một HLV trong ba tháng, nhắc trước bảy ngày trong game. Dứt điểm trong nước ≥60 hoặc OVR ≥70, quốc tế ≥78 hoặc OVR ≥85. HLV giỏi có lợi thế khi kỹ năng đã cao. Chưa chốt giá hay hệ số.
- AS-02. Một đại diện mỗi kỳ, một lượt trả giá mỗi đề nghị, bản gốc còn hiệu lực đến hạn. Chưa chốt ngưỡng đại diện, tỷ lệ hay cơ sở tính hoa hồng.
- AS-03. Bản thử độc lập, không đổi save. Trước tích hợp cần chủ dự án duyệt nếu đổi định dạng save, định hướng hoặc hệ thống lớn.

## 4. Tiền phục vụ quyết định nào?

| Khoản | Rust hiện có | Hành vi đích hoặc giới hạn |
|---|---|---|
| Thu nhập | Lương, thưởng mùa, tài trợ và thưởng khi chuyển đội tùy luồng | Cho xem ngày nhận, tách tiền đã có khỏi dự kiến. Tài trợ tốn năng lượng mỗi tuần. |
| Phát triển | [Gói đầu tư](../crates/goat-core/src/tuning.rs#L282) theo năm, gồm dinh dưỡng, HLV và đội chuyên môn | Mua tốc độ tiến bộ trong giới hạn tiềm năng. Đề xuất thay phần HLV chung bằng chuyên gia, không cộng hai lần. |
| Sinh hoạt và dự phòng | Chi phí theo lối sống, ngưỡng phá sản | Giữ tiền để trang trải nghĩa vụ, thấy số dư dự kiến sau khi thuê. |
| Kinh doanh | Vốn chuyển từ tiết kiệm, lãi/lỗ thay đổi giá trị doanh nghiệp. Phá sản xóa giá trị này. | Chưa xác nhận đường rút tiền. [Điểm Icon ở TUI](../crates/goat-tui/src/main.rs#L3114) xét phá sản, không trực tiếp cộng tài sản. |
| Đại diện | [Bible §8.4](DESIGN_BIBLE.md#L323) có ủy quyền | Hoa hồng theo BR-08 là đề xuất. Thu nhập bảo đảm sau phí không gồm thưởng có điều kiện. |

**Khoảng cách tích hợp.** [TUI cuối mùa](../crates/goat-tui/src/main.rs#L648) gọi CollectWage. [SettleSeasonEconomy](../crates/goat-core/src/state.rs#L1003) đã gồm lương, thưởng, tài trợ và chi phí. Không mặc định mọi bản chơi đã quyết toán đầy đủ. Khi hợp nhất phải bảo toàn cả việc giảm thời hạn hợp đồng một lần. [Tự đá khi chưa tập](../crates/goat-core/src/state.rs#L1253) hiện có thể thành tuần nghỉ. BR-01 thay đổi hành vi này.

## 5. Luồng và ca nghiệm thu đề xuất

Người chơi đặt giáo án → lịch tự tiến → đạt mốc mở khóa → xem chi phí → thuê hoặc bỏ qua → theo dõi tiến bộ → tự quyết gia hạn. Khi có đề nghị, chọn tự thương lượng hoặc ủy quyền → xem kết quả → ký, từ chối hoặc để hết hạn sau khi biết hệ quả.

| Ca | BR | Điều kiện → kết quả cần kiểm tra |
|---|---|---|
| TC-01 | 01, 10 | Tuần hai trận, tự đá rồi tua → một buổi tập. Đổi sau khi đã tập có hiệu lực từ tuần sau. Nghỉ một tuần hoặc chấn thương → không tập bù. |
| TC-02 | 02, 05, 11 | Tua qua mốc nhắc và hạn HLV → nhắc một lần, giáo án tiếp tục, không hỗ trợ sau hạn. |
| TC-03 | 03, 10 | Thử từng điều kiện riêng, ngay dưới và đúng ngưỡng, khi tạo và khi tua. Chỉ số giảm hoặc hết tiền sau mở khóa → vẫn mở, chưa ký. |
| TC-04 | 04, 09 | Đổi sang kỹ năng khác hoặc chạm trần → không nhận tăng trưởng sai. Gói cũ có HLV → không tính hai lần cùng lợi ích hay phí. |
| TC-05 | 06–08 | CLB không nhượng bộ hoặc trả dưới ngưỡng → vẫn thấy bản gốc và hạn, không tự ký hoặc bỏ lời mời. Đổi đại diện không cho trả giá lại. |
| TC-06 | 07–09 | Lương cao hơn nhưng ròng thấp hơn → hiện đúng cả hai. Ký bản gốc không phí. Ký qua đại diện rồi bấm lại → một hợp đồng, một khoản phí. |
| TC-07 | 09, 10 | Quyết toán rồi tải lại → lương, thưởng, chi phí và thời hạn chỉ cập nhật một lần. Vốn kinh doanh không dùng như tiền mặt. |
| TC-08 | 01–11 | So tua với từng tuần, có lưu/tải trước và sau mốc. Cùng lựa chọn → cùng tiến bộ, tiền, quyền thuê, hạn và kết quả. Xem trước không tiêu hao RNG. |

Chưa chạy các ca này. Đo số lần buộc xác nhận trong tuần thường, số hạn bỏ lỡ khi tua và khả năng người chơi giải thích chênh lệch thu nhập sau phí. Mục tiêu thử là không có xác nhận tuần thường, không mất quyền ký do tua.

## 6. Bổ sung sau rà soát độc lập của BA

Mục 11 đã thống nhất nguyên tắc giáo án và mở khóa. Chi tiết ủy quyền ở mục 12 và cách xử lý bên dưới là đề xuất nghiệm thu.

| Ca | BR | Quy tắc bổ sung và ngoại lệ |
|---|---|---|
| TC-09 | 03 | Tua vượt hai cấp rồi tụt → giữ cả hai, gộp thông báo, không nhắc lại. Xét riêng từng chuyên môn HLV và đại diện. |
| TC-10 | 04, 05, 09 | HLV vắt qua hai mùa, đổi gói sát quyết toán → giữ dinh dưỡng, không trùng phí hay hệ số HLV. Kiểm tra ngày tập trùng hạn, nghỉ, chấn thương và giải nghệ giữa kỳ theo D-01. |
| TC-11 | 06–08 | Trước ủy quyền thấy chuyên môn, phí và giới hạn quyền. Nhắc một lần trước hạn, không tự gia hạn. Tự trả giá và đại diện dùng chung một lượt, tải lại sau trả giá không làm mới lượt. Kết quả y hệt bản gốc → ký gốc miễn phí. |
| TC-12 | 07–09 | Tiền mặt khả dụng thiếu dù có vốn kinh doanh → báo số thiếu, không ký dở, không trừ phí, giữ đề nghị đến hạn. Đủ đúng giá thì được ký. |

## 7. Quyết định còn mở và rủi ro

- D-01 · Cao × cao. Trùng gói hoặc thu sai kỳ. Đề xuất tách phần HLV, giữ dinh dưỡng, báo giá trọn đợt. Tính từ ngày bắt đầu đến trước ngày hết hạn. Nghỉ và chấn thương vẫn tính thời gian. Cần chốt hoàn phí khi giải nghệ, đổi hoặc hủy sớm.
- D-02 · Vừa × cao. So hợp đồng khác thời hạn dễ gây hiểu sai. Đề xuất ngưỡng theo lương ròng bình quân năm, hiện cả tổng bảo đảm và thời hạn. Tổng sau phí = lương bảo đảm cả kỳ + thưởng ký chắc chắn − hoa hồng. Cần chốt ngày thu, tỷ lệ, cơ sở tính phí và làm tròn theo £ hay nghìn £.
- D-03 · Cao × cao. Quyền thuê, hợp đồng và lượt trả giá có thể cần dữ liệu lưu mới. Rà tương thích và xin duyệt trước khi thay save. Không dùng dữ liệu thử để sửa sự nghiệp thật.

BA tiếp theo lập bảng ngày hiệu lực, thu chi và quyền quyết định cho từng luồng, truy vết theo BR/TC. Chưa triển khai luật hay thay roadmap.

## 8. Liên hệ với việc thi đấu nhiều vị trí

[Thiết kế đã thống nhất](DESIGN_BIBLE.md#playing-multiple-positions) cho phép cầu thủ xin thử vị trí từ mùa đầu. HLV đội bóng quyết định xếp người. Giáo án và HLV cá nhân giúp luyện vai mong muốn. Việc luyện hoặc đá thử giữ nguyên vị trí sở trường và độ quen các vai đã học. Nhờ người đại diện tìm đội cho mượn theo vị trí vẫn là đề xuất mở. Chưa triển khai luồng xin thử vị trí.

## 9. Chủ động từ mùa đầu

Hai hướng đã duyệt, chưa triển khai. Cầu thủ có thể xin nhận hoặc trao lại một trách nhiệm chiến thuật, rủ đồng đội tập chung và đề nghị được đá cùng nhau. HLV đội bóng quyết định phạm vi thử và đội hình. Cả hai hướng đều dùng được khi giữ nguyên vị trí và vai trò.

**Còn mở.** Thời lượng thử, cách HLV đánh giá hiệu quả, chi phí buổi tập chung và điều kiện đồng đội nhận lời. [Ví dụ và đánh đổi ở mục 15–16](GAMEPLAY_IDEAS.md#chủ-động-định-hình-sự-nghiệp-từ-mùa-đầu)
