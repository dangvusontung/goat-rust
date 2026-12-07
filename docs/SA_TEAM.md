# Thiết kế đội hình và lịch sử thi đấu · 02, 05, 06, 13, 15, 16

[Danh mục BA](GAMEPLAY_REQUIREMENTS.md) · [Yêu cầu 02, 05, 06](REQ_STORIES.md) · [Yêu cầu 13, 15, 16](REQ_PLAYER.md)

**Khuyến nghị** — Làm trước một trận có người dự bị, một người vào thay và một người đổi vai giữa hai trận. Chứng minh dữ liệu thực chơi đúng rồi mới dùng nó để xét lời hứa, ra mắt tuyển và thành tích chung. Tất cả tên mới và thứ tự dưới đây là đề xuất SA. Bản thử trong RAM dùng một CLB, đội tuyển và vài cầu thủ có danh tính. Không mô phỏng chi tiết cả thế giới.

## Các điểm nối hiện có

| Căn cứ trong bản làm việc | Hệ quả thiết kế |
|---|---|
| [PlayerId](../crates/goat-core/src/player.rs) là chỉ số. [Population](../crates/goat-world/src/population.rs) tái tạo thuộc tính theo seed. [Rival](../crates/goat-world/src/rival.rs) xét đồng trang lứa, [state.rs](../crates/goat-core/src/state.rs) giữ pc_rival_idx | Cần ánh xạ tường minh giữa các danh sách. Không dùng tên, số áo hay chỉ số cùng giá trị để suy ra cùng người. |
| [Bridge](../crates/goat-bridge/src/api.rs), [TUI](../crates/goat-tui/src/main.rs), [web](../crates/goat-web/src/lib.rs) dùng default_role ở nhiều chỗ. [sim.rs](../crates/goat-match/src/sim.rs) cộng XP theo thuộc tính cho nhiều vai | Tạo chung một đường dựng trận từ phân công. Kiểm cả [tua sự nghiệp](../crates/goat-tui/src/career_sim.rs), XP lúc chọn, kết trận và lúc tập. |
| [state.rs](../crates/goat-core/src/state.rs) cộng caps khi called_up, chỉ cộng bàn khi started. Có đường chốt mùa và đường giải nghệ. [Điều phối tuyển](../crates/goat-tui/src/national_dispatch.rs) và TUI xử lý lượt tuyển | Triệu tập chỉ đổi danh sách. Bàn và caps lấy từ người thực chơi. Kiểm hai đường cộng dồn và điểm di sản trước khi thay luật thật. |

## Dữ liệu và quyền ghi

Đề xuất đặt kiểu dùng chung trong `goat-core`. `goat-world` cung cấp ảnh chụp đội hình và lịch sử thuộc CLB. `goat-match` nhận ảnh chụp, xuất sự kiện. Core nhận bản tóm tắt độc lập với kiểu của match/world, tránh tạo phụ thuộc ngược. Adapter chuyển lệnh và hiển thị kết quả, không tự tính XP, tải hay quyết định HLV.

| Dữ liệu | Khóa và bất biến |
|---|---|
| Người và đội | Mã người ổn định trong sự nghiệp, không tái sử dụng khi giải nghệ. Ánh xạ nguồn và chỉ số sang cùng mã khi có bằng chứng. Cấp và giữ ánh xạ ngay lúc tạo đồng trang lứa hoặc đưa cầu thủ nền vào đội hình. Phân biệt CLB với tuyển. Đổi CLB đóng kỳ thành viên cũ và mở kỳ mới. |
| Trận và phân công | Mã trận duy nhất trong sự nghiệp, giữ khi hoãn. Khóa người × trận. Tách sở trường, nguyện vọng, quyết định HLV, phân công dự kiến và khoảng thực chơi. Khoảng từ sự kiện vào sân đến trước sự kiện ra, có thứ tự trong cùng phút. Vào sân sát còi vẫn có lần ra sân dù phút hiển thị làm tròn về 0. |
| Bản tóm tắt trận | Mã trận, trạng thái chính thức, danh sách đủ điều kiện, khoảng thực chơi, vai, sút, bàn, kiến tạo, đường chuyền thành công có hướng, pha đánh giá và mã sự kiện gốc. Hai người cùng đá khi các khoảng giao nhau. Thay cho nhau tại cùng mốc không tính đá chung. |
| Trạng thái HLV | Theo người và CLB. Giữ nguyện vọng, phạm vi nhiệm vụ, mốc xét lại, lý do và tham chiếu pha. Cửa sổ 02 đếm trận CLB đã xong, 15 đếm trận có pha đủ điều kiện, 04 đếm trận đủ điều kiện theo hợp đồng. Không dùng một bộ đếm cho cả ba. |
| Quan hệ | Khóa cặp theo hai mã sắp tăng. Tách kết quả buổi tập, thành tích quan sát, ký ức tạm trong trận 01. Chuyển đi hoặc giải nghệ khóa yêu cầu mới, giữ thống kê đã có. Chỉ tổng hợp cặp đang theo dõi, tránh tạo mọi tổ hợp người. |

