# Quyết định gắn với đồng đội, đối thủ và đội tuyển

Bản nháp 0.1 · BA gameplay · 06/12/2026 · Đối chiếu [ý tưởng gốc](GAMEPLAY_IDEAS.md) với Rust tại `5fec7b0`.

Người chơi cần thấy một lựa chọn hôm nay làm thay đổi cơ hội nào ở pha, trận hoặc mùa tiếp theo. Bốn phép thử dưới đây đo khả năng đọc và sử dụng thông tin đó. Chưa có kết quả chơi thử hay quyết định đưa các ý tưởng này vào lộ trình.

## Phạm vi và giả định

Mỗi dòng FR là yêu cầu bắt buộc **nếu chọn thử** ý tưởng tương ứng. AC cùng dòng là phép nghiệm thu. Các quy ước dưới đây là đề xuất BA để chạy thử, cần xác nhận trước khi dùng làm luật chính thức.

1. **01** dùng hai lần liên tiếp cùng kiểu xử lý trong các pha hợp lệ để đổi thói quen chạy. Trước đó số 9 chạy theo tình huống.
2. **02** thử ở tuổi 32 trên ba trận chính thức kế tiếp của CLB đã đá xong, tính cả trận vắng mặt. Thời hạn cố định giúp so cơ hội được chọn. Đây là cửa sổ quan sát riêng của 02, không thay luật thử vị trí ở 13.
3. **05** dùng một trận CLB được đánh dấu quan trọng trong lịch thử và một trận tuyển cùng tuần. Chỉ thử với lịch sử ra sân xác minh được.
4. **06** theo dõi từ ngày quyết định đến hết mùa đó. Dùng cùng khoảng ngày cho thống kê cá nhân của cả hai.

**FR-S / AC-S · Chung cho cả bốn.** Rust quyết định diễn biến. Chạy hai lần từ cùng trạng thái, seed và lựa chọn, một lần mở rồi đóng mọi phần xem trước nhiều lần. Kết quả, bộ đếm và trạng thái bộ sinh số ngẫu nhiên phải trùng. Gửi lại cùng quyết định hoặc kết quả trận không cộng lần hai. Nếu thiếu điều kiện mở, luồng chơi thường tiếp tục. Bản thử có thể dùng trạng thái tạm trong bộ nhớ. Mở rộng hệ thống hay đổi định dạng lưu cần chủ dự án duyệt riêng.

## 01 · Số 9 học cách bạn chơi

