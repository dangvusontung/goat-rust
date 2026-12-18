# GOAT · Bàn giao một khoảnh khắc giữa Rust và Unity

**Biên bản thiết kế ngày 19/12/2026 · SA Rust và SA Unity**
Hai bên đồng ý thử trên trận giao hữu có thể tái hiện ở cả hai hiệp. Mục 1–6 ghi thiết kế và số đo ban đầu. [Mục 7](#7-kết-quả-mốc-1) ghi phần đã chạy và giới hạn sau khi ghép.

Người chơi theo dõi 22 cầu thủ từ trên cao. Khi tiền đạo nhận bóng ở thế có thể vượt người hoặc dứt điểm, camera hạ xuống sau vai. Người chơi điều khiển một pha ngắn, rồi camera kéo lên và trận đấu tiếp tục từ đúng vị trí kết thúc. Mỗi thời điểm chỉ có một bên điều khiển bóng.

## 1. Kết quả và khôi phục

**Rust giữ sổ trận đấu. Unity xử lý chuyển động và va chạm trong pha được giao.** Rust xác nhận bàn thắng theo luật, cập nhật tỷ số, thống kê, người giữ bóng và tình huống bắt đầu lại một lần. Khi cú sút đã được mô phỏng trong Unity, Rust dùng sự kiện chạm bóng và vượt vạch để kiểm tra kết quả. Bỏ qua lượt gieo xác suất sút cho cùng cú sút đó.

| Thời điểm | Hợp đồng đề xuất |
|---|---|
| Trước khi hạ camera | Phát hết gói khung hình, dừng ở quyết định có bóng trước thao tác tự động. `beginMoment` khóa lựa chọn, thay người và hoàn tác. Rust giữ bản chụp trước pha. |
| Khi giao quyền | Gửi mã pha, phiên bản luật, hiệp, hướng tấn công, đồng hồ, danh tính theo đội hình hiện tại, vị trí, vận tốc và hướng thân. Gửi cả vị trí 3D, vận tốc, xoáy, người giữ và người chạm bóng cuối. |
| Trong pha | Unity điều khiển tiền đạo, trung vệ, thủ môn và bóng. Rust dự báo đường chạy của tối đa 19 người khác từ bản chụp. Chỉ lấy phần quỹ đạo đã trôi qua, giữ nguyên trạng thái ngẫu nhiên của trận chính trong lúc dự báo. |
| Trả quyền | `resolveMoment` mang mã pha, số bước thực, tư thế cuối, sự kiện chạm, cú sút, trạng thái bóng và kết quả. Rust kiểm tra trên bản sao, bao gồm nhận diện người chơi, thời gian, quyền bóng và luật. |
| Xác nhận | Rust trả `endTick` tuyệt đối, lượt tiếp theo, đồng hồ, tỷ số, trạng thái đá lại, mã kiểm tra trạng thái và khung cuối. Unity áp dụng khung này một lần, rồi kéo camera lên. |

**Ghi và phục hồi.** Khóa bền gồm mã trận, lần sửa trận, tick, lượt, mã kiểm tra trạng thái trước pha và phiên bản luật. Mã phiên chạy có thể đổi sau khi mở lại game. Chốt một nhật ký giao hữu có thẩm quyền, mở rộng nhật ký Unity hiện có, tránh hai nơi cùng ghi kết quả.

1. Ghi bền trạng thái chờ trước khi chuyển camera. Nếu thoát giữa lúc chơi, phục hồi ở đầu pha.
2. Ghi bền yêu cầu trả quyền đã chuẩn hóa trước khi gửi. Nếu thoát sau đó, phục dựng từ đội hình và nhật ký rồi gửi lại đúng yêu cầu.
3. Rust kiểm tra yêu cầu lặp trước khi kiểm tra lượt cũ. Cùng mã và nội dung trả cùng xác nhận. Cùng mã khác nội dung hoặc nhánh đã bị hoàn tác thì từ chối. Lưu lệnh và mã kiểm tra sau pha bằng thay thế file nguyên tử trước khi UI công bố kết quả. Khi ghi lỗi, tạm dừng và thử lại từ yêu cầu đã lưu.
4. Replay chạy lại lệnh đã xác nhận, không chạy lại vật lý thiết bị. Đọc báo cáo v2 theo luật cũ. Khi tích hợp Career sau này, chỉ một đường chốt kết quả vòng đấu bằng mã trận của lịch thi đấu.

**Hai sai khác cần giải quyết khi ghép.** Rust dùng bán kính bóng 11 cm, Unity 12 cm. Đề xuất dùng 11 cm cho đường giao hữu mới ở cả hai phía, gồm va chạm và kiểm tra qua vạch. Sprint ở chỉ số 50 hiện là 6,1 m/s và 6,5 m/s. Giao vận tốc thực, thống nhất bảng tốc độ trước khi bật rộng. Khung 2D hiện có hướng đầu và tọa độ, cần bổ sung hướng thân và vận tốc.

## 2. Đồng hồ trận và thời gian chơi

Hai SA đã loại phương án quy mọi pha thành một tick 6 giây vì một pha 1 giây sẽ bị cộng thừa 5 giây. Phiên bản mới tách thứ tự xử lý khỏi đồng hồ thi đấu. Dùng số nguyên, đơn vị 1/240 giây. Tốc độ phát hình của Unity độc lập với hệ số nén thời gian của Rust.

| Trạng thái | Cộng vào đồng hồ |
|---|---|
| Giao hữu rút gọn, bóng sống, 5 Hz × 30 | 1.440 đơn vị mỗi tick, chặn ở cuối hiệp |
| Khoảnh khắc 1× | Một đơn vị mỗi bước vật lý. Gom tối đa 48 bước mỗi tick trình tự, giữ cả phần lẻ cuối |
| Camera vào và ra, tạm dừng, bóng chết theo luật mobile | 0 |

- Mỗi hiệp có 648.000 đơn vị. Chỉ mở pha khi còn trên 10 giây, tối đa 6 giây điều khiển và thêm tối đa 4 giây xử lý cú sút. Hết thời gian rê, trả bóng có chủ hoặc bóng rời theo tình trạng thực.
- Ví dụ bắt đầu ở 44:42, chơi 1.200 bước đến 44:47. Ba tick thường kế tiếp cộng 6, 6 và 1 giây, kết thúc ở 45:00. Pha 49 bước chiếm hai tick trình tự nhưng chỉ cộng 49/240 giây.
- Dùng cùng trục thời gian cho đổi hiệp, thời điểm sự kiện, tỷ lệ kiểm soát, thể lực, hồi phục, báo cáo và replay. Loại các phép suy ngược từ số khung đã nhận hoặc phép chia dư theo độ dài hiệp cũ. Bóng chết đã ngừng đồng hồ thì tránh cộng bù lần nữa.

## 3. Người thứ tư và tần suất cơ hội

Đã chạy 300 trận giao hữu tự động qua `goat_command("pitch")` của thư viện Linux hiện có. Mỗi cấu hình dùng seed 0–99, vị trí tiền đạo, luật mobile, đồng hồ ngắn, engine v2, guarded và portableMath. Chọn `auto` khi có, nếu thiếu thì chọn mục đầu. Dòng đội hình mặc định dùng `career` với `defaultRoster=true`, không dùng bản lưu cá nhân.

Lọc tại quyết định có bóng với lựa chọn sút hoặc qua người, cách tâm gôn tối đa 30 m, còn trên 10 giây trong hiệp, có ít nhất một đối thủ ngoài thủ môn trong 8 m phía trước theo hướng gôn. Các cột sau loại thêm mọi người đang thi đấu ngoài bộ ba trong bán kính tương ứng quanh bóng. Đơn vị là **số trận có ít nhất một ứng viên**, không phải số pha hoàn chỉnh.

| Cấu hình, 100 trận mỗi dòng | Lọc ban đầu | Trống 8 m | Trống 10 m | Trống 12 m |
|---|---:|---:|---:|---:|
| Đội hình mặc định | 73 | 43 | 24 | 6 |
| Hai đội mạnh | 76 | 37 | 19 | 4 |
| Mạnh gặp yếu | 74 | 33 | 17 | 8 |
| Tổng | **223** | **113** | **60** | **18** |

**Quyết định.** Dùng khoảng cách để chọn người kèm, sau đó xét đường chạy. Trong cửa sổ trượt 1,2 giây, quét sáu đoạn chuyển động tương đối của từng người với bóng và thân tiền đạo. Mốc 2,5 m dùng để cảnh báo và tăng chi tiết. Nếu đường di chuyển thực sự sắp giao nhau, trả quyền trước va chạm. Giữ người thứ tư hiện diện trong hình. Đo thêm tỷ lệ pha điều khiển được ít nhất 1,5 giây, tỷ lệ trả sớm và số va chạm với người vô hình.

Ở bản thử, chọn tình huống có đường sút trống. Khi có rủi ro chắn bóng tại lúc nhả chân, chuyển trạng thái và ý định sút cho Rust trước khi Unity phóng bóng. Giữ góc sau vai và phát kết quả Rust. Trước khi mở rộng, cần hỗ trợ tiếp nhận bóng đang bay, gồm vận tốc, độ cao, người sút và lần chạm cuối.

## 4. Hiệu năng và camera trên AMG-AN00

- Dựng 22 cầu thủ nhẹ trên cùng sân. Dùng sẵn ba bộ xương chi tiết khi vào pha, thay đúng ba hình đại diện. Nội suy những người còn lại từ Rust. Với 51 mẫu trong 10 giây, 19 người × 51 × 3 số 16 bit cho hai tọa độ cm và góc hướng tốn 5.814 byte thô, 7.752 byte Base64, chưa tính phần đầu gói. Giải mã một lần.
- Đội tấn công về x = 105 dùng Unity (X, Z) = (y − 34, x − 92). Với chiều ngược, xoay sân 180° quanh tâm trước khi ánh xạ, đổi cả vận tốc và hướng nhìn. Camera phối cảnh hạ trong 0,7–1 giây, giữ bóng trong khung. Giữ tọa độ người và bóng khi chuyển góc.
- Ở 60 FPS, trung bình bốn bước 240 Hz mỗi khung. Ngân sách thử CPU cho mô phỏng 4 ms, cập nhật tư thế và camera 2 ms, GPU toàn khung 13 ms. CPU và GPU có thể chạy chồng nhau. Đo thời gian toàn khung riêng.
- Log cũ chỉ đo bài rê, p95 12,3–12,4 ms, không có khung sút. Bộ đo hiện bỏ qua trang 11v11 và đặt lại khi đổi chế độ. Cần đo liên tục cả hai chiều, phân đoạn xử lý Rust, giải mã, cấp phát, ghi nhật ký và chờ xác nhận. Nếu vượt ngân sách, giảm chi tiết người xa, khán đài rồi độ phân giải. Giữ nhịp va chạm bóng và giày.

## 5. Cửa kiểm chứng trước khi ghép Career

| Phép thử | Điều kiện đạt đề xuất |
|---|---|
| Giao hữu mặc định, seed 2 tick 377 hiệp 1 và seed 1 tick 755 hiệp 2 | Kiểm tra hai hướng. Bóng lệch dưới 10 cm khi giao quyền, các cầu thủ liên quan giữ nhận dạng, không nhảy về điểm tập |
| Bàn thắng, thủ môn bắt, trung vệ cướp, bóng ra biên, bóng rời | Tỷ số, thống kê, lần chạm cuối và quyền đá lại khớp. Không nhân đôi sự kiện khi gửi lại, thoát trước hoặc sau xác nhận, hoàn tác và replay |
| 1, 48, 49, 1.200, 1.440, 2.400 bước và sát hết hiệp | Khớp đến đơn vị 1/240 giây giữa giao diện, báo cáo và trạng thái phục hồi |
| Ít nhất 20 lượt vào và ra, chia đều hai hướng, đo lần đầu và khi nóng riêng | p95 ổn định ≤ 16,7 ms, p95 chuyển cảnh ≤ 20 ms, tối đa ≤ 50 ms. Không va chạm vô hình |

**Đã xác minh trên v2.** Hai seed trên tái tạo cùng khung quyết định khi mở lại phiên bằng `resumeMatchId` và phát lại lệnh. Gửi trùng lệnh cũ trả `Stale session`. Báo cáo qua kiểm tra replay với digest lần lượt `75263e07979a37ea` và `9d6a5564da80faca`. Đã tính riêng các ca đồng hồ từ 1 đến 2.400 bước. Cần kiểm chứng lại bằng lệnh bàn giao thật và đo trên Android.

**Nguồn trên main.** [Unity và thư viện Career](../spikes/unity_vision/README.md) dùng các crate trong cùng bản checkout. Chạy `bash run.sh Test` từ `spikes/unity_vision` để kiểm tra cả hai phía.

**Mốc mã đã rà trước khi ghép.** Unity tải cầu nối từ worktree `goat-mobile-core` ở HEAD `92f99db` có sửa cục bộ, thư viện Linux thử nghiệm SHA-256 `3881628f08081444ea995ff3fe90e29572a3305887d3183f0ac95918a69dad8f`. Điểm nối chính là [cầu nối Career](../spikes/unity_vision/Career/src/lib.rs), [bảng trận đấu](../spikes/unity_vision/Assets/LivePitch.cs), [báo cáo](../spikes/unity_vision/Assets/PitchReport.cs), [đo khung hình](../spikes/unity_vision/Assets/FrameStats.cs), cùng `goat-match/src/pitch2d.rs`, `goat-bridge/src/api.rs` và `goat-bridge/src/pitch_history.rs` trong worktree đó.

## 6. Phân công đề xuất · 1 lead và 3 agent

Mục tiêu đợt đầu là chơi được một tình huống giao hữu từ góc cao xuống sau vai, dứt điểm rồi trở về đúng trận. Flutter và Flame tạm deprecated từ 19/12/2026.

| Phụ trách | Phạm vi sửa | Kết quả cần bàn giao |
|---|---|---|
| Lead · tích hợp và kiểm thử | Hợp đồng chung, dữ liệu mẫu, `VisionPitch.cs`, `Duel.cs`, `Carry.cs`, `CentreBack.cs`, `Shooting.cs` và mô-đun điều khiển pha | Nhận đúng người, bóng và đà từ khung trận. Xử lý người thứ tư, trả kết quả, kiểm thử xuyên suốt cả hai hiệp |
| Agent 1 · mô phỏng Rust | `crates/goat-match/src/pitch2d.rs` và `pitch2d/` | Đồng hồ 1× và ×30, quỹ đạo cầu thủ xa, áp kết quả một lần và kiểm tra luật, tỷ số, thống kê |
| Agent 2 · cầu nối và lưu trận | `crates/goat-bridge/src/{api,pitch_history}.rs`, `spikes/unity_vision/Career/`, `Career.cs`, `LivePitch.cs`, `PitchReport.cs` | Lệnh mở và chốt pha, mã phiên, nhật ký, xử lý gửi lặp, khôi phục, phát lại và báo cáo |
| Agent 3 · sân và camera Unity | Mô-đun mới cho tọa độ, hiển thị 22 người và camera, cùng `FrameStats.cs` | Một phép đổi tọa độ dùng chung hai chiều, chuyển góc không nhảy bóng, số đo liên tục trên thiết bị |

**Thứ tự ghép**

1. Khởi động hai luồng. Lead cùng nhóm Rust và cầu nối chốt dữ liệu vào, kết quả và xác nhận kỳ vọng cho hai seed ở mục 5. Agent sân dựng góc cao bằng khung 11v11 hiện có.
2. Khi mẫu đã thống nhất, ba agent triển khai song song theo bảng. Lead dùng cùng mẫu để nối bài Qua người với trận đang chạy. Agent sân cung cấp hàm camera riêng để lead gọi từ luồng điều khiển.
3. Ghép một pha ghi bàn và một pha mất bóng, kiểm tra gửi lặp và khôi phục, sau đó chạy ma trận mục 5. Lead điều phối một lượt Unity Editor mỗi lần trên cùng dự án. Khi cần đóng APK, chuyển một slot đã xong sang đóng gói theo [quy ước Android](../spikes/unity_vision/AGENTS.md).


## 7. Kết quả mốc 1

Ngày 19/12/2026, nhóm đã ghép mốc giao hữu vào [Unity](../spikes/unity_vision/README.md). Chọn **Thi đấu → Khoảnh khắc**. Mỗi hiệp mẫu là một trận độc lập, chạy tự động đến đường bóng cuối rồi chuyển góc trong 0,9 giây. Phím Menu trả về màn chọn pha. Nhật ký riêng hỗ trợ tiếp tục. Tạo pha mới thay lượt lưu Khoảnh khắc.

- Hai hướng đều dùng bán kính 11 cm, mốc 1/240 giây và kỹ năng của số 10 từ Rust. Ở khung nhận bóng, tọa độ 2D gộp người và bóng. Unity giữ tâm bóng và đặt thân lùi 33 cm, lệch trái 15 cm theo hướng người để chân phải nhận bóng. Thủ môn giữ độ sâu lúc nhận pha rồi điều chỉnh dần. Bài tập cũ vẫn dùng bóng 12 cm.
- Rust dự báo 19 người còn lại từ đà ban đầu, giảm tốc trong hai giây rồi dừng. Unity xoay họ nhìn bóng và quét sáu đoạn trong 1,2 giây tới. Dưới 2,5 m thì tăng nhịp kiểm tra. Nếu sắp giao đường chạy, Unity trả quyền sớm. Nếu có người chắn đường sút dự kiến, Rust nhận ý định sút trước khi bóng rời chân. Phần dự báo đường sút là xấp xỉ đường thẳng. Cần kiểm tra thêm các đường xoáy, bóng bổng và việc theo dõi cú sút do Rust tiếp nhận trong góc sau vai.
- Chỉ cho phép một lần bàn giao tại hai quyết định đã chọn. Trước khi trả kết quả, ghi yêu cầu vào nhật ký, sau đó ghi mã xác nhận trước khi cập nhật tỷ số. Tiếp tục khi chưa có kết quả sẽ bắt đầu lại ở đầu pha. Đã gửi thì phát lại theo mã pha. Bóng bật về Rust dùng vận tốc ngang. Chưa mở cho lịch Career.
- [Bộ kiểm tra Editor](../spikes/unity_vision/Assets/MomentTests.cs) dùng joystick và vuốt mô phỏng, kiểm tra bóng khi giao và nhận trong 10 cm, khung nhìn, đồng hồ, tỷ số, quyền bóng khi cướp/bắt, tiếp tục và khôi phục. Hai lượt trong clip bắt đầu ở 36:30 (cắt bóng, 246 bước, tick 383) và 72:42 (bàn thắng, 755 bước, tick 771). Tỷ số được đọc từ khung Rust. Clip dựng từ 691 khung Editor ở 30 fps, có bảng tỷ số ghép từ dữ liệu từng khung.
- Chưa đo p95 trên AMG-AN00 và chưa cài bản mới. Cần chạy lại trên thiết bị để đo hiệu năng.

## 8. M2a · Chạm sân trong giao hữu

Ngày 19/12/2026. Chọn **Thi đấu → Khoảnh khắc → Chạm sân**. Đây là trận toàn sân riêng cho số 10 đội Lam. Hai pha sau vai M1 vẫn nằm bên cạnh. Việc tự chuyển góc ở các cơ hội do người chơi tạo ra thuộc M2b.

| Thao tác | Kết quả |
|---|---|
| Chạm cỏ khi số 10 không giữ bóng | Vòng trắng báo vị trí vừa chạm, đích vàng đánh dấu điểm chạy. Chạm tiếp để đổi hướng, giữ đà đang có. |
| Chạm đối thủ giữ bóng | Vòng đỏ bám người bị ép. Nếu đồng đội thuận lợi hơn, số 10 chuyển sang bọc lót ở vị trí màu trắng. Khi người đó nhả bóng, lệnh ép hết hiệu lực. |
| Không chạm | AI giữ cách chọn hiện tại. Lúc số 10 nhận bóng, quyền lựa chọn có bóng vẫn do AI xử lý. |

[Unity](../spikes/unity_vision/Assets/LiveTap.cs) quy đổi vị trí chạm theo camera và hiệp đấu. Khi đang nội suy hai mẫu, Unity giữ lần chạm hợp lệ cuối, kiểm tra lại đội và người giữ bóng trước khi chuyển lệnh sang Rust. Rust tính một mẫu sống kế tiếp ở 5 Hz, dùng lại di chuyển, phân công áp sát, bọc lót, tranh bóng và trọng tài. Đoạn dừng sau bàn thắng được gửi cùng vị trí giao bóng để các chấm di chuyển về đội hình. Chi tiết giao thức nằm trong mục M2a của [tài liệu sân 11v11](PITCH-11V11-DESIGN.md).

Nhật ký riêng `pitch-live-tap-v1.json` chỉ lưu lệnh đã được xác nhận cùng điểm tiếp tục. Ghi khi rời trận, tạm dừng và định kỳ 25 nhịp. Khi mở lại, Rust dựng lại từ đầu với cùng mã trận và các lệnh thưa. Hết giờ thì lưu báo cáo v4. Giao hữu dùng đội hình mẫu, giữ nguyên dữ liệu Career.

[Clip kiểm tra](../spikes/unity_vision/Assets/LiveTapPreview.cs) dùng trận 322. Chạm cỏ, chạm số 7 đội Đỏ rồi chạy lên sau khi đội Lam lấy lại bóng. Lượt đối chiếu lặp lại đường chạy đầu, bỏ lần ép bóng. Hai lượt kiểm tra cùng khung mô phỏng trước lần chạm thứ hai. Từ thư mục Unity chạy `bash moment-preview.sh --live-tap` để dựng cả hai clip.
