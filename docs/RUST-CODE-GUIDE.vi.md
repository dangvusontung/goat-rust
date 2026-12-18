# Đọc mã Rust của Become the GOAT

Unity gọi các hàm chung trong `goat-bridge` qua [thư viện Career](../spikes/unity_vision/Career/src/lib.rs). Khi người chơi đá một trận, bridge nhận kết quả từ `goat-match`, chuyển kết quả thành các thao tác cập nhật trạng thái (`Intent`), rồi trả dữ liệu về màn hình. Web và TUI là hai giao diện kiểm thử cùng lõi Rust.

## Tìm crate theo việc cần làm

| Crate | Khi nào đọc |
|---|---|
| [goat-bridge](../crates/goat-bridge/src/api.rs) | Muốn biết Unity gọi gì khi bắt đầu sự nghiệp, đá trận, chọn hành động hoặc lưu game. |
| [goat-core](../crates/goat-core/src/state.rs) | Muốn theo dõi trạng thái cầu thủ thay đổi thế nào. Hàm `reduce` nhận trạng thái hiện tại và một `Intent` để tạo trạng thái tiếp theo. |
| [goat-match](../crates/goat-match/src/sim.rs) | Muốn xem một lựa chọn được giải quyết ra sao, ai ghi bàn và trận kết thúc thế nào. |
| [goat-world](../crates/goat-world/src/lib.rs) | Làm việc với CLB, giải đấu, đội hình NPC, chuyển nhượng hoặc tái dựng thế giới theo ngày. |
| [goat-calendar](../crates/goat-calendar/src/lib.rs) | Theo dõi tiến trình theo ngày và thứ tự chạy các hệ thống trong lịch. |
| [goat-training](../crates/goat-training/src/lib.rs) | Tìm mô hình và quy tắc tập luyện. Để theo dõi một tuần tập của nhân vật trong sự nghiệp, đọc thêm nhánh tiến tuần ở `goat-core`. |
| [goat-traits](../crates/goat-traits/src/models.rs) | Tìm đặc điểm cầu thủ, cấp độ hiện tại và giới hạn phát triển của từng đặc điểm. |
| [goat-meta](../crates/goat-meta/src/lib.rs) | Tìm quy tắc tính danh tiếng, giải thưởng và đánh giá di sản sự nghiệp. |
| [goat-save](../crates/goat-save/src/save.rs) | Kiểm tra dữ liệu nào được ghi vào save, dữ liệu nào được dựng lại và cách đọc phiên bản cũ. |
| [goat-rng](../crates/goat-rng/src/lib.rs) | Sinh số ngẫu nhiên có thể lặp lại từ cùng một seed. |
| [goat-fixed](../crates/goat-fixed/src/lib.rs) | Tính toán và hiển thị các giá trị dùng số học dấu phẩy cố định. |
| [goat-tui](../crates/goat-tui/src/main.rs) | Chạy thử sự nghiệp trong terminal. Các công cụ cùng crate như `career-sim` và `match-batch` dùng để chạy mô phỏng hàng loạt. |
| [goat-web](../crates/goat-web/src/lib.rs) | Theo dõi cách bản kiểm thử trên trình duyệt gọi engine qua WebAssembly. |

## Theo dấu hai lỗi dễ nhầm

**Bàn thắng của đội và thống kê cá nhân.** Nếu tỷ số đúng nhưng số bàn cá nhân sai, bắt đầu ở `GoalCredit`. Mỗi bản ghi có người ghi bàn và người kiến tạo. Hàm `pc_goal_contributions` đếm hai trường đó cho cầu thủ người chơi. Bridge dùng cùng hàm cho cả đá tự động và đá tương tác. Test `mobile_round_persists_credited_goals_and_assists` chạy trận mở màn seed 9 qua cả hai đường gọi. Đồng đội ghi bàn duy nhất từ đường chuyền của người chơi, nên kết quả cá nhân phải là 0 bàn và 1 kiến tạo. [Dữ liệu bàn thắng](../crates/goat-match/src/beats.rs) · [API và test mobile](../crates/goat-bridge/src/api.rs)

