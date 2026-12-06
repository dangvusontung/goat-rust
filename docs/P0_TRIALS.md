# Chơi thử P0 · Become the GOAT

[Task và điều kiện duyệt](../tasks/GAMEPLAY_BACKLOG.md) · [Yêu cầu](GAMEPLAY_REQUIREMENTS.md)

Hai lệnh độc lập trong RAM. Chạy từ thư mục gốc repo. Không có kết quả nào được ghi vào sự nghiệp. Để trở lại game cũ, chạy goat-tui không kèm cờ thử.

## Trận 15 phút · M01–M06

```sh
cargo run --offline -p goat-tui --bin goat-tui -- --match-trial --seed 42 --feedback
cargo run --offline -p goat-tui --bin goat-tui -- --match-trial --seed 42 --short --deep --pressure 80 --fast
```

Chọn số, bấm a để máy chọn riêng lượt này, f để đổi tốc độ, q để thoát. Nhịp trình bày mặc định chờ 0,6 giây mỗi phút mô phỏng. Tua bỏ thời gian chờ, vẫn hỏi trước mỗi quyết định. Thử --bench để quan sát đoạn không có lượt. --auto chọn toàn bộ. --help liệt kê các cờ.

**Phát lại và đo chờ.** Nhật ký QA có thông tin người chơi chưa biết. Chuyển stderr vào tệp riêng khi chơi thử. Giữ nguyên phiên bản, seed và tham số trận. Thời gian hiển thị, phản hồi và thời gian nhập nằm ngoài nhật ký đối chiếu. Chạy lệnh sau khi đã build.

```sh
target/debug/goat-tui --match-trial --auto --trace 2>auto.log
awk '/^CHOICE / {print $2}' auto.log | target/debug/goat-tui --match-trial --fast --trace 2>replay.log
diff -u auto.log replay.log
```

Khi thử với người chơi, dùng --feedback và ghi stdout. Đối chiếu câu trả lời với sự kiện đầu tiên khác sau khi đổi một lựa chọn. Ghi số người nhớ đúng tín hiệu, số người bỏ lỡ và số người chưa gặp cơ hội. Thời gian giữa lượt loại thời gian nhập, báo riêng chờ đầu, cuối và đoạn không lượt. Chưa có kết quả chơi thử với người thật.

## Hợp đồng · T01, C01–C02

```sh
cargo run --offline -p goat-tui --bin goat-tui -- --promise-trial
```

Dùng đội hình và lương mẫu. So hai điều khoản trước khi ký. Với gói cam kết, theo dõi từng trận và lý do tính hoặc loại. Thử xin ra đi hoặc cho thêm thời gian. Quyền xin đi không tạo đề nghị mua.

## Mốc so sánh trước tích hợp

06/12/2026 · HEAD 5fec7b0 và thay đổi cục bộ. Lệnh `cargo test --offline -p goat-match` trước khi nối P0 đạt 27/27. SHA-256 hai tệp mô phỏng đã có trong bản làm việc lúc đo

```text
955216f9dbb9c736a238bf56dd30db2a36580da20c8f0630e1e31cc59a92a47c  sim.rs
5c0ae2383e76602472bfa5701591e3013012c508a5f9b08297353f4cad21e579  live.rs
```

Việc thay người thật, nối lịch, bridge, web và thay đổi định dạng save nằm ngoài P0. Các thông số mô phỏng là tham số thử. Chưa dùng kết quả thử để thay cơ chế trận chính.

## Đối chứng nhận ra khe và thực hiện đường chuyền

```sh
cargo test --offline -p goat-match --lib ac14_1_3_two_on_one_probe -- --nocapture
```

Hai vai điều khiển, cùng 1.000 seed từ 0 đến 999, sức ép 70. Kết quả từng vai giống nhau. Độ trễ tính cả lần bỏ lỡ. So ảnh hưởng ShortPassing trên hai hàng cuối vì cùng 1.000 lượt nhả bóng.

| Vision người chuyền | ShortPassing | Độ trễ trung bình (nhịp) | Bỏ lỡ | Đến đích / nhả bóng |
|---|---|---|---|---|
| 30 | 30 | 1,190 | 450/1.000 | 233/550 |
| 90 | 30 | 0,147 | 0/1.000 | 421/1.000 |
| 90 | 90 | 0,147 | 0/1.000 | 859/1.000 |

Đây là đối chứng cho mô hình thử hai đánh một. Không dùng các tỷ lệ này làm mục tiêu cân bằng cho trận thật.

## Kết quả triển khai

| Task | Mã và kiểm chứng |
|---|---|
| M01, M02, M04 | [Luồng trận](../crates/goat-match/src/flow.rs), [thế trận](../crates/goat-match/src/flow/pitch.rs), [kiểm thử](../crates/goat-match/src/flow/tests.rs). Phát lại 64 seed, hai lệnh đồng thời, nhịp cuối, thay đổi từng yếu tố |
| M03, M05 | [Chuyền](../crates/goat-match/src/passing.rs), [phản ứng](../crates/goat-match/src/reactions.rs). Kiểm khe đóng, đúng người nhận thẻ và ký ức theo người chứng kiến |
| M06 | [TUI trận](../crates/goat-tui/src/match_trial.rs), [chạy trong thư mục trống](../crates/goat-tui/tests/p0_trials.rs). Seed 42 tự đá thường và nhập lại khi tua có nhật ký giống nhau, 1–1, sức 74, 8 lượt. Một lần đo ở tốc độ thường có trung vị giữa lượt 0,60 giây, dài nhất 1,81 giây |
| T01, C01, C02 | [Đội hình](../crates/goat-core/src/team.rs), [cam kết](../crates/goat-core/src/promise.rs), [kiểm thử](../crates/goat-core/tests/team_promise_trial.rs), [TUI hợp đồng](../crates/goat-tui/src/career_trial.rs). Thử thêm thời gian từ 2/5 đến 3/6, hoàn thành |

Trận thử dùng 4 nhịp/phút, 5 vùng sân và 3 cầu thủ mô phỏng riêng. Phần còn lại dùng sức mạnh tuyến. Xô xát dùng mức hung hăng và danh tiếng trung tính, hai thẻ vàng thành đỏ. Hợp đồng mẫu hai năm có lương 100.000 hoặc 90.000 €/năm. Bất kỳ khoảng thực chơi đúng vai dài hơn 0 đều được tính. Chưa dùng đội hình hay thị trường thật.

```sh
cargo test --offline -p goat-core -p goat-match -p goat-tui
cargo test --offline -p goat-match --lib ac10_2_9 -- --nocapture
```

Lệnh đầu đạt 213 bài kiểm tra. Lệnh thứ hai in đối chứng đường chạy, độ cao hàng thủ, sức ép, lối chơi, tỷ số và quân số.