[Trạng thái trận và xử lý pha](../crates/goat-match/src/sim.rs#L500) đã giữ diễn biến, thể lực và kết quả. Cần nối hành động đã thực hiện với chuyển động của đúng cặp cầu thủ, trên luồng trận 10. Dùng cùng dấu hiệu khoảng trống và luật chuyền với 14.

| Yêu cầu | Tiêu chí nghiệm thu |
|---|---|
| FR01.1 Khi người chơi đá cánh và số 9 cùng có mặt, ghi kiểu xử lý đã thực hiện ở pha có thể phối hợp. Chuyền sớm khiến số 9 chạy sau lưng trung vệ sớm hơn. Giữ bóng chờ phối hợp khiến anh lùi làm tường. | AC01.1 Từ cùng tình huống, thực hiện hai lần chuyền sớm rồi hai lần giữ bóng. Pha hợp lệ sau mỗi cặp cho thấy kiểu chạy tương ứng. Chuyền bị cắt vẫn là hành động đã thực hiện. Xem lựa chọn và pha không liên quan không đổi bộ đếm. |
| FR01.2 Trước lúc can thiệp, cho thấy hướng chạy của số 9 và trung vệ giữ vị trí hay đuổi theo. Cơ hội xử lý phải phản ánh vị trí thật. | AC01.2 Dựng hai pha có cùng đường chạy. Trung vệ đứng lại và đường chuyền thông thì có thể chọc khe. Trung vệ kéo ra và lối vào trong thông thì có thể đột phá. Không bảo đảm xử lý thành công. |
| FR01.3 Chỉ dùng trí nhớ của cặp trong trận này. | AC01.3 Thay số 9 hoặc kết thúc trận thì người vào thay hoặc cặp ở trận sau bắt đầu chưa có thói quen. Khi một người rời sân không còn chỉ dẫn phối hợp với người đó. |

**Chơi thử** một trận có cả hai phản ứng phòng ngự. Ghi số người tự nhận ra dấu hiệu và đổi cách xử lý phù hợp trên số người gặp cả hai. Chỉ cân nhắc trí nhớ qua mùa nếu quan sát được cả hai hành vi. Việc tập chung ở 16 là quyết định riêng.

## 02 · Người kế nhiệm thành đồng đội

[Độ quen vai trò](../crates/goat-core/src/roles.rs#L121) có hệ số và bậc tăng. [Thiết kế đa vị trí](DESIGN_BIBLE.md#L162) yêu cầu giữ năng lực cũ. Cần dùng chung luật phân suất của HLV, thử vị trí ở 13 và dữ liệu phối hợp ở 16.

| Yêu cầu | Tiêu chí nghiệm thu |
|---|---|
| FR02.1 Khi đang đá số 9, có tiền đạo trẻ cùng CLB tranh suất và sơ đồ cho phép đá hộ công, so hai kế hoạch. Hiện kỹ năng liên quan, độ quen từng vai và dự kiến sử dụng cả hai. | AC02.1 Thiếu đối thủ cạnh tranh hoặc sơ đồ phù hợp thì không mời thử. Chọn tranh suất giữ vai cũ. Đề nghị lùi về hộ công chỉ bắt đầu thử khi HLV đồng ý. |
| FR02.2 Áp dụng độ quen vai đang đá. Khi đá hộ công, cầu thủ nhận bóng sâu hơn, có ít cơ hội trực tiếp sút và thêm cơ hội chuyền cho tiền đạo. HLV vẫn chọn từng trận. | AC02.2 Trong hai tình huống thử cùng sơ đồ, đổi vai làm đổi vị trí nhận bóng và phương án kết thúc pha. Vai mới chưa quen dùng đúng hệ số hiện có. Không xóa kinh nghiệm số 9, không ấn định số bàn hay kiến tạo. |
| FR02.3 Sau ba trận, tổng hợp theo vai thực đá rồi cho giữ nguyện vọng mới hoặc quay về vai cũ. | AC02.3 Đá hai trận, dự bị không vào một trận thì báo 2/3 lần ra sân. Hiện số cú sút, kiến tạo, số trận cùng có mặt trên sân và đường chuyền thành công giữa hai người. Không có phút chung thì ghi chưa có cơ sở so phối hợp. Trận hoãn chưa tính. Một người rời CLB thì kết thúc sớm, ghi số trận thực tế và lý do. |

**Chơi thử** hai kế hoạch từ cùng mốc. So số lần được chọn, cú sút và phối hợp. Hỏi người chơi dùng bằng chứng nào để giữ hoặc đổi vai. Bảng trong sự nghiệp chỉ hiển thị các trận đã xảy ra.

## 05 · Lần đầu khoác áo tuyển

[Luồng vòng loại](../crates/goat-tui/src/national_dispatch.rs#L146) xử lý từng lượt. [Luật hiện tại](../crates/goat-core/src/state.rs#L1062) cộng lượt khoác áo khi được gọi, chỉ cộng bàn khi đá chính. [Cuối mùa](../crates/goat-core/src/state.rs#L1108) cộng dồn lượt vào sự nghiệp. Cần tách danh sách triệu tập, đội hình xuất phát và việc thực sự vào sân.

| Yêu cầu | Tiêu chí nghiệm thu |
|---|---|
| FR05.1 Sau triệu tập, trước trận CLB, cầu thủ chưa ra mắt xem ngày hai trận, năng lượng hiện tại và dự kiến hồi phục tới trận tuyển theo giả định nghỉ hoặc thi đấu có ghi số phút. Gửi nguyện vọng nghỉ hoặc ra sân. | AC05.1 Đã ra mắt hoặc chưa được gọi thì không mở. HLV CLB phản hồi nguyện vọng và lý do nếu từ chối. Nghỉ ở CLB vẫn có thể ngồi dự bị cả trận tuyển. |
| FR05.2 Dùng một dòng thời gian năng lượng theo tải thực tế ở hai đội, gồm tập và hồi phục giữa các mốc. | AC05.2 Xin nghỉ nhưng vẫn đá thì tính tải đã đá. Năng lượng trước trận tuyển bằng mức sau trận CLB đã điều chỉnh theo lịch giữa hai trận. Hoãn trận hoặc chấn thương làm đổi lịch thì cập nhật dự kiến. Không tính tải trận bị hủy hay hồi phục cùng ngày hai lần. |
| FR05.3 Khi trở về, hiện lần ra sân, phút thi đấu từng bên và năng lượng còn lại. Chỉ ghi ra mắt ở lần đầu thực sự vào sân cho tuyển. | AC05.3 Dự bị không vào sân được 0 lượt, lần triệu tập sau vẫn có thể ra mắt. Vào thay và ghi bàn được 1 lượt và 1 bàn. Chốt mùa giữ đúng tổng và không phát lại ra mắt. |

**Chơi thử** hai nguyện vọng trên cùng tuần. Đo số người giải thích được chênh lệch giữa dự kiến và thực tế bằng quyết định HLV và tải thi đấu. Kiểm tra riêng trường hợp rút khỏi tuyển vì chấn thương.

## 06 · Đối thủ cùng thế hệ đề nghị chơi chung

[Luật chọn đối thủ](../crates/goat-world/src/rival.rs#L50) xét nhóm cùng thế hệ theo thành tích. [Sự nghiệp](../crates/goat-core/src/state.rs#L205) lưu chỉ số trong danh sách đồng trang lứa. Cần nối chỉ số đó với danh tính và CLB hiện tại trong đội hình, rồi đối chiếu đề nghị chuyển nhượng.

| Yêu cầu | Tiêu chí nghiệm thu |
|---|---|
| FR06.1 Chỉ gắn lời rủ với đề nghị còn hiệu lực từ CLB khác đang có đúng đối thủ. Kiểm tra lại lúc ký. | AC06.1 Không có đối thủ, trùng tên nhưng khác người, sai CLB hoặc đề nghị hết hạn đều không có lời rủ. Đối thủ đã chuyển đi thì gỡ lời rủ và cho xem lại đề nghị thường nếu còn hiệu lực trước khi xác nhận. |
| FR06.2 Hiện vai, vị trí cạnh tranh và khả năng cùng đá theo sơ đồ. Cho ở lại hoặc ký theo luật chuyển nhượng thường. | AC06.2 Hai người tranh một suất thì hiện xung đột. Ký thành công giữ nguyên danh tính đối thủ, HLV có thể chỉ chọn một người. Ở lại không ép lịch sinh trận đối đầu. |
| FR06.3 Cuối mùa so lượt ra sân, bàn và danh hiệu từng người. Tách thời gian chung CLB, trận có phút chung và danh hiệu cả hai thực sự được ghi nhận cùng CLB. | AC06.3 Một người rời đội giữa mùa thì dừng tính thời gian chung khi rời đội. Cùng CLB nhưng chưa đá cùng thì báo 0 trận chung. Ở khác CLB suốt kỳ thì mục thành tích chung ghi không áp dụng. Không cộng thêm danh hiệu vào hồ sơ cá nhân. |

**Chơi thử** một kỳ và phần mùa còn lại trên seed có lời mời hợp lệ, kèm seed không có đối thủ để kiểm tra luồng thường. Ghi số người cân nhắc xung đột suất đá khi chọn và phân biệt được thành tích chung với cá nhân.

## Rủi ro và quyết định trước khi mở rộng

| Rủi ro | Khả năng × tác động | Cách xử lý đề xuất |
|---|---|---|
| 01 quá ít pha để học và quan sát | Cao × vừa | Đếm pha đủ điều kiện. Tách lượt thiếu cơ hội quan sát khỏi lượt không đọc được dấu hiệu. |
| 02, 06 thống kê sai cặp khi thay người hoặc chuyển đội | Vừa × cao | Đối chiếu danh tính và khoảng thời gian thực tế cùng trên sân. Chưa nối được hồ sơ thì không mở lời mời. |
| 05 dữ liệu cũ gộp triệu tập với ra sân | Cao × cao | Không tự sửa thành tích cũ. Loại hồ sơ không xác minh được khỏi thử nghiệm ra mắt. Chủ dự án quyết định cách xử lý dữ liệu và điểm di sản trước khi phát hành. |

Ưu tiên thử 01 sau 10 vì chỉ cần quan sát trong một trận. Chờ dữ liệu suất đá cho 02 và 06. Với 05, kiểm chứng bộ đếm và tải liên đội trước khi đo mức hấp dẫn. Sau mỗi lượt, ghi người chơi có tự muốn thử nhánh còn lại hay không. Chưa đặt ngưỡng thành công khi chưa có dữ liệu nền.