**Luồng ghi.** Kiểm tra phiên bản đội hình và điều kiện khi nhận lệnh. Trả lý do nếu thông tin đã cũ. Tính trước mọi thay đổi trên bản tạm, áp dụng cùng mã thao tác một lần. Kết trận kiểm mã người, thứ tự vào/ra và người thực hiện từng sự kiện. Chốt thống kê, XP, tải và tiến độ theo cùng mã trận. Bản gửi lại giống hệt trả kết quả cũ, khác nội dung thì báo xung đột. Xem trước, yêu cầu sai và gửi lặp không tiến RNG. Khi tích hợp, lưu dấu đã xử lý cùng dữ liệu thay đổi trong cùng lần ghi.

## Chính sách thử

- **13 và 02.** HLV lọc sức khỏe, vị trí hợp lệ, sơ đồ và suất trống trước khi so kỹ năng, độ quen, tải, cam kết và lịch sử phối hợp. Thử quy tắc xếp hạng cố định, hòa thì dùng mã người. Hiển thị căn cứ chính và xung đột với 04. Đổi nguyện vọng không sửa sở trường hoặc cam kết. Dự bị chỉ nhận phân công khi vào sân. Kế hoạch hộ công ở tuổi 32 dùng cùng bộ chọn, lưu nguyện vọng cũ để trả lại sau ba trận hoặc khi dừng sớm.
- **15 và 16.** Tái kiểm nhiệm vụ khi đổi vai, đổi người hoặc mất người bọc lót. Chọn người bọc lót trước, mới điều chỉnh nhịp người chạy bằng phối hợp. Dùng vị trí thực để xét khe và Vision theo 14. Đánh giá từng pha theo mã người và sự kiện. Tập chung thay một buổi trong ngân sách 11, chỉ ghi khi cả hai còn đủ điều kiện. Lời mời, chấp nhận tập và quyết định xếp đội là ba bước riêng.
- **05.** Dự báo bằng bản sao cùng lịch tập, tải và phút giả định. Sắp sự kiện theo ngày và thứ tự trong ngày, đánh dấu mốc hồi phục đã dùng. Năng lượng nhận từ một lịch chung 08/11. Đề xuất quy đổi tải theo thời gian thực chơi và cường độ, kiểm cùng đội hình khi đá tay và tự đá. Nếu hoãn/hủy thì tính lại từ mốc gần nhất trước sự kiện. Trạng thái ra mắt có ba giá trị chưa, đã, không xác minh được.
- **06.** Gắn lời rủ vào mã đề nghị có sẵn. Kiểm lại đối thủ, CLB, thời hạn và phiên bản đề nghị khi ký. Nếu lời rủ mất hiệu lực, yêu cầu xác nhận lại đề nghị thường. Từ ngày quyết định đến cuối mùa lấy thống kê từng người trong cùng khoảng. Danh hiệu chung là giao của hai tập danh hiệu đã được ghi theo giải, mùa và CLB. Nếu nguồn chỉ có tổng mùa, ghi thiếu dữ liệu, không suy ra trận, phút hoặc danh hiệu chung. Bản thử cần lịch sự kiện dựng sẵn cho cả hai nhánh.

## Task có thể giao

Cột phụ thuộc ghi task nội bộ. Phụ thuộc nhánh khác nêu trong đầu ra. Mỗi dải số trong cột BA chỉ cả FR và AC cùng số. Mọi task RAM dùng dữ liệu dựng sẵn và có kiểm thử cùng seed. T10 làm từng màn khi nhánh tương ứng sẵn sàng, chỉ đóng khi hoàn tất các nhánh đã chọn.

