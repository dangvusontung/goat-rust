# Yêu cầu nghiệp vụ · Khi nào trận đấu cần người chơi?

v0.2 · 06/12/2026 · Phụ trách Lead GOAT và BA · Định hướng đã duyệt · Chưa nghiệm thu đầy đủ

Nguồn quyết định là [ý tưởng 10](GAMEPLAY_IDEAS.md#L56). Mục 07 đã được thay thế. Bản này bổ sung quyết định của chủ dự án ngày 06/12 về cách sinh tình huống và lựa chọn.

## 1. Mục tiêu và ranh giới

Người chơi nhập vai một cầu thủ. Họ cần theo dõi trận đấu đang tự diễn ra, hiểu vì sao đến lượt mình và thấy quyết định vừa rồi đã thay đổi điều gì, kể cả khi đồng đội không chuyền bóng cho mình.

**Đã thống nhất** nhịp theo phút, diễn biến chịu tác động của nhiều yếu tố, chỉ hỏi khi cần cầu thủ can thiệp. Không có chỉ tiêu số lần chọn, lịch dừng định sẵn hay phút bắt đầu can thiệp. Rust tạo cả tình huống lẫn các hành động khả thi từ diễn biến. Đổi riêng tính cách có thể đổi các lựa chọn tức thời. Bỏ qua các tình huống viết tạm.

**Đề xuất để kiểm chứng**
- AS-01. Dùng đợt bóng để theo dõi quan hệ giữa các hành động. Một đợt bóng có thể kéo dài qua nhiều phút. Một phút có thể có nhiều sự kiện.
- AS-02. Đề xuất trước đây, vẫn có thể dùng để so sánh chiến thuật. Thử độc lập 15 phút mô phỏng, một tiền đạo, vị trí theo khu vực và hai cách phòng ngự dâng cao hoặc lùi sâu. 15 phút là độ dài bản thử, không quy định số lượt hay thời gian thực.
- AS-03. Chỉ ngắt khi đủ ba điều kiện ở BR-03. Chưa ấn định trọng số, tốc độ phát lại hay thời gian chờ tối đa.

**Ngoài phạm vi** viết kịch bản, thiết kế giao diện cụ thể, mô phỏng vật lý 22 người, tạo tính cách khi khởi nghiệp, học kỹ năng với HLV, ký ức qua mùa, sửa save hoặc cân bằng cả mùa. Chủ dự án duyệt riêng thay đổi định hướng, save hoặc hệ thống lớn.

## 2. Căn cứ và khoảng cách hiện tại

[Design Bible §2 và §6](DESIGN_BIBLE.md#L186) và [MATCH §A](MATCH.md#L33) mô tả can thiệp theo hoàn cảnh, chạy chỗ trước khi nhận bóng, tách đóng góp cá nhân khỏi kết quả đội. [TRAITS](TRAITS.md) định hướng cho kỹ năng tạo cơ hội và mở cách xử lý. Ở commit `5fec7b0`, Rust chọn trước chuỗi pha và tính thêm bàn cuối trận.

**Đã chạy trong cây làm việc, chưa commit.** [Rust](../crates/goat-match/src/live.rs) tiến từng phút đến phút 90, cập nhật quyền bóng, tỷ số và vùng sân, chỉ tạo lựa chọn đang chờ. [Bộ phân xử](../crates/goat-match/src/sim.rs) dùng lại thuộc tính, tâm lý, thể lực và kỷ luật. [TUI](../crates/goat-tui/src/main.rs) có đường chơi trực tiếp và tự đá. Đường JSON cũ còn phục vụ kiểm thử và công cụ. Lời kể có thể lấy từ dữ liệu biên soạn, nhưng không được ấn định chuỗi sự kiện hay đáp án.

**Giới hạn của bản thử.** Năm vùng sân, hai nét nóng tính và thích bảo vệ đồng đội lấy từ seed thế giới, ngưỡng kiềm chế và xác suất đến kịp đều là thông số thử. Ký ức chỉ đại diện một người kèm và một đồng đội trong trận. Tự đá đã xét tính cách khi xô xát và thẻ vàng khi tranh chấp. Chưa có thói quen tích lũy qua cách đá. Chưa mô phỏng riêng từng người chứng kiến, tầm nhìn trọng tài hay đầy đủ chiến thuật và kỹ năng của các bên trong BR-08. Chưa chốt cách chọn nét, thời lượng ký ức hoặc thay đổi save.

## 3. Yêu cầu nghiệp vụ

Must là bắt buộc để nghiệm thu hành vi đích. Should là ưu tiên tiếp theo. Đây là mức ưu tiên đề xuất, chưa phải lệnh triển khai.

| ID | Ưu tiên | Hành vi quan sát được |
|---|---|---|
| BR-01 | Must | Sau khi vào trận, thời gian và sự kiện tự tiến theo thứ tự. Phút yên ắng không cần bấm tiếp. Bàn thắng hoặc thẻ có thể được báo mà không yêu cầu xác nhận. |
| BR-02 | Must | Diễn biến xuất phát từ trạng thái hiện tại. Thay đổi quyền kiểm soát, vị trí, sức ép hoặc cách chơi có thể đổi người tham gia, đường bóng và cơ hội kế tiếp. |
| BR-03 | Must | Chỉ dừng khi cầu thủ có thể tác động, có ít nhất hai phương án hợp lệ với đánh đổi khác nhau và có dấu hiệu để đọc trước khi chọn. Xét thông tin hiện tại, không xem trước kết quả. Áp dụng khi có bóng, chạy không bóng và phòng ngự. |
| BR-04 | Must | Khi chờ chọn, thời gian trận đứng yên. Một lựa chọn hợp lệ được xử lý đúng một lần. Cho thấy phản ứng hoặc cái giá, rồi tự chạy từ trạng thái mới. Có thể hỏi tiếp trong cùng phút nếu phát sinh quyết định mới. |
| BR-05 | Must | Ghi bàn, thẻ và thay đổi quân số đúng thời điểm. Trạng thái mới có hiệu lực từ sự kiện kế tiếp. Tỷ số cuối khớp các bàn hợp lệ đã xảy ra. Phân biệt thành công cá nhân với bàn thắng của đội. |
| BR-06 | Must | Rust quyết định diễn biến. Cùng phiên bản, đầu vào trận, seed và chuỗi lựa chọn phải tái hiện cùng thứ tự sự kiện, lượt can thiệp và kết quả. |
| BR-07 | Should | Có thể tua nhanh thời gian chờ. Giữ nguyên diễn biến, dừng đúng cơ hội và tóm tắt thay đổi quan trọng kể từ lần can thiệp trước. |
| BR-08 | Must | Vai trò ảnh hưởng khu vực và tần suất tham gia. Tiền đạo vẫn có thể phòng ngự. Khi đổi người thực hiện, xét kỹ năng người chuyền, người nhận và đối thủ trực tiếp. Ghi đóng góp theo hành động, không suy từ thắng thua. |
| BR-09 | Must | Khi phát sinh sự kiện, Rust xét ai ở đâu, còn kịp làm gì, rồi xét tính cách, tâm lý và kỹ năng. Trong cùng thế bóng, tính cách có thể mở hoặc loại một phản ứng tức thời. Dấu hiệu trước khi chọn phải giúp người chơi hiểu giới hạn đó. |
| BR-10 | Must | Khi hành động làm thay đổi khoảng cách, thời gian hoặc phản ứng của người khác, xét lại BR-03. Hủy mọi hệ quả phụ thuộc vào hành vi đã được ngăn. Chỉ xét kỷ luật cho đúng người và hành vi đã xảy ra. |
| BR-11 | Must | Tự đá chọn trong cùng tập hành động hợp lệ như chơi trực tiếp. Tính cách và thói quen tạo ưu tiên. Người chơi được chọn khác ưu tiên nếu hành động còn khả thi. Cùng đầu vào và hành động thì phân xử như nhau. |
| BR-12 | Must | Hành vi đã được chứng kiến có thể thay đổi cách kèm hoặc phối hợp ở lần gặp sau. Khi phản ứng mở hoặc đóng một phương án, cho thấy dấu hiệu trước khi chọn. Không mặc định mọi người đều biết pha trước. |


## 4. Những yếu tố cần phân tích cho BR-02

| Cấp độ | Yếu tố ứng viên | Tác động cần quan sát |
|---|---|---|
| Hai đội | Sức mạnh từng tuyến, chiến thuật, pressing, tỷ số, thời gian, quân số | Đội nào dâng lên, lùi lại, mất bóng hoặc tạo thế phản công |
| Đợt bóng | Đội giữ bóng, khu vực bóng, khoảng trống, vị trí và sức ép | Hướng triển khai và người có thể nhận bóng |
| Cầu thủ tham gia | Vai trò, hướng chạy trước đó, người kèm, tầm nhìn và khả năng chuyền của đồng đội | Cơ hội can thiệp xuất hiện, đổi dạng hoặc mất đi |
| Phản ứng cá nhân | Tính cách, thói quen, điều từng người chứng kiến | Ai chủ động can thiệp, phản ứng nào còn khả thi, ai đổi cách kèm hoặc phối hợp |
| Thực hiện hành động | Kỹ năng, thể lực, tâm lý, đối thủ trực tiếp, trọng tài khi va chạm, ngẫu nhiên theo seed | Thành bại, hao sức, thẻ, vị trí và quyền kiểm soát kế tiếp |

Không bắt buộc đưa mọi yếu tố vào bản thử. Tối thiểu cần phân biệt khu vực bóng, quyền kiểm soát, đường chạy, sức ép và phản ứng của hàng thủ. BA ghi rõ yếu tố đã có luật Rust, yếu tố cần thêm và yếu tố giả lập.

## 5. Luồng mẫu

Đội giành bóng → tiền vệ xoay lên → người chơi thấy vị trí trung vệ và sức ép lên người chuyền → chọn chạy sau lưng hoặc lùi làm tường → đồng đội và hậu vệ phản ứng → trận tiếp tục.

Hàng thủ dâng cao, tiền vệ rảnh chân thì chạy sau lưng có lợi. Khi tiền vệ bị vây và khoảng trống phía sau bị khóa, lùi lại có thể tạo đường thoát. Nếu trung vệ theo người chạy và đồng đội khai thác khoảng trống, cho thấy diễn biến đó. Nếu đường chuyền không tới, không tạo lượt dứt điểm. Không bảo đảm lựa chọn hợp lý luôn thành công.

## 6. Ca nghiệm thu và bằng chứng hiện có

Dùng trạng thái dựng sẵn cho các ngoại lệ ngoài đoạn thử. Số ở cột giữa tham chiếu BR.

| Ca | BR | Điều kiện và kết quả mong đợi |
|---|---|---|
| TC-01 | 01, 03 | Không có quyết định hoặc chỉ có một hành động hợp lệ. Trận tự tiến, không hỏi cho đủ lượt. |
| TC-02 | 02–04 | Cùng seed và trạng thái, chỉ đổi đường chạy. Ít nhất một cặp đổi người nhận, khu vực bóng hoặc cơ hội kế tiếp. Ghi phản ứng trung gian. |
| TC-03 | 02, 03 | Giữ đường chạy và seed, đổi riêng độ cao hàng thủ rồi thử riêng sức ép lên người chuyền. Với mỗi yếu tố tìm một cặp khác diễn biến trước khi dứt điểm. |
| TC-04 | 03, 04 | Chạy chỗ rồi nhận bóng có thể dừng hai lần trong cùng phút. Nếu mất bóng, bỏ cơ hội nhận bóng cũ, chỉ hỏi phòng ngự nếu đủ điều kiện. |
| TC-05 | 04, 06 | Chờ, bấm sai, bấm lặp hoặc gửi lại lựa chọn cũ. Không tự trôi giờ, không xử lý hai lần, vẫn chơi tiếp được. |
| TC-06 | 01, 03, 05 | Bị thay ra hoặc nhận thẻ đỏ thì hết lượt cá nhân. Trận vẫn tiến, quân số đúng với từng trường hợp. |
| TC-07 | 04, 05 | Ghi bàn sát giờ kết thúc. Cập nhật một lần trước sự kiện kế, không cộng bàn khi tổng kết hay hỏi sau còi mãn cuộc. |
| TC-08 | 06, 07 | Lặp cùng thao tác ở tốc độ thường và tua nhanh. Thứ tự sự kiện, thời điểm dừng và kết quả giống nhau. |
| TC-09 | 02, 05, 08 | Tiền đạo thoát kèm nhưng đồng đội không nhìn thấy. Nêu lý do theo diễn biến, không tính lỗi chuyền cho tiền đạo. Nếu nhận bóng, vị trí mới ảnh hưởng phương án. Nếu đội mất bóng, tiền đạo vẫn được can thiệp khi đủ BR-03. |
| TC-10 | 03, 09, 11 | Giữ nguyên xô xát, khoảng cách sát bên, kỹ năng và mức ức chế cao hơn khả năng kiềm chế. Chỉ đổi nét nóng tính. Bản thử cho người nóng tính đẩy hoặc ghìm mình, người còn lại có thể can ngăn. Đứng xa thì cả hai chỉ có thể gọi hoặc chạy tới. |
| TC-11 | 03, 04, 10 | Ghìm mình hoặc chạy tới tốn một nhịp. Nếu còn kịp, xét lại cách can thiệp ngay trong phút đó. Nếu đồng đội đã đẩy trả, bỏ lựa chọn ngăn cú đẩy, báo điều vừa xảy ra. |
| TC-12 | 05, 10 | Kéo đồng đội ra thành công trước cú đẩy trả thì không có cú đẩy hay thẻ vì cú đẩy ấy. Nếu thất bại và đồng đội đẩy trả, xét thẻ của đồng đội. Nếu chính người chơi đẩy, xét thẻ của người chơi dù vị trí nút đã đổi. |
| TC-13 | 02, 09, 12 | Sau cú ngoặt, khi người kèm khóa trong và biên trống, báo tư thế người kèm và mở đường xuống biên. Vẫn cho ngoặt nếu còn khả thi. Đổi sang người kèm chưa chứng kiến và chưa được báo thì không tự gán ký ức pha trước. |
| TC-14 | 06, 11 | Ghi các hành động tự đá rồi nhập lại từ cùng trạng thái và seed. So từng phút dừng, danh sách lựa chọn, phản ứng, thẻ và tỷ số. Làm lại khi không có thư viện cảnh JSON. |
| TC-15 | 09 | Giữ nét nóng tính, khoảng cách sát bên và mức ức chế. Tăng khả năng kiềm chế từ dưới lên trên mức ức chế. Trong bản thử, lựa chọn can ngăn xuất hiện trở lại. |
| TC-16 | 11 | Đứng xa vụ xô xát, chỉ đổi nét thích bảo vệ đồng đội. Cả hai đều có thể gọi hoặc chạy tới. Bản thử tự đá ưu tiên chạy tới khi có nét này, gọi khi không có. Chơi trực tiếp vẫn chọn được cả hai. |

**Bằng chứng ngày 06/12.** Bốn kiểm thử trong [live.rs](../crates/goat-match/src/live.rs) đạt với `cargo test -p goat-match --lib live`. Chúng kiểm tra tập phản ứng, can thiệp thành công/thất bại, mở biên và tái hiện với số lần dừng biến thiên. TUI seed 42 ghi nhận ngoặt phút 31, mở biên và hai quyết định phút 37. TC-15 và TC-16 mới đối chiếu mã, chưa chạy thành ca riêng. Chưa nghiệm thu toàn bộ ma trận.

| Ca | Đã kiểm tra | Còn cần xác minh |
|---|---|---|
| TC-10 | Tập hành động khi ở xa, ở gần, đổi tính cách và sau khi ghìm mình | Người chơi hiểu vì sao thiếu lựa chọn can ngăn |
| TC-11 | Có thể hỏi tiếp trong cùng phút | Cả nhánh đến kịp lẫn đến muộn trong xô xát |
| TC-12 | Kéo ra thành công ngăn đẩy trả và không phát sinh thẻ. Thất bại có đẩy trả | Thẻ đúng người khi có vi phạm, kể cả sau khi đổi thứ tự lựa chọn |
| TC-13 | Cú ngoặt đã thực hiện mở lựa chọn xuống biên lần sau | Đổi người kèm và giới hạn thông tin từng người biết |
| TC-14 | Chạy lặp cùng seed và cách tự chọn, không nạp cảnh JSON | Phát lại bằng lựa chọn nhập tay và so từng lần dừng |


## 7. Rủi ro và cách đo

- R-01 · Cao × cao. Đội yếu khiến cầu thủ chờ lâu. Đo khoảng chờ dài nhất theo giờ thực và phút trận, thử tua nhanh.
- R-02 · Vừa × cao. Khó nhận ra đóng góp. Hỏi người chơi vì sao trận dừng và điều gì đổi sau đường chạy. Đối chiếu với diễn biến, quan sát ai tự thử lại.
- R-03 · Vừa × cao. Thay nhịp làm lệch kết quả sự nghiệp. So tỷ số và đóng góp cá nhân trên nhóm seed ghép cặp trước khi chốt cân bằng. Tách số trận ra sân khỏi số vòng mô phỏng.

Số lần dừng dùng để hiểu nhịp, không phải mục tiêu. Chưa có dữ liệu về độ hấp dẫn.

## 8. Đầu bài chạy tiếp cho BA

Đọc BRD và các nguồn ở mục 2. Viết đặc tả tiếng Việt gồm luồng chính và ngoại lệ, bảng quyết định dừng hoặc chạy tiếp, bảng yếu tố có sẵn và còn thiếu trong Rust, tiêu chí Given/When/Then truy ngược về BR và TC. Tách bản thử 15 phút khỏi trận đầy đủ. Đề xuất cách xử lý đợt bóng đang dở ở phút cuối. Ghi giả định và quyết định cần chủ dự án duyệt. Không sửa code, roadmap, save hay viết lại tình huống.

## 9. Vị trí được giao và cơ hội chuyền bóng

**Yêu cầu chưa triển khai.** Đá tự động và tương tác cùng dùng vị trí, bên sân và vai trò HLV giao cho trận đó. Kiểm tra chuỗi ST → LM → LB → ST, gồm vai khác mặc định và lưu/tải giữa các trận. [Tiêu chí nghiệm thu](MATCH.md#multi-position-match-assignments)

**Đề xuất kiểm thử riêng.** Trong thế hai đánh một, đo riêng lúc khe chuyền mở, lúc người cầm bóng nhận ra và kết quả chuyền. Áp dụng cùng luật khi người cầm bóng là đồng đội. [Giới hạn hiện tại và phép đo Vision](MATCH.md#vision-and-passing--live-engine-check-2026-12-06)

## 10. Trách nhiệm chiến thuật và người đá cặp

**Đã duyệt hướng · chưa triển khai.** Khi giữ nguyên vị trí, người chơi vẫn có thể tác động đến cách đồng đội chạy và bọc lót qua trách nhiệm HLV giao hoặc qua việc tập cùng một người cụ thể. [Phép thử đề xuất cho cả hai chế độ trận đấu](MATCH.md#tactical-responsibility-and-partnerships)
