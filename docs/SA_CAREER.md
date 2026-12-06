# Thiết kế sự nghiệp · 03, 04, 08, 09, 11, 12

Đề xuất SA dựa trên [đặc tả BA](REQ_CAREER.md), [BRD dịch vụ](BRD_CAREER_SERVICES.md) và [ca tích hợp](GAMEPLAY_REQUIREMENTS.md). Ưu tiên bản thử 04 chơi được với đội hình dựng sẵn. Các task C01–C11 chỉ dùng RAM. Chưa thay đổi luật sự nghiệp thật, bộ lưu hoặc số liệu cân bằng.

## Ranh giới kỹ thuật

| Căn cứ trong repo | Quyết định thiết kế đề xuất |
|---|---|
| [TUI](../crates/goat-tui/src/main.rs) chứa `generate_transfer_offers`, `run_contract_negotiation`. [Reducer](../crates/goat-core/src/state.rs) nhận điều khoản qua `ExecuteTransfer` | Tách phần sinh lời mời ở tầng Rust có dữ liệu thế giới. Đóng băng danh sách theo kỳ. Core chỉ nhận dữ liệu CLB chuẩn hóa. Khi tích hợp, UI gửi mã lời mời và phương án, không gửi số tiền được hưởng |
| `AgitateForTransfer` tăng chỉ số chịu phạt. `pc_longest_club_tenure` tăng mỗi mùa. [Legacy](../crates/goat-meta/src/legacy.rs) và [Pantheon](../crates/goat-meta/src/pantheon.rs) dùng dữ liệu khác nhau | Core quản lý cam kết và lịch sử cùng CLB. Tầng gọi dùng goat-meta tính điểm trên bản sao. Core không phụ thuộc ngược vào meta, world hay match |
| [Lịch](../crates/goat-calendar/src/clock.rs) dùng epoch day, năm 365 ngày. [Luật tuần](../crates/goat-core/src/week.rs) đã có hạ tải. Tự đá có đường nghỉ mặc định | Một bộ xử lý buổi tập theo tuần lịch dùng chung cho chơi tay, tự đá, tua. Giáo án gốc và chính sách giảm tải tạm là hai đầu vào riêng |
| TUI gọi `CollectWage`. `SettleSeasonEconomy` cũng cộng lương. [Gói đầu tư](../crates/goat-core/src/tuning.rs) gộp HLV và dinh dưỡng | Dùng một quyết toán theo mùa, giảm thời hạn hợp đồng một lần. Tách thành phần phí và hiệu quả HLV theo ngày sử dụng. Giữ phần dinh dưỡng, chi phí khác và ngưỡng phá sản |
| [goat-save](../crates/goat-save/src/save.rs) ghi nhị phân, VERSION = 19 khi rà soát | Thử bằng cấu trúc Rust độc lập ngoài WorldState. Chỉ thêm trường lưu sau duyệt. Không dùng tệp save làm cơ chế sao chép bản thử |

## Trạng thái và thứ tự xử lý

**Kỳ chuyển nhượng.** Định danh CLB ổn định qua đổi giải. Không dùng tên hiển thị hoặc vị trí trong bảng giải làm khóa. Mỗi lời mời gốc có mã duy nhất trong kỳ, hạn, trần CLB, hai gói nếu có 04 và tối đa một kết quả trả giá chung. Rust lưu người thương lượng, gói, điều khoản, phí, mức sàn và kết quả dù không nhượng bộ. Dùng luồng RNG riêng gắn kỳ và lời mời, không đổi seed khi đổi gói. Xem trước chỉ đọc. Kết quả dưới sàn vẫn hiện. Không tự ký, gây sức ép hay từ chối.

**Ký.** Kiểm tra lại kỳ, hạn, mã, phiên bản điều khoản, trần CLB, tiền khả dụng và quyền ký. Tính bằng số nguyên có kiểm tra tràn, quy đổi đơn vị một lần tại ranh giới. Trên bản sao tính thưởng, phí, hợp đồng, CLB, chuỗi gắn bó và vai cam kết. Công bố cùng lúc với biên nhận có mã giao dịch. Lỗi trả trạng thái và RNG cũ. Lệnh lặp trả biên nhận cũ hoặc báo đã đóng. Gia hạn cùng CLB không đi qua nhánh tăng số CLB. So sánh tách tiền khả dụng, tổng bảo đảm sau phí, ròng bình quân năm và giả định trung thành.

