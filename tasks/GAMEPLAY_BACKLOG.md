# Kế hoạch triển khai gameplay · Đề xuất của SA

06/12/2026 · [Yêu cầu BA](../docs/GAMEPLAY_REQUIREMENTS.md) · [Kiến trúc chung](../docs/architecture.md)

**P0 đã có bản thử trong RAM.** [Cách chạy và kết quả kiểm tra](../docs/P0_TRIALS.md). Chưa qua mốc chơi thử với người thật hoặc duyệt tích hợp.

**Ưu tiên một bản trận 15 phút chơi được trước.** Nếu chỉ có một người, làm chuỗi dẫn đến M06. Nếu có ba nhóm, giao M01 cho nhóm trận, T01 cho nhóm đội hình và C01 cho nhóm sự nghiệp. Mục 04 có thể chơi thử sớm với đội hình dựng sẵn. Mục 07 đã bị thay thế, không giao task. Đây là thứ tự đề xuất, chưa phải cam kết roadmap.

## Cách giao việc

Mỗi mã trong bảng bên dưới trỏ tới thiết kế, vị trí sửa, yêu cầu BA và tiêu chí hoàn thành trong [nhóm M · trận](../docs/SA_MATCH.md), [nhóm T · đội hình](../docs/SA_TEAM.md), [nhóm C · sự nghiệp](../docs/SA_CAREER.md). Dùng mã trong phạm vi kế hoạch này, không thay thế các TASK hiện hữu.

P0 kiểm chứng vòng chơi chính và các dữ liệu dùng chung. P1 kiểm chứng hệ quả giữa trận và sự nghiệp. P2 mở rộng các nhánh phụ thuộc nhiều luật. P3 đưa phần đã chọn vào game. P4 cần quyết định riêng về lịch sử. Ưu tiên thấp hơn có thể làm sớm nếu đủ đầu vào. Phụ thuộc và điều kiện duyệt luôn có hiệu lực.

| Ưu tiên | Task | Đầu ra chính | Phụ thuộc trong nhánh |
|---|---|---|---|
| P0 | [M01](../docs/SA_MATCH.md) | Đầu vào trận và nhật ký | — |
| P0 | [T01](../docs/SA_TEAM.md) | Định danh và lần ra sân | — |
| P0 | [C01](../docs/SA_CAREER.md) | Hai điều khoản ký | — |
| P0 | [M02](../docs/SA_MATCH.md) | Nhịp trận và lệnh | M01 |
| P0 | [M03](../docs/SA_MATCH.md) | Nhận biết khe chuyền | M01 |
| P0 | [C02](../docs/SA_CAREER.md) | Kiểm chứng lời hứa | C01 |
| P0 | [M04](../docs/SA_MATCH.md) | Thế trận theo vùng | M02, M03 |
| P0 | [M05](../docs/SA_MATCH.md) | Kỷ luật và người kèm | M02 |
| P0 | [M06](../docs/SA_MATCH.md) | Chơi thử 15 phút | M04, M05 |
| P1 | [T02](../docs/SA_TEAM.md) | Xin thử vị trí | T01 |
| P1 | [T03](../docs/SA_TEAM.md) | Vai thực chơi và XP | T02 |
| P1 | [T04](../docs/SA_TEAM.md) | Lượt khoác áo tuyển | T01 |
| P1 | [C03](../docs/SA_CAREER.md) | Giảm tải sớm | — |
| P1 | [C04](../docs/SA_CAREER.md) | Thời gian gắn bó | — |
| P1 | [C05](../docs/SA_CAREER.md) | So hợp đồng | C04 |
| P1 | [C06](../docs/SA_CAREER.md) | Mở quyền thuê dịch vụ | — |
| P1 | [M07](../docs/SA_MATCH.md) | Số 9 thích nghi | M06 |
| P1 | [C07](../docs/SA_CAREER.md) | Giáo án theo tuần | C03 |
| P1 | [T05](../docs/SA_TEAM.md) | Lịch CLB và tuyển | T02, T04 |
| P2 | [C08](../docs/SA_CAREER.md) | HLV cá nhân | C06, C07 |
| P2 | [T06](../docs/SA_TEAM.md) | Trách nhiệm chiến thuật | T03 |
| P2 | [T07](../docs/SA_TEAM.md) | Tập đôi | T03 |
| P2 | [T08](../docs/SA_TEAM.md) | Người kế nhiệm | T03 |
| P2 | [T09](../docs/SA_TEAM.md) | Đối thủ về cùng đội | T02 |
| P2 | [T10](../docs/SA_TEAM.md) | Chơi thử đội hình | T05, T06, T07, T08, T09 |
| P2 | [C09](../docs/SA_CAREER.md) | Ủy quyền và trả giá | C01, C05, C06 |
| P2 | [C10](../docs/SA_CAREER.md) | Ký và thu phí | C09 |
| P2 | [C11](../docs/SA_CAREER.md) | Hai nhánh một mùa | C08, C10 |
| P3 | [M08](../docs/SA_MATCH.md) | Trận đầy đủ | M06 |
| P3 | [T11](../docs/SA_TEAM.md) | Đội hình trong sự nghiệp | T10 |
| P3 | [C12](../docs/SA_CAREER.md) | Luật sự nghiệp tích hợp | C02, C08, C10 |
| P3 | [M09](../docs/SA_MATCH.md) | Client trận | M08 |
| P3 | [C13](../docs/SA_CAREER.md) | Client sự nghiệp | C11, C12 |
| P4 | [C14](../docs/SA_CAREER.md) | Quay lại kỳ cũ | C13 |

