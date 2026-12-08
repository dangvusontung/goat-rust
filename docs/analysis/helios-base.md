# Ai bước ra trong một pha 11v11?

**Quyết định cho GOAT.** Đội thống nhất khoảng trống có thể nhường. Mỗi tuyến nhận trách nhiệm bảo vệ hoặc khai thác một đường bóng. Cầu thủ quyết định bước ra dựa trên điều mình vừa thấy, khả năng tới kịp và người có thể nhận việc mình bỏ lại.

| Ưu tiên | Áp dụng vào sân 2D | Giá trị với người điều khiển một cầu thủ | Chi phí và rủi ro dự kiến |
|---|---|---|---|
| Dùng làm nguyên tắc | So thời gian tới pha chạm tiếp theo và góc ép | Có thể giúp đội bằng cách đứng chắn đúng đường | Thấp ở bản thử trên giấy. Chỉ dùng thời gian sẽ kéo trung vệ khỏi tuyến. |
| Thử nghiệm | Giữ vai cho tới khi đồng đội thực sự tiếp quản | Đọc được ảnh hưởng của quyết định bước ra hoặc giữ vị trí | Vừa. Bàn giao muộn có thể trông như AI đứng im. |
| Thử nghiệm | Chạy hỗ trợ dựa trên hướng thân người chuyền và chuyển động của người kèm | Tự tạo đường chuyền bằng cách kéo đối thủ | Vừa. Chạy quá sớm dễ việt vị hoặc hết cửa nhận. |

## Bằng chứng và giới hạn

Trong hành vi di chuyển cơ bản, HELIOS Base so số chu kỳ sớm nhất để bản thân, đồng đội và đối thủ tới bóng. Khi không tranh bóng, cầu thủ có điểm đến theo đội hình và có thể nhìn bóng hoặc quét sân. Đây là cơ chế xác minh được trong đội mẫu RoboCup. Các ngưỡng theo chu kỳ phục vụ môi trường thi đấu robot. GOAT cần kiểm tra riêng khả năng đọc hành vi trên điện thoại. [HELIOS Base](https://github.com/helios-base/helios-base/blob/master/src/player/bhv_basic_move.cpp)

## Pha mẫu

Lam ép ra biên. Bóng đang đến chân cầu thủ chạy cánh đối phương. Hậu vệ biên Lam có thể ép từ trong ra nếu tới trước lúc đối phương xoay và số 6 đang chắn đường trả vào giữa. Trung vệ gần bóng canh đường chạy sau lưng. Nếu cầu thủ cánh Lam đã áp sát từ sau và người nhận quay lưng, hậu vệ biên hãm lại để bọc. Khi người nhận bật nhả vào trong, số 6 chỉ bước lên nếu đến kịp và trung vệ còn che được khoảng sau lưng. Nếu áp lực bị phá, hàng thủ lùi và người vừa áp sát chạy về phía trong. Cánh xa thu hẹp, thủ môn điều chỉnh độ sâu theo khả năng đối phương phất bóng. [FIFA – phối hợp phòng ngự](https://www.fifatrainingcentre.com/en/practice/talent-coach-programme/zonal-defending/developing-defensive-coordination-in-small-groups.php)

Phía có bóng, số 8 lùi chếch tạo điểm nhả. Số 9 giữ ngang vai trung vệ và khởi động khi thấy người chuyền có thể mở thân. Nếu trung vệ chạy theo, số 8 có thể nhận rồi xoay. Nếu trung vệ giữ giữa, cầu thủ cánh có thể khai thác khe. Nhiệm vụ của người xa bóng là duy trì đường đổi cánh và chặn phản công nếu đường chuyền hỏng.

## Phép thử trước khi lập trình

Giữ nguyên vị trí 22 người. Chỉ đổi hướng chạy của số 6 Lam: đang vào đường trả ngược hoặc đang rời đường đó. Trình hai chuỗi hình trên điện thoại, dừng ngay trước bước quyết định của hậu vệ biên. Người thử chỉ ra ai nên ép, ai bọc và cửa chuyền nào sẽ mở. Cho họ tự chọn lùi hoặc áp sát rồi giải thích đồng đội nào phải đổi việc. Nếu hai lựa chọn luôn được đồng đội sửa hộ hoặc người thử chỉ phân biệt được sau khi nhìn kết quả cuối, cần làm rõ quy tắc bàn giao và tín hiệu chuyển động trước khi mở rộng.