**Theo dõi hợp đồng.** Lưu chuỗi hiện tại, dài nhất, mốc bắt đầu, CLB từng phục vụ và mức tin cậy lịch sử. Cam kết khóa theo hợp đồng, CLB và vai lúc ký. Nhận điều kiện tại chốt đội hình và các đoạn thực chơi khi kết thúc trận, khử lặp bằng FixtureId. Đủ chỉ tiêu thì đóng. Hết cửa sổ mà thiếu thì dừng tua, cho gia hạn một lần hoặc xin đi bằng lý do vi phạm riêng. Lưu yêu cầu đang chờ để thị trường đọc, không gọi AgitateForTransfer. Không tự tạo lời mời. Đổi HLV giữ số đếm, hết hợp đồng, chuyển đội hoặc giải nghệ đóng và ghi lý do.

**Lịch và dịch vụ.** Duyệt từng mốc ngày kể cả khi tua. Trước khi đi qua hạn ký phải dừng tại ngày còn quyền quyết định. Ngày hết hạn loại hỗ trợ trước buổi tập. Dùng tuần chung của lịch cho CLB/tuyển. Lưu tuần đã xử lý, kết quả nghỉ/tập và lịch sử đổi giáo án có hiệu lực. Trước buổi xét nghỉ, kiệt sức, giảm sớm, rồi tải gốc. Phân bổ thời lượng tập đôi trong cùng buổi. Sau thay đổi chỉ số xét mở quyền theo từng chuyên môn, cấp và loại dịch vụ bằng phép OR. Quyền đã mở chỉ tăng. Cờ đã nhắc gắn với kỳ hoặc phiên bản lịch hẹn. Xem lại giáo án không dừng tua. Tắt giảm tải khi kết thúc đợt tua.

**Hai nhánh.** Bộ chạy Rust không có quyền ghi save. Chụp trạng thái trước quyết định gồm thế giới, lịch, RNG từng luồng, lời mời, đội hình, dịch vụ và hàng đợi. Chạy tuần tự từ hai bản sao độc lập để giới hạn bộ nhớ. Mỗi nhánh áp cùng chính sách tự đá, bỏ giao dịch tùy chọn, dừng nếu thiếu luật bắt buộc hoặc giải nghệ. Trả số liệu tăng trong kỳ, ngày dừng, dữ liệu thiếu và nhãn giả định. Cho hủy giữa hai bước lịch. Đo thời gian và bộ nhớ một mùa trước khi đưa lên thiết bị.

## Task triển khai

Cột phụ thuộc ghi task nội bộ trực tiếp. Mỗi số trong cột FR/AC chỉ cả yêu cầu và ca cùng số, ví dụ 04.1 là FR04.1 và AC04.1. Tên module mới là đề xuất, đường dẫn Rust tính từ `crates/`. Mỗi bản thử có kiểm tra tự động và đường chạy TUI độc lập, bật chủ động. Không mở save thật từ bản thử.

