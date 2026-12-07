# Quyết định nghề nghiệp và tập luyện

Bản BA đề xuất · 06/12/2026 · [Ý tưởng 03, 04, 08, 09, 11, 12](GAMEPLAY_IDEAS.md). Người chơi cần biết mình đánh đổi gì khi đổi đội, thuê dịch vụ hoặc điều chỉnh tải tập. Bản thử đạt khi người chơi phân biệt được thu nhập đã cam kết với kết quả giả định, giải thích được tải thực tế và biết lúc nào mình có quyền ra đi.

FR là hành vi cần có trong phạm vi thử. AC cùng số là ca nghiệm thu tương ứng, chưa chạy. Các lựa chọn bổ sung của BA đều chờ duyệt. Mục 11 giữ nguyên định hướng đã thống nhất. [BRD dịch vụ §2–7](BRD_CAREER_SERVICES.md) là nguồn chi tiết cho BR và TC ở 11–12. Thử trong bộ nhớ trước. Mọi thay đổi định dạng lưu cần duyệt riêng.

## 03 · Thử một ngã rẽ chuyển nhượng

[Luồng chuyển đội](../crates/goat-core/src/state.rs#L898) đổi CLB, cơ sở tập, tiền và danh tiếng với CĐV. [Đề nghị TUI](../crates/goat-tui/src/main.rs#L2882) phụ thuộc mùa và trạng thái. Chỉ seed thế giới chưa mô tả quyết định cũ.

| Yêu cầu | Nghiệm thu |
|---|---|
| FR03.1 · Tại kỳ hiện tại, chọn ở lại và một lời mời thật đến CLB khác. Nếu cả hai hợp lệ, sao hai bản từ ngay trước quyết định, gồm thế giới, lịch, trạng thái bộ sinh số ngẫu nhiên (RNG), giáo án và dịch vụ. Tự đá cùng một mùa, cùng quy tắc xử lý quyết định phụ. | AC03.1 · Không có lời mời hoặc không thể ở lại → nêu lý do. Đổi thứ tự chạy, chạy lại hoặc hủy → trạng thái, RNG và tệp lưu gốc nguyên vẹn. Mỗi nhánh lặp lại cho cùng kết quả. |
| FR03.2 · Ghi rõ hai kịch bản giả định. So vòng đã qua, trận có vào sân, phong độ cuối kỳ, danh hiệu đạt trong kỳ và thời gian liên tục ở CLB đến cuối kỳ. Hiện mốc dừng từng nhánh. | AC03.2 · Hai trận, dự bị không vào một trận và vào sân một trận → một lần ra sân. Giải nghệ sớm → báo ngày kết thúc. Thiếu dữ liệu → ghi chưa đo được. |
| FR03.3 · Đích sau giải nghệ, ngoài bản thử. Chọn kỳ có dữ liệu trước quyết định, phương án đã ký và phương án còn lại khi ấy. Hiện lịch sử thật riêng với mô phỏng. | AC03.3 · Chỉ mở kỳ tái tạo được trạng thái và lựa chọn hợp lệ theo phiên bản luật tương ứng. Thiếu lịch sử hoặc sai phiên bản → khóa kỳ, giữ nguyên hồ sơ giải nghệ. |

Đề xuất giữ nguyên giáo án, bỏ qua giao dịch tùy chọn, dừng và ghi lý do khi gặp quyết định bắt buộc chưa có luật tự xử lý. Cùng seed ban đầu vẫn có thể dẫn tới diễn biến khác. Cần chọn lưu trạng thái tại kỳ hay phát lại lịch sử trước khi mở FR03.3.

## 04 · Đổi lương lấy cam kết về vai trò

[Bible §8.4](DESIGN_BIBLE.md#L320) có lời hứa. [Yêu cầu chuyển đội hiện tại](../crates/goat-core/src/state.rs#L890) tăng bậc gây sức ép, số yêu cầu và chỉ số kỷ luật. [Nhóm đánh giá trung thành](../crates/goat-meta/src/pantheon.rs#L58) còn trừ điểm theo số yêu cầu. Cần phân biệt quyền do vi phạm với gây sức ép thông thường.

| Yêu cầu | Nghiệm thu |
|---|---|
| FR04.1 · Một CLB đưa hai gói cùng thời hạn. Hiện lương năm, phần lương bỏ, vai sở trường tại lúc ký, chỉ tiêu, trận được tính và quyền nếu vi phạm. Chỉ gói lương thấp đã ký kích hoạt cam kết. | AC04.1 · Xem, hủy hoặc ký gói linh hoạt → không có bộ đếm. Đổi vị trí theo 13 sau ký → vai cam kết giữ nguyên. |
| FR04.2 · Đề xuất tính năm trận chính thức kế tiếp của CLB khi đủ sức và không bị treo giò lúc chốt đội hình. Đủ điều kiện nhưng không được chọn vẫn tính một trận. Có thời gian thi đấu thực ở vai cam kết tính một lần. Sau trận báo số đạt, số đủ điều kiện và lý do bỏ qua. | AC04.2 · Trong bảy trận có một chấn thương trước trận, một treo giò, hai trận đúng vai, hai sai, một ngồi ngoài → 2/5, thất hứa. Đổi vai hai lần cùng trận hoặc tải lại → chỉ tính một lần. Đủ ba lần → hoàn thành. |
| FR04.3 · Khi hết năm trận và chưa đạt, dừng tua cho chọn yêu cầu ra đi miễn phạt hoặc cho thêm thời gian. Đề xuất gia hạn một lần thêm hai trận đủ điều kiện, giữ số đã đạt. Hết gia hạn vẫn thiếu → giữ quyền xin đi. | AC04.3 · Từ 2/5, đá đúng vai thêm một trận → hoàn thành. Xin đi hai lần → ghi một yêu cầu miễn phạt, không tăng chỉ số kỷ luật hay bộ đếm chịu phạt trung thành. Không có bên mua → vẫn thuộc CLB. |

Đề xuất gắn lời hứa với CLB và hợp đồng. Đổi HLV giữ tiến độ. Chuyển đội, giải nghệ hoặc hết hợp đồng đóng cam kết và ghi lý do. Chốt mức giảm lương, số phút tối thiểu và cách xử lý người chơi tự từ chối vai trước tích hợp. Cần dữ liệu vai thực từ 10/13, không suy từ giáo án hoặc trách nhiệm ở 15. Mục 12 không được tự sửa lời hứa.

## 08 · Giảm tải trong một đợt tua

[Luật tuần](../crates/goat-core/src/week.rs#L128) ép tải thấp khi năng lượng dưới [20](../crates/goat-core/src/tuning.rs). [Tua tuần](../crates/goat-core/src/state.rs#L749) dừng khi có sự kiện đáng chú ý.

| Yêu cầu | Nghiệm thu |
|---|---|
| FR08.1 · Mặc định giữ luật cũ. Nếu bật sớm, xét năng lượng đầu buổi E và ngưỡng thử T > 20. Nghỉ hoặc không đủ điều kiện → bỏ buổi. E < 20 → thấp. 20 ≤ E < T → giảm một bậc từ tải gốc, sàn thấp. E ≥ T → tải gốc. | AC08.1 · Với tải cao và T = 35 để thử, E lần lượt 19, 20, 34, 35 → thấp, vừa, vừa, cao. Hai tuần ở 34 vẫn vừa. Tải thấp giữ thấp. |
| FR08.2 · Giữ nguyên giáo án 11 và mọi điểm dừng. Hiện tải thực, lý do, tuần đã chạy. Kết thúc hoặc dừng đợt thì bỏ lựa chọn tạm. | AC08.2 · So hai chế độ cùng seed, giáo án và số tuần thực chạy. Ghi tăng trưởng cộng dồn, năng lượng cuối tuần và số tuần nghỉ. Có sự kiện tuần hai → dừng đúng tuần hai. Tắt chế độ → kết quả và RNG như luật cũ. |

Chưa chốt T. Nếu hai đợt dừng khác nhau, so đến tuần chung cuối cùng và báo riêng nguyên nhân dừng.

## 09 · So hợp đồng ở tuổi 33

[TUI](../crates/goat-tui/src/main.rs#L2891) loại phong độ dưới 55 hoặc tuổi từ 34, vẫn có thể không có lời mời ở 33. [Luật giải nghệ](../crates/goat-core/src/state.rs#L1535) xét hết hợp đồng từ tuổi 34 và tuổi trần 40. [Điểm trung thành Legacy](../crates/goat-meta/src/legacy.rs#L128) dùng số CLB và thời gian gắn bó dài nhất. [Bộ đếm hiện tại](../crates/goat-core/src/state.rs#L871) tăng khi tổng kết mùa và không tách chuỗi ở CLB mới khi chuyển đội.

| Yêu cầu | Nghiệm thu |
|---|---|
| FR09.1 · Trên bản sao, đối chiếu phần còn lại của hợp đồng hoặc gia hạn có thật với một lời mời còn hạn. Hiện lương năm, điều kiện tập, số mùa, tuổi hết hạn dự kiến, thu nhập sau phí theo 12 và cảnh báo giải nghệ. Không giả định gia hạn hay dự báo danh hiệu. | AC09.1 · Đầu mùa tuổi 33, còn một mùa so với ba mùa, giả định một năm mỗi mùa → tuổi hết hạn 34 và 36. Không có phương án ở lại hợp lệ → không dựng hợp đồng giả. Mở/đóng lặp → trạng thái và RNG không đổi. |
| FR09.2 · Đề xuất so điểm Legacy tại cuối thời hạn ngắn hơn, giới hạn bởi tuổi trần, giả định không đổi đội thêm. Hiện số CLB, chuỗi dài nhất và mốc so. Tách điểm này khỏi đánh giá theo số lần xin đi. | AC09.2 · Đã ở CLB đầu ba mùa, so sau một mùa → ở lại có chuỗi bốn, chuyển có chuỗi dài nhất ba, điểm lần lượt 100 và 95 theo công thức hiện tại. Thiếu lịch sử đáng tin → ẩn điểm và giải thích. |

Cần xác minh chuỗi liên tục và cách quyết toán mùa dở trước khi phát hành điểm dự kiến. Dùng cùng dữ liệu gắn bó cho 03.

## 11–12 · Giáo án, HLV cá nhân và người đại diện

[BRD §4](BRD_CAREER_SERVICES.md#L32) ghi nhận gói HLV chung, hai luồng nhận lương và tự đá có thể thành tuần nghỉ. Bảng dưới nối ngày hiệu lực và quyền quyết định với các ca trong BRD. Giá, hệ số, ngưỡng và ngày thu là thông số thử.

| Yêu cầu và thời điểm | Nghiệm thu và truy vết BRD |
|---|---|
| FR11.1 · Giáo án chạy đến khi đổi. Đổi sau buổi áp dụng tuần kế. Nhắc xem lại một lần, không dừng lịch. Nghỉ một tuần rồi trở lại. | AC11.1 · Tuần hai trận, tự đá rồi tua với 08 → một buổi theo tải thực. Nghỉ → không tập bù. BR-01–02, TC-01–02. |
| FR11.2 · Mở địa phương từ đầu. Xét kỹ năng hoặc OVR khi tạo và lúc thay đổi. Hiện tiến độ cả hai, báo một lần và giữ quyền vĩnh viễn. | AC11.2 · Dùng AS-01, thử riêng dứt điểm 60/78 và OVR 70/85. Tua vượt mốc rồi tụt, hết tiền → vẫn mở, chưa ký. BR-03, TC-03/09. |
| FR11.3 · Một suất ba tháng. Trước ký hiện chuyên môn, dư địa, phí và số dư. Đề xuất trả trọn khi ký. Hỗ trợ từ ngày ký đến trước ngày hết hạn, đúng kỹ năng, trong trần. Nhắc khi lệch chuyên môn và trước hạn bảy ngày. | AC11.3 · So cùng buổi ở kỹ năng cao còn dư địa → cấp cao có lợi thế. Qua mùa giữ dinh dưỡng, không trùng phí hay hiệu quả HLV. Ngày hết hạn không hỗ trợ, không gia hạn, giáo án tiếp tục. Báo tiến bộ kỳ, chỉ tách phần đo được. BR-04–05/09–11, TC-02/04/07/10. |
| FR12.1 · Như FR11.2 nhưng xét danh tiếng chuyên môn hoặc OVR. Mỗi kỳ chọn một đại diện giỏi lương hoặc thời hạn, hoặc tự trả giá cùng phạm vi. Trước ủy quyền hiện phí, giới hạn quyền, ưu tiên và mức sàn. | AC12.1 · Đạt riêng từng mốc khi tạo hoặc tua → mở vĩnh viễn, số lời mời giữ nguyên. Không có lời mời → không thu phí. BR-03/06/08, TC-03/09/11. |
| FR12.2 · Một lượt chung cho mỗi lời mời thật, kể cả hai gói ở 04. Chuyên môn ảnh hưởng cơ hội nhượng bộ trong trần CLB. Giữ bản gốc đến hạn. Hiện kết quả dưới sàn, so theo 09 và tổng bảo đảm sau phí theo D-02. | AC12.2 · CLB giữ giá hoặc lương tăng nhưng ròng giảm → thấy cả hai. Đổi người, đổi gói, tải lại không làm mới lượt. Cùng seed và chỉ dẫn cho cùng kết quả. BR-06–08/10, TC-05–06/08/11. |
| FR12.3 · Chỉ người chơi ký, từ chối hay gây sức ép. Nhắc một lần và dừng tua trước khi mất quyền ký. Đề xuất thu phí lúc ký kết quả mới qua đại diện. Cuối kỳ ngừng ủy quyền. | AC12.3 · Ký gốc, tự trả giá hoặc quá hạn → không phí đại diện. Thiếu tiền khả dụng → không ký dở. Bấm lặp → một phí, một hợp đồng. BR-07–10, TC-06–08/11–12. |

Trước tích hợp, chủ dự án chốt D-01–03 trong BRD, nguồn danh tiếng chuyên môn, trần thương lượng và ngưỡng mở đại diện. Kiểm tra lưu/tải ngay trước và sau mốc nhắc, ký, quyết toán và hết hạn. Mục tiêu thử là không thu trùng, không mất quyền do tua và không buộc xác nhận tuần thường.