**Cache khi quay về trước ngày đóng cửa chuyển nhượng.** Hàm `events_through` đếm số mốc chuyển nhượng đã đến ở ngày cần đọc. `SimulationSession::population_deep` đối chiếu con số đó với số mốc cache đã xử lý. Nếu cache đã đi quá xa, session dựng lại thế giới. Khi khôi phục checkpoint, session cũng kiểm tra mốc này. Test `rewinding_across_market_close_matches_fresh_replay_after_resume` dùng seed 42, đi từ ngày 61 về ngày 60 và so sánh CLB, hợp đồng, lịch sử đăng ký cùng ngân sách với một session mới. [Lịch chuyển nhượng](../crates/goat-world/src/market.rs) · [Session và test quay lại ngày cũ](../crates/goat-world/src/session.rs)

## Các hành vi liên quan

| Cần kiểm tra | Đoạn mã và trách nhiệm |
|---|---|
| Thể lực sau trận | [MatchResult::league_participation](../crates/goat-match/src/sim.rs) tạo cập nhật thể lực theo số phút ra sân và cộng kinh nghiệm làm quen vai trò. Đá đủ 90 phút tốn 25 thể lực, kể cả trận sạch thẻ. |
| Phản hồi khi chọn hành động | [ActiveMatchState::choice_moment_since](../crates/goat-match/src/sim.rs) lấy hành động vừa được giải quyết để giao diện hiển thị đúng kết quả dù NPC đã chơi tiếp. |
| Triệu tập đội tuyển | [roster_from_population](../crates/goat-world/src/competitions.rs) xét điều kiện ra sân trước khi chốt 3 thủ môn và 20 cầu thủ sân. |
| Thay người ở giờ nghỉ | [Team::substitute](../crates/goat-core/src/npc_match.rs) xét cầu thủ sân mệt ở phút 45 và chọn cầu thủ dự bị hợp lệ. |
| Trait sau khi tải save | [CreatePlayer](../crates/goat-core/src/state.rs) giữ seed tạo cầu thủ. [goat-save](../crates/goat-save/src/save.rs) lưu thêm seed khi nó khác seed thế giới. [TUI](../crates/goat-tui/src/main.rs) dùng lại seed đó trong `creation_traits`. Với save cũ thiếu seed riêng, game dùng seed thế giới. |
| Khoảng ngẫu nhiên bao trùm toàn bộ u64 | [RngSource::next_range_u64](../crates/goat-rng/src/lib.rs) lấy trực tiếp giá trị RNG cho khoảng từ 0 đến `u64::MAX`, tránh tràn khi tính độ rộng. |
| Số âm nằm giữa −1 và 0 | [Fixed](../crates/goat-fixed/src/lib.rs) định dạng dấu và độ lớn riêng, nên cả `Display` và `Debug` đều giữ dấu âm của `-0.125`. |

## Chạy kiểm tra

Chạy từ thư mục gốc của repo. Hai lệnh đầu kiểm tra riêng hai tình huống trên. Lệnh cuối chạy định dạng, Clippy, toàn bộ test workspace và các bước kiểm tra mô phỏng sự nghiệp.

```sh
cargo test -p goat-bridge mobile_round_persists_credited_goals_and_assists
cargo test -p goat-world rewinding_across_market_close_matches_fresh_replay_after_resume
bash scripts/test.sh
```

## Đọc save từ bản Unity M2a

[Hàm `load_from_file_mobile`](../crates/goat-save/src/save.rs) nhận thêm save tuần v19–22 khi đọc sự nghiệp hoặc bản chụp đội hình. V19 của mobile trùng cấu trúc v19 trước khi có mã SIM. Các phiên bản v20–22 của mobile có dấu riêng ngay sau năm bắt đầu sự nghiệp. Trình đọc thường vẫn kiểm tra phiên bản mô phỏng.

Lần lưu tiếp theo dùng SIM16 và cấu trúc v32. Khi cần giữ thời gian ở CLB, danh hiệu, đợt tập trung đội tuyển hoặc bảng đấu chờ chốt, trò chơi dùng v33. Bản M2a cũ không đọc được save đã ghi lại. [Kiểm thử chuyển đổi](../crates/goat-save/tests/save_roundtrip.rs) và [kiểm thử quốc tịch](../crates/goat-bridge/tests/spec_bridge_parity.rs) theo dõi hai luồng này.