| Task | Phụ thuộc | FR/AC | Nơi làm và đầu ra | Điều kiện hoàn tất |
|---|---|---|---|---|
| C01 | — | 04.1–3 | goat-core/src/promise.rs mới. Hai gói, bộ đếm theo trận, quyền xin đi | Bảy trận mẫu ra 2/5, thêm một lần đúng vai hoàn thành. Dự bị, vai đổi, trận lặp và xin đi lặp đều đúng |
| C02 | C01 | 04.1–3 | goat-tui/src/career_trial.rs mới. Chọn gói, xem lý do từng trận, xử lý thất hứa | Chơi hết cả hai nhánh, hủy không kích hoạt. Chưa có người mua vẫn ở CLB |
| C03 | — | 08.1–2 | goat-core/src/week.rs, state.rs và TUI thử. Hàm tải thực và báo cáo theo tuần | Với T thử 35 kiểm tra 19/20/34/35. Tắt trả đúng RNG cũ. Dừng ở tuần hai, đối chiếu đến tuần chung |
| C04 | — | 09.2, 03.2 | goat-core/src/tenure.rs mới, goat-meta/src/legacy.rs. Tính chuỗi và độ tin cậy | Chuyển, quay lại, gia hạn, mùa dở và lịch sử thiếu đều có ca. Ví dụ BA đạt 100/95 |
| C05 | C04 | 09.1–2 | goat-core/src/offers.rs mới, goat-tui/src/main.rs và TUI thử. Tách lời mời thật, bản xem thu nhập, tuổi và Legacy | Tuổi 33 so hết hạn 34/36, không dựng gia hạn. Lặp xem không đổi RNG. Thiếu lịch sử ẩn điểm |
| C06 | — | 11.2, 12.1 | goat-core/src/services.rs mới. Danh mục cấu hình, quyền thuê và thông báo | Đạt riêng từng mốc ở lúc tạo hoặc giữa tua rồi tụt vẫn mở một lần. Không tự thuê hay tăng lời mời |
| C07 | C03 | 11.1, 08.2 | goat-core/src/calendar_loop.rs, state.rs. Một buổi theo tuần và lịch nhắc | Hai trận, tự đá, tua, đổi giáo án sau buổi, nghỉ rồi trở lại. Không tập bù hay dừng vì nhắc |
| C08 | C06, C07 | 11.2–3 | goat-core/src/services.rs, tuning.rs, state.rs và TUI thử. Thuê, áp hỗ trợ, quyết toán mẫu | Hết tiền, sát trần, lệch chuyên môn, hết hạn đúng ngày tập, vắt mùa. Không trùng lương, phí hoặc hệ số. Báo tiến bộ đo được |
| C09 | C01, C05, C06 | 12.1–2 | goat-core/src/offers.rs, services.rs. Ủy quyền, một lượt trả giá, trần và sàn | Đổi gói hay người không thêm lượt. CLB giữ giá, ròng giảm, dưới sàn và không có lời mời đều hiển thị đúng |
| C10 | C09 | 12.3, 04.1, 09.1 | goat-core/src/offers.rs, state.rs và TUI thử. Ký nguyên tử và chặn tua qua hạn | Chỉ ký phương án mới qua đại diện mới thu phí. Bấm lặp, hết hạn, thiếu tiền, sai phiên bản không ký dở |
| C11 | C08, C10 | 03.1–2 | Tách vòng chạy không I/O từ goat-tui/src/career_sim.rs và main.rs. Bảng so hai nhánh trong TUI thử | Đảo thứ tự, lặp, hủy vẫn giữ nguyên nguồn. Đếm vào sân từ dữ liệu thực, báo thiếu khi không có. Kiểm tra dừng sớm |
| C12 | C02, C08, C10 | 04, 08, 09, 11, 12 | Sau duyệt, nối reducer, lịch, đội hình và goat-save/src/save.rs theo từng nhóm được chọn | Kiểm tra X01–X03 trên dữ liệu thật. Qua mùa và tải lại quanh mỗi mốc, một lương, một lần giảm hạn, một phí, không mất lượt hoặc quyền |
| C13 | C11, C12 | 03.1–2, 04, 08, 09, 11, 12 | Tái dùng điều phối Rust chung trong goat-tui, goat-bridge/src/api.rs, goat-web/src/lib.rs. Nối app và web theo nền tảng được duyệt | Cùng trạng thái/lệnh trên các client cho cùng kết quả. Kiểm tra lệnh cũ, màn xem trước, hủy nhánh, thông báo và dừng tua |
| C14 | C13 | 03.3 | Sau duyệt riêng, goat-save và bộ chạy nhánh. Lưu ảnh trạng thái trước kỳ kèm phiên bản luật/dữ liệu và lựa chọn thật | Sau giải nghệ chỉ mở kỳ tương thích. Tách lịch sử thật và giả định, sai phiên bản hoặc thiếu dữ liệu khóa kỳ, không ghi đè hồ sơ |

## Điều kiện tích hợp

- **C12** cần dữ liệu vai thực, phút thi đấu và đủ điều kiện từ 10/13 cho 04, lịch tải chung 05/16 cho X02 và mã CLB, lời mời dùng chung với 06. Nếu chưa có, giữ phần tương ứng trong bản thử. Khi tách PR, nối lịch và tiền trước, nối hợp đồng sau. C11 không chặn tích hợp các phần độc lập.
- Chủ dự án chốt D-01–03 của BRD, cách đổi ba tháng ra ngày, ngưỡng tải, mức giảm lương, xử lý tự từ chối vai, ngưỡng phút, danh tiếng chuyên môn, giới hạn CLB và cách tính mùa dở. Bản thử dùng cấu hình hiển thị rõ cho người thử.
- Đọc save cũ bằng nhánh phiên bản. Khởi tạo quyền từ chỉ số hiện có, không suy ngược mốc đã từng đạt. Giữ nghĩa vụ gói cũ đến ranh giới được duyệt. Đánh dấu lịch sử không đủ tin cậy, không tự tạo hợp đồng dịch vụ hoặc ghi nhận đã quyết toán khi thiếu bằng chứng. Kiểm tra nâng cấp trên bản sao và giữ tệp gốc nếu lỗi.
- **C14** chọn ảnh trạng thái tại kỳ vì chỉ seed không khôi phục được mọi lệnh. Đánh đổi là dung lượng và phụ thuộc phiên bản luật. Đo kích thước mỗi kỳ, duyệt giới hạn lưu trước khi làm. Không yêu cầu C14 để phát hành các phần còn lại.