| Task | Phụ thuộc | BA | Nơi làm và điều kiện hoàn tất |
|---|---|---|---|
| T01 | — | AC-S, AC-P02, X01, X05 | Core, đề xuất team.rs và world/population.rs. Chốt khóa và tóm tắt trận với nhóm trận, dịch vụ. Test hai người trùng tên, thay cùng mốc, trận hoãn, gửi lặp, đổi CLB. Xuất dữ liệu mẫu cho 04. |
| T02 | T01 | 13.1, X01 | Core positions.rs, roles.rs, team.rs. HLV trả ba phản hồi có lý do, cho từ chối dự bị. Chặn sai bên/vai và đề nghị trễ. LM = WM trái, LB = FB trái. |
| T03 | T02 | 13.2–13.3, AC-P01 | Match sim.rs, live.rs và core state.rs, week.rs. Nối tác nhân trận 10. Chạy ST → LM → LB → ST, kiểm vùng, trọng số, công/thủ, XP đúng vai trận và vai tập. Dự bị ngoài sân không có lượt hoặc XP. |
| T04 | T01 | 05.3, AC-S | Core state.rs, TUI national_dispatch.rs. Thử reducer tuyển mới trên bản sao. Dự bị 0 lượt, vào thay ghi bàn được 1 lượt và 1 bàn. Kết mùa rồi giải nghệ không cộng lại. |
| T05 | T02, T04 | 05.1–05.3, X02 | Core calendar_loop.rs, week.rs. Nối tải tuần 08/11. Test hai nguyện vọng, HLV từ chối, chấn thương rút tuyển, hoãn/hủy, hồi phục và báo cáo phút hai đội. |
| T06 | T03 | 15.1–15.3, AC-P03 | Core team.rs, match live.rs, nối 14. Thử quyền phát động, giữ bóng lỡ nhịp, trả quyền, mở rộng, giới hạn, thu hồi và hoãn xét khi thiếu pha. |
| T07 | T03 | 16.1–16.3, X02, X04, X05 | Core team.rs, week.rs, match live.rs, nối 08/11 và 14. Test từ chối/hủy không tốn buổi, tập xong trừ một lần, thay bạn tập mất hiệu ứng, lý do chọn đội theo lịch sử. |
| T08 | T03 | 02.1–02.3, X01, X05 | Core team.rs, match sim.rs. Dùng thống kê cặp T01 dù chưa tập chung. Đối chứng hai vai, 2/3 lần ra sân, 0 phút chung, dừng sớm và khôi phục nguyện vọng. |
| T09 | T02 | 06.1–06.3, X03, X05 | World rival.rs, transfers.rs, core state.rs. Nối nguồn đề nghị thật. Test không có đối thủ, sai danh tính, rời trước ký, ở lại và chuyển giữa mùa. Kiểm tổng cá nhân và giao danh hiệu. |
| T10 | T05, T06, T07, T08, T09 | AC-S, AC-P01, AC-P03, X01–X05 | TUI main.rs và career_sim.rs, chế độ thử độc lập. Hiện so sánh trước quyết định, lý do HLV, tín hiệu trên sân và báo cáo sau kỳ. Test bốn tổ hợp nhiệm vụ × cặp, thẻ đỏ người bọc lót, nhập lại hành động tự đá. Ghi kết quả chơi thử theo từng AC. |
| T11 | T10 | AC-P02, AC-S, X01–X05 | Sau duyệt, nối vào core, goat-save, TUI, bridge/api.rs, web/lib.rs và client được chọn. Dùng chung bộ dựng trận cho tay/tua. So chạy liên tục với tải lại sau phản hồi, tập, trận và chốt mùa. Đọc save cũ không sửa thành tích. |

## Điều kiện chuyển sang sự nghiệp thật

Chủ dự án chốt tiêu chí HLV, mức ảnh hưởng của nhiệm vụ/cặp, cách quy đổi tải, thứ tự lịch, chi phí buổi và nguồn dữ liệu đối thủ. Chốt riêng tác động caps lên di sản, chiến lược cấp mã và định dạng save. Save cũ giữ sở trường, độ quen, thành tích cũ, vai mặc định và không có nhiệm vụ/cặp. Không mở 05 hoặc 06 trên hồ sơ thiếu bằng chứng tương ứng. Đo thời gian tua mùa và kích thước save trước/sau với cùng seed. Nếu không có dữ liệu người thật ngoài CLB, giữ 06 trong RAM tới khi đáp ứng AC06.3.
