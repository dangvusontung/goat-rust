# Ý tưởng chơi thử · Become the GOAT

06/12/2026 · Lead GOAT · Bản nháp trên Rust 5fec7b0. Các đề xuất dưới đây chưa được triển khai hay đưa vào roadmap. Không phụ thuộc kịch bản trận tạm. Các con số là tham số thử nghiệm.

## Ba ý tưởng đã bàn

### 01 · Số 9 học cách bạn chơi
Bạn đá cánh. Chuyền sớm nhiều lần khiến số 9 bắt đầu chạy sau lưng trung vệ sớm hơn. Giữ bóng phối hợp khiến anh lùi lại làm tường. Thấy trung vệ đứng lại, bạn có thể chọc khe. Thấy anh ta đuổi theo số 9, bạn có thể tự đột phá vào khoảng trống.

Thử một trận, một đồng đội, hai kiểu chạy. Hiện cả đường chạy lẫn phản ứng của hậu vệ trước khi chọn. Xóa trí nhớ khi hết trận. Chỉ thử giữ qua mùa nếu người chơi đọc được dấu hiệu và đổi cách xử lý. Mục tiêu dài hạn là tạo một lý do cá nhân để ở lại CLB. [Core trận](../crates/goat-match/src/sim.rs) · Bible §6.

### 02 · Người kế nhiệm thành đồng đội
Ở tuổi 32, tranh suất số 9 với tiền đạo trẻ hoặc lùi về hộ công để cùng ra sân. Xem trước độ quen vai trò, kỹ năng và kế hoạch dùng người. Đổi vai tốn thời gian thích nghi, giảm cơ hội sút nhưng mở cơ hội kiến tạo.

Thử ba trận rồi được giữ vai mới hoặc trở lại. So số lần ra sân, dứt điểm và phối hợp với cầu thủ trẻ. Cần thêm luật phân suất đá và ghi nhận phối hợp. [Vai trò](../crates/goat-core/src/roles.rs) · Bible §5.2.

### 03 · Nếu năm ấy tôi ở lại
Khi giải nghệ, quay lại một kỳ chuyển nhượng thật và thử hướng còn lại. Giữ nguyên sự nghiệp gốc. So lần ra sân, phong độ, danh hiệu và thời gian gắn bó.

Thử ngay tại kỳ hiện tại bằng hai bản sao trong RAM, cùng seed, giáo án và chế độ tự đá trong một mùa. Đếm lần ra sân riêng với vòng đấu. Đây là hai diễn biến có thể xảy ra. Bản thử không cần lưu lịch sử. Muốn quay lại từ lúc giải nghệ phải có cách tái tạo quyết định cũ, cần duyệt riêng nếu đổi save. [Trạng thái sự nghiệp](../crates/goat-core/src/state.rs) · Bible §2.3, §8.1.

## Ba hướng mới

### 04 · Đổi một phần lương lấy lời hứa của HLV
Khi ký, chọn lương cao và vai trò linh hoạt hoặc lương thấp hơn kèm cam kết được thử ở vai sở trường. Trước khi ký thấy điều kiện cụ thể. Sau mỗi trận thấy CLB đã thực hiện bao nhiêu lần. Nếu CLB thất hứa, bạn được yêu cầu ra đi mà không chịu phạt danh tiếng thông thường, hoặc cho HLV thêm thời gian.