## Hợp đồng giữa các nhóm

- M01 và T01 cùng thống nhất khóa trận, cầu thủ, vị trí, vai và sự kiện. T01 sở hữu định nghĩa dùng chung. M01 dùng dữ liệu dựng sẵn trước khi có đội hình thật. Một người ghép thay đổi trong các file dùng chung, đặc biệt state.rs, sim.rs và main.rs.
- Khi ghép đội hình, T03 nhận đầu vào của M01. T06/T07 dùng sự kiện quan sát và chuyền của M03. C02 dùng kết quả ra sân từ T01/T03. T09 đọc đề nghị thật cùng định danh với C05. T05/T07 dùng chung sổ tuần C07. Thử độc lập được dùng dữ liệu dựng sẵn, nghiệm thu tích hợp phải dùng đầu ra thật.
- Core Rust sở hữu luật. Nhóm đội hình ghi lần ra sân, nhóm sự nghiệp ghi tiền và tuần tập, nhóm trận ghi diễn biến. Chỉ một đầu mối tích hợp áp dụng kết quả trận, duyệt thay đổi codec và nối các client. Không ghi cùng sự kiện ở cả adapter và core.

## Điều kiện chuyển từ bản thử sang game

| Mốc | Ai quyết định | Bằng chứng cần có |
|---|---|---|
| G1 · Chọn tính năng | Chủ dự án + thiết kế | Lượt chơi thử có nhật ký, tín hiệu người chơi nhớ, đánh đổi họ hiểu và trường hợp không có cơ hội. Chốt luật và tham số từng nhánh. Chưa đạt thì sửa bản thử |
| G2 · Thay cơ chế trận | Chủ dự án + lead Rust | M06 tái hiện được, so lệch phân bố và thời gian chờ với luồng cũ. Chốt quy tắc cuối trận, thay người và tương thích seed. Cho phép M08 riêng |
| G3 · Dữ liệu dài hạn | Chủ dự án + người phụ trách save | Chốt trường không thể tái tạo, cách đọc save cũ, sao lưu và khôi phục. Áp dụng trước mọi thay đổi định dạng, kể cả chỉ thêm một bộ đếm |
| G4 · Quay lại quyết định cũ | Chủ dự án | Đo dung lượng, chi phí tái tạo, khả năng phát lại khi đổi phiên bản. Có cách xử lý thiếu lịch sử. Thiếu duyệt thì dừng ở bản thử 03 hiện tại |

## Task tích hợp dùng chung

Các task sau áp dụng theo từng tính năng được chọn. Không cần đợi tất cả bản thử. C12 và T11 dùng chung phần lưu do I01 phụ trách. Tách PR theo tính năng, không tạo hai phiên bản save song song.

| Task | Khi nào bắt đầu | Đầu ra và điều kiện hoàn thành |
|---|---|---|
| I01 · P3 · Rust/save | G1, G3 nếu đổi save, có dữ liệu mẫu từ nhánh đã chọn | Chuẩn bị điều phối dùng chung và codec trong goat-save. Đọc mẫu v19 và bản cũ được hỗ trợ, từ chối dữ liệu hỏng, giữ slot gốc. Lưu/tải tại ranh giới hợp lệ rồi chạy tiếp khớp trạng thái và RNG. Không suy diễn lịch sử thiếu |
| I02 · P3 · QA tích hợp | Các phần tương ứng của M08, T11, C12 | Chạy X01–X05 bên dưới khi đủ nhánh. Gắn seed, đầu vào, nhật ký và sai khác đầu tiên vào kết quả. Đánh dấu ca chưa đủ nhánh, không tính đạt |
| I03 · P3 · Client/QA | I02 và phần client tương ứng M09, T11, C13 | Phát cùng chuỗi lệnh TUI, WASM, Flutter. Khớp trạng thái Rust, thông báo, lựa chọn và lỗi lệnh cũ. Kiểm tra tắt tính năng, mở save cũ và khôi phục bản sao. Chỉ phát hành nhánh đạt |

| Ca BA | Kết quả phải quan sát khi ghép |
|---|---|
| X01 | Dự bị không vào sân không có XP hay lần đá cặp. Cam kết tính đúng mẫu trận đủ điều kiện. Đổi nhiệm vụ giữ nguyên vai |
| X02 | Tuần CLB + tuyển + tập đôi có một ngân sách sức và một lần tập. Không cộng hỗ trợ hai lần |
| X03 | Thử hai nhánh không đổi tiền, RNG hay hạn đề nghị gốc. Ký phương án còn hiệu lực một lần, giữ cam kết và phí đúng |
| X04 | Đồng đội chạy nhưng người chuyền không thấy. Hết trận chỉ xóa ký ức ngắn hạn, không xóa quan hệ |
| X05 | Đổi đội hoặc giải nghệ chấm dứt quyền xin đá cặp. Thành tích không chuyển sang người cùng số áo |

Mỗi PR ghi FR/AC đã kiểm, seed đối chứng và hạn chế. Giữ nguyên giá trị kỳ vọng của các test seed đã khóa. Đo thời gian tua, bộ nhớ hai bản sao và kích thước save trước/sau trên cùng cấu hình. Chưa có số đo để cam kết hiệu năng hay ngày hoàn thành.