Thử một đề nghị với hai điều khoản. Cam kết đúng vai ở 3 trong 5 trận đủ điều kiện, loại các trận chấn thương hoặc treo giò. Cần luật phân vai và theo dõi cam kết. Quyền yêu cầu ra đi không bảo đảm có đội mua. Đây là cách cụ thể hóa lời hứa đã có trong [Bible §8.4](DESIGN_BIBLE.md#L320).

### 05 · Lần đầu khoác áo tuyển
Sau khi được triệu tập, CLB còn một trận quan trọng ngay trước đợt tập trung. Xin nghỉ để giữ sức hoặc đề nghị ra sân. Thấy lịch, năng lượng và mức hồi phục dự kiến. Sau đợt tuyển xem mình đã ra sân cho bên nào và còn bao nhiêu sức khi trở về.

Thử một tuần có hai trận, hai phương án, HLV giữ quyền chọn đội hình. Nghỉ không bảo đảm suất tuyển. Cần nối tải thi đấu giữa hai đội. [Luồng đội tuyển](../crates/goat-tui/src/national_dispatch.rs) · Bible §4.1, §5.4.

### 06 · Đối thủ cùng thế hệ đề nghị chơi chung
Chỉ xuất hiện khi đã có đối thủ nổi lên và CLB của người đó thực sự gửi đề nghị. Xem vai trò hai người và vị trí có thể cạnh tranh. Ở lại để đối đầu hoặc ký để thử cùng giành danh hiệu. Cuối mùa đối chiếu thành tích riêng với thành tích chung.

Thử một kỳ chuyển nhượng và một mùa. Cần nối danh tính, CLB và suất đá của đối thủ với đội hình. Không tạo đối thủ bắt buộc ở mọi seed. [Luật đối thủ](../crates/goat-world/src/rival.rs) · [Bible §7.4](DESIGN_BIBLE.md#L269).

## Cách chọn thử nghiệm

Về nhịp trận, theo mục 10. Có thể thử 01 sau. Nếu thử ngoài sân trước, chọn 04. Sau lượt chơi, hỏi người chơi nhớ dấu hiệu nào, quyết định nào làm thay đổi lựa chọn tiếp theo và có tự thử nhánh kia không. Chưa có bằng chứng về độ hấp dẫn. Kết quả sự nghiệp do Rust quyết định, kiểm tra lặp cùng seed và thao tác. Mọi thay đổi save hoặc hệ thống lớn cần chủ dự án quyết định trước.

## Cải tiến trực tiếp trên luật Rust đang chạy

Ba phương án dưới đây độc lập với 01–06. Chưa triển khai. Mục 07 được giữ để tra lại đề xuất cũ.

### 07 · Tự đá tới thời điểm muốn can thiệp (đã thay bằng mục 10)
[auto_play_match](../crates/goat-match/src/sim.rs#L685) lặp trên cùng trạng thái trận và cùng hàm advance_beat. Thử dừng một lần trước pha đầu từ phút 60 nếu hòa hoặc cách một bàn. Người chơi nhận quyền đá tiếp hoặc giao lại. Giữ nguyên trạng thái và RNG. Nếu không có thời điểm phù hợp, đá hết tự động. Kiểm tra cùng seed, bấm giao lại phải khớp tự đá hoàn toàn.

### 08 · Giáo án giảm tải sớm
[Tuần tập](../crates/goat-core/src/week.rs) và [tua tuần](../crates/goat-core/src/state.rs#L746) đã tự hạ cường độ khi kiệt sức. Thử trong một đợt tua, cho chọn giữ luật hiện tại hoặc giảm một bậc sớm hơn ngưỡng kiệt sức, phục hồi thì trả về tải gốc. Ưu tiên luật kiệt sức gốc, tránh giảm hai lần. So tăng trưởng cộng dồn, năng lượng và tuần nghỉ trên cùng seed, giữ các điểm dừng hiện có.

### 09 · Đối chiếu hai hợp đồng ở tuổi 33
[Kỳ chuyển nhượng](../crates/goat-tui/src/main.rs#L2915) và [điều kiện giải nghệ](../crates/goat-core/src/state.rs#L1535) đã có dữ liệu. So ở lại và nhận đề nghị theo lương, điều kiện tập, tuổi dự kiến hết hạn, điểm trung thành theo cùng giả định thời gian. Không dự báo danh hiệu hay bảo đảm gia hạn. Tính trên bản sao, kiểm tra xem trước không làm đổi trạng thái hoặc RNG.

### 10 · Trận tự diễn ra, cầu thủ can thiệp theo diễn biến

**Định hướng đã thống nhất.** Đồng hồ và sự kiện tự chạy từng phút. Không ấn định số lượt chọn hay phút bắt đầu can thiệp. Có thể nhiều phút chỉ theo dõi, rồi quyết định hai lần trong cùng một đợt bóng. Bỏ qua nội dung tình huống tạm.

**Cách mô phỏng đề xuất.** Theo dõi từng đợt bóng. Mỗi phút có thể có nhiều sự kiện hoặc không có sự kiện nổi bật. Cập nhật bàn thắng ngay lúc xảy ra để tỷ số tác động đến lối chơi tiếp theo.

| Điều cần quyết định | Yếu tố chi phối |
|---|---|
| Đội nào áp đặt lối chơi | Sức mạnh từng tuyến, chiến thuật, mức áp sát, quân số, tỷ số và thời gian còn lại |
| Bóng đi đâu | Quyền kiểm soát, khu vực bóng, vị trí cầu thủ, khoảng trống và sức ép |
| Khi nào cần người chơi | Vai trò, đường chạy trước, người kèm, khả năng quan sát và chuyền của đồng đội |
| Hành động thành hay bại | Kỹ năng, thể lực, tâm lý, đối thủ trực tiếp, trọng tài và ngẫu nhiên theo seed |

Chỉ dừng khi cầu thủ có thể tác động, có ít nhất hai phương án với đánh đổi khác nhau và có dấu hiệu để đọc trước khi chọn. Áp dụng cả lúc không bóng và lúc phòng ngự. Hiện hệ quả rồi tự chạy tiếp. Tua nhanh đoạn ít diễn biến.

Ví dụ, tiền đạo chạy sau lưng trung vệ. Nếu trung vệ theo, đồng đội có thể tận dụng khoảng trống. Nếu trung vệ đứng lại và đường chuyền tới nơi, người chơi quyết định tiếp. Nếu người chuyền bị ép quay về, đợt bóng tiếp tục, tiền đạo đã tốn sức. Khi đồng đội thiếu lối thoát, lùi làm tường có thể hợp lý hơn.

**Phạm vi thử, chưa triển khai.** Mô phỏng độc lập 15 phút theo khu vực sân, một vai trò, hai lối chơi. Cùng seed và thao tác phải tái hiện được. Đổi riêng đường chạy rồi so người nhận bóng, khu vực bóng và lần can thiệp kế tiếp. Thử lại trước hàng thủ dâng cao và lùi sâu. Đo thời gian chờ, hỏi người chơi vì sao trận dừng và họ đã tạo khác biệt gì.

[Design Bible §6](DESIGN_BIBLE.md#L186) · [Thiết kế trận](MATCH.md#L33). Rust hiện [sinh chuỗi pha đầu trận](../crates/goat-match/src/sim.rs#L517) và [tính thêm bàn khi kết thúc](../crates/goat-match/src/sim.rs#L705). Giữ các luật kỹ năng, thể lực, tâm lý và kỷ luật để thử lại. Việc thay bộ điều phối trận hoặc đổi save cần quyết định riêng của chủ dự án.

[Yêu cầu nghiệp vụ và đầu bài cho BA](BRD_MATCH_FLOW.md)

### 11 · Giáo án lâu dài và HLV cá nhân theo trình độ

**Định hướng đã thống nhất.** Giáo án giữ nguyên đến khi người chơi đổi. Có thể hẹn xem lại sau vài tháng. Nhắc một lần trước hạn, không dừng lịch. Tự đá hoặc tua vẫn tập một lần mỗi tuần đủ điều kiện, kể cả tuần hai trận. Nghỉ chủ động một tuần rồi trở lại giáo án.

**Mở khóa và thuê là hai quyết định riêng.** HLV càng danh tiếng càng yêu cầu trình độ cao. Đạt ngưỡng kỹ năng tương ứng hoặc trình độ tổng thể (OVR) là đủ. Hiện cả hai mốc và tiến độ. Kiểm tra từ lúc tạo cầu thủ và khi chỉ số thay đổi, kể cả lúc tua. Báo một lần, giữ quyền thuê suốt sự nghiệp dù chỉ số giảm. Đủ trình độ nhưng thiếu tiền vẫn giữ quyền thuê. Không tự ký.

**Thông số thử cho HLV dứt điểm, chưa cân bằng**

| Danh tiếng | Điều kiện |
|---|---|
| Địa phương | Mở từ đầu |
| Trong nước | Dứt điểm ≥60 hoặc OVR ≥70 |
| Quốc tế | Dứt điểm ≥78 hoặc OVR ≥85 |

**Bản thử đề xuất.** Một suất HLV, hợp đồng ba tháng, nhắc trước bảy ngày. Trước khi ký hiện chuyên môn, dư địa phát triển, tổng phí và tiền còn lại. HLV hỗ trợ khi tập đúng kỹ năng, không vượt tiềm năng. HLV danh tiếng có lợi thế khi kỹ năng đã cao. Nhắc nếu đổi giáo án bỏ kỹ năng được hỗ trợ. Hết hạn thì ngừng hỗ trợ và thu phí, không tự gia hạn. Giáo án vẫn chạy. Báo tổng tiến bộ trong kỳ, chỉ tách đóng góp của HLV nếu đo được.

**Cần chốt trước triển khai.** [Rust hiện có gói đầu tư chung](../crates/goat-core/src/tuning.rs#L282) và [quyết toán theo mùa](../crates/goat-core/src/state.rs#L1015). Cần xác định cách tính phí và hiệu quả tránh cộng đôi với HLV trong gói cũ. Quyền thuê vĩnh viễn và thời hạn hợp đồng phải giữ được khi tải lại. Nếu cần đổi save, trình chủ dự án duyệt riêng.

### 12 · Người đại diện theo trình độ và danh tiếng

**Nguyên tắc.** Áp dụng cách mở khóa ở mục 11. [Design Bible §8.4](DESIGN_BIBLE.md#L323) cho phép tự thương lượng hoặc ủy quyền. [TUI hiện có đề nghị và gia hạn](../crates/goat-tui/src/main.rs#L2915). Các luật người đại diện dưới đây là đề xuất, chưa triển khai.

**Mở khóa.** Địa phương mở từ đầu. Trong nước và quốc tế yêu cầu OVR hoặc danh tiếng chuyên môn đạt mốc tương ứng. Hiện tiến độ cả hai, báo một lần, giữ quyền thuê dù phong độ hay trình độ giảm. Xét cả khi tạo và tua. Chưa chốt ngưỡng. Mở khóa không tự thuê, không tăng số đề nghị.

**Ủy quyền.** Chọn một người cho một kỳ chuyển nhượng, đặt ưu tiên lương hoặc thời hạn và mức tối thiểu chấp nhận. Hiện chuyên môn, hoa hồng và giới hạn quyền trước khi thuê. Đại diện làm việc trên đề nghị thật, trong khả năng chi trả và giới hạn thời hạn của CLB. Chuyên môn ảnh hưởng khả năng đạt nhượng bộ. Không hứa đạt mục tiêu. Cho tự thương lượng cùng phạm vi điều khoản. Đại diện không tự ký, từ chối, gây sức ép hoặc giấu đề nghị dưới ngưỡng.

**Bản thử.** Một CLB, hai kiểu đại diện giỏi đàm phán lương hoặc thời hạn, một lượt trả giá. So đề nghị gốc còn hiệu lực và đề nghị mới theo lương, số năm, tổng thu nhập bảo đảm sau phí, tuổi hết hạn. Giữ đề nghị gốc đến hạn trong bản thử. Chỉ thu phí một lần khi người chơi ký phương án đã thương lượng qua đại diện. Hết kỳ tự ngừng ủy quyền, không tự gia hạn. Không có đề nghị thì không thu phí. Không hỏi mỗi tuần, nhắc một lần trước hạn và dừng tua nếu còn quyết định sắp mất hiệu lực.

**Kiểm chứng.** Cùng đầu vào, seed và chỉ dẫn cho cùng kết quả. Thử CLB không nhượng bộ, đề nghị dưới ngưỡng, phí làm lương ròng thấp hơn tự ký, ký lặp và hết hạn. Chặn thương lượng lặp cùng đề nghị để quay lại kết quả ngẫu nhiên. Trước tích hợp cần chốt cơ sở tính phí, hạn mức CLB và dữ liệu lưu quyền thuê, ủy quyền, kết quả thương lượng. Đổi save cần duyệt riêng.

[Yêu cầu nghiệp vụ chung cho mục 11–12](BRD_CAREER_SERVICES.md)

## Chủ động định hình sự nghiệp từ mùa đầu

### 13 · Xin thử vị trí và thi đấu nhiều vị trí

**Đã thống nhất hướng thiết kế · chưa triển khai.** Ngay mùa đầu, cầu thủ có thể đề nghị HLV đội bóng cho thử vị trí và vai trò mình muốn. HLV có thể đồng ý, từ chối kèm lý do hoặc đề nghị cho vào sân từ ghế dự bị. Người chơi cân nhắc cơ hội ra sân ở vị trí đội đang thiếu với thời gian chờ để chơi đúng sở trường.

**Ví dụ.** Trong cùng mùa, một cầu thủ có thể đá ST → LM → LB → ST. Vị trí sở trường được giữ nguyên. Mỗi trận có vị trí, bên sân và vai trò chiến thuật riêng. Đá thử ở hàng thủ vẫn giữ độ quen vai đã tích lũy ở hàng công. Kinh nghiệm trận đấu tính cho vai thực chơi. LM và LB lần lượt là vị trí bên trái của nhóm WM và FB.

**Phạm vi thử đầu tiên.** Một CLB, đổi vị trí giữa các trận. Tìm đội cho mượn và chuyển hẳn sở trường vẫn là đề xuất mở. [Quy tắc sự nghiệp](DESIGN_BIBLE.md#playing-multiple-positions) · [Kiểm chứng trong trận](MATCH.md#multi-position-match-assignments)

### 14 · Nhận ra khe chuyền và thực hiện đường chuyền

**Đề xuất kiểm thử core.** Dùng cùng thế hai đánh một, lần lượt điều khiển người cầm bóng và người chạy chỗ. Tách thời điểm khe mở, thời điểm người cầm bóng nhận ra nhờ Vision, chất lượng chuyền và kết quả dứt điểm. Khi người chơi chạy chỗ, dùng Vision của đồng đội cầm bóng.

**Đã đo trên Rust.** Ở pha căng ngang, tăng Vision giữ nguyên gợi ý và lựa chọn trên từng seed nhưng tăng số lần đồng đội ghi bàn. Chưa đo được thời điểm nhận ra khe chọc vì chưa có hành động chọc khe riêng. [Kết quả 1.000 seed và cách chạy lại](MATCH.md#vision-and-passing--live-engine-check-2026-12-06)

### 15 · Xin nhận và trao lại trách nhiệm chiến thuật

**Đã duyệt hướng · chưa triển khai.** Từ mùa đầu, giữ nguyên vị trí và xin HLV giao một việc cụ thể. Ví dụ, khi bạn nhận quyền phát động phản công, tiền đạo chạy sớm và một đồng đội lùi bọc lót. Nếu bạn giữ bóng quá lâu, đội thiếu người phía trên. Qua vài trận, HLV có thể mở rộng, giới hạn hoặc thu hồi quyền. Bạn cũng có thể xin trao lại.

### 16 · Chọn đồng đội để cùng giành suất

**Đã duyệt hướng · chưa triển khai.** Rủ một đồng đội tập chung rồi đề nghị HLV thử xếp cả hai. Thời gian tập có hạn. Chọn đàn anh sắp giải nghệ để tận dụng mùa này hay cùng một cầu thủ trẻ xây dựng quan hệ lâu dài? HLV quyết định đội hình. Nếu hai người cùng giúp đội chơi tốt hơn, họ có lý do để tiếp tục đá cùng nhau và cân nhắc ở lại khi có lời mời chuyển nhượng.

[Thiết kế chung](DESIGN_BIBLE.md#player-initiative-from-season-one) · [Phép thử trên sân](MATCH.md#tactical-responsibility-and-partnerships)
