//! INTEGRATION TEST: dùng public API hoặc executable thật, giống cách caller bên ngoài sử dụng app.
//! Chạy cargo test --test book_app.
//! Mẫu đọc: Arrange chuẩn bị input → Act gọi code → Assert xác nhận kết quả.
//! assert_eq!(actual, expected) so sánh hai phía; unwrap_err yêu cầu hàm thật sự trả Err.

use rust_simple::book;
use rust_simple::search::{search, search_case_insensitive};
use rust_simple::server::{ThreadPool, handle_request};
use rust_simple::{Inventory, ShirtColor};
use std::io::{self, Cursor};
use std::num::NonZeroUsize;
use std::process::{Command, Stdio};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

#[test]
/// Toàn bộ registry chạy hữu hạn, có header/source thật và output thread/async đúng.
fn every_chapter_runs_without_input_or_network() {
    // Vec<u8> thu output thật để test kiểm tra nội dung thay vì in ra terminal.
    let mut output = Vec::new();
    book::run_all(&mut output).unwrap();
    // Output là bytes; decode UTF-8 để dùng contains/matches so sánh text.
    let output = String::from_utf8(output).unwrap();
    assert_eq!(book::CHAPTERS.len(), 24);
    for chapter in book::CHAPTERS {
        assert!(output.contains(&format!(
            "📄 Source: {} ({})",
            chapter.source_file, chapter.source_function
        )));
        assert!(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join(chapter.source_file)
                .is_file()
        );
        assert!(output.contains(&format!(
            "🔥 CHAPTER [{:02}]: {}",
            chapter.number, chapter.title
        )));
    }
    assert!(
        output.contains("Thread messages: [1, 4, 9, 16]; shared total: 10")
    );
    assert!(output.contains("Awaited task and async channel: [2, 4, 6]"));
    assert!(output.contains("HTTP/1.1 200 OK"));
}

#[test]
/// Số chương không tồn tại và writer lỗi đều phải trả Err.
fn book_rejects_unknown_chapters_and_propagates_write_errors() {
    assert!(book::run_chapter(0, &mut Vec::new()).is_err());
    let error = book::run_chapter(1, &mut &mut [][..]).unwrap_err();
    assert_eq!(
        error.downcast_ref::<io::Error>().unwrap().kind(),
        io::ErrorKind::WriteZero
    );
}

#[test]
/// Giveaway thật sự trừ kho, fallback khi màu hết và None khi kho trống.
fn inventory_reduces_stock_and_falls_back_when_preference_is_unavailable() {
    let mut inventory =
        Inventory::new([ShirtColor::Red, ShirtColor::Blue, ShirtColor::Blue]);
    assert_eq!(
        inventory.giveaway(Some(ShirtColor::Red)),
        Some(ShirtColor::Red)
    );
    assert_eq!(inventory.stock(ShirtColor::Red), 0);
    assert_eq!(
        inventory.giveaway(Some(ShirtColor::Red)),
        Some(ShirtColor::Blue)
    );
    assert_eq!(inventory.giveaway(None), Some(ShirtColor::Blue));
    assert!(inventory.is_empty());
    assert_eq!(inventory.most_stocked(), None);
    assert_eq!(inventory.giveaway(Some(ShirtColor::Red)), None);
}

#[test]
/// Giữ quy tắc hòa chọn Blue, không phát áo từ stock rỗng.
fn inventory_ties_prefer_blue_and_empty_stock_is_unavailable() {
    let inventory = Inventory::new([ShirtColor::Red, ShirtColor::Blue]);
    assert_eq!(inventory.most_stocked(), Some(ShirtColor::Blue));
    assert_eq!(Inventory::default().most_stocked(), None);
}

#[test]
/// Tìm kiếm đúng với hoa/thường, Unicode, không match và content rỗng.
fn search_handles_case_unicode_and_borrowed_lines() {
    let content = "Rust:\nsafe and productive.\nTrust me.\nCHÀO Rust\n";
    assert_eq!(search("Rust", content), vec!["Rust:", "CHÀO Rust"]);
    assert_eq!(
        search_case_insensitive("rUsT", content),
        vec!["Rust:", "Trust me.", "CHÀO Rust"]
    );
    assert_eq!(search_case_insensitive("chào", content), vec!["CHÀO Rust"]);
    assert!(search("absent", content).is_empty());
    assert!(search("", "").is_empty());
}

#[test]
/// Job panic không làm mất worker; Drop vẫn hoàn tất các job đã nhận.
fn thread_pool_drains_jobs_on_drop_and_survives_job_panics() {
    // AtomicUsize cho nhiều thread tăng số an toàn; Arc giữ counter sống tới khi mọi job xong.
    let completed = Arc::new(AtomicUsize::new(0));
    {
        let pool = ThreadPool::new(NonZeroUsize::new(1).unwrap()).unwrap();
        // Panic này có chủ đích để test recovery; panic hook có thể in text nhưng test vẫn pass.
        pool.execute(|| panic!("intentional job failure")).unwrap();
        for _ in 0..10 {
            let completed = Arc::clone(&completed);
            pool.execute(move || {
                completed.fetch_add(1, Ordering::Relaxed);
            })
            .unwrap();
        }
    }
    // Pool đã drop/join nên không còn job chạy; Relaxed đủ cho counter thống kê này.
    assert_eq!(completed.load(Ordering::Relaxed), 10);
    assert!(ThreadPool::new(NonZeroUsize::new(65).unwrap()).is_err());
}

#[test]
/// Kiểm tra 200/404/405, query path và độ dài body đúng theo byte.
fn http_handler_routes_requests_and_writes_correct_content_lengths() {
    for (request, expected) in [
        ("GET / HTTP/1.1\r\nHost: localhost\r\n\r\n", "200 OK"),
        ("GET /?sample=1 HTTP/1.1\r\n\r\n", "200 OK"),
        ("GET /missing HTTP/1.1\r\n\r\n", "404 Not Found"),
        ("POST / HTTP/1.1\r\n\r\n", "405 Method Not Allowed"),
    ] {
        let mut output = Vec::new();
        handle_request(&mut Cursor::new(request), &mut output).unwrap();
        let output = String::from_utf8(output).unwrap();
        assert!(output.starts_with(&format!("HTTP/1.1 {expected}")));
        let (headers, body) = output.split_once("\r\n\r\n").unwrap();
        assert!(headers.contains(&format!("Content-Length: {}", body.len())));
        assert!(headers.contains("Connection: close"));
    }
}

#[test]
/// Không chấp nhận version sai, header chưa đủ hoặc vượt giới hạn.
fn http_handler_rejects_invalid_incomplete_and_oversized_requests() {
    for request in [
        String::from("GET / HTTP/2\r\n\r\n"),
        String::from("GET / HTTP/1.1\r\n"),
        format!("GET / HTTP/1.1\r\nX-Long: {}\r\n\r\n", "x".repeat(8192)),
    ] {
        assert!(
            handle_request(&mut Cursor::new(request), &mut Vec::new()).is_err()
        );
    }
}

#[test]
/// Chạy executable thật để kiểm tra default, stderr và exit code lỗi.
fn cli_defaults_to_list_and_reports_argument_errors_on_stderr() {
    // env! do Cargo điền đường dẫn binary lúc compile test; khác std::env::var đọc lúc runtime.
    let output = Command::new(env!("CARGO_BIN_EXE_rust-simple"))
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(
        String::from_utf8(output.stdout)
            .unwrap()
            .contains("22  Combining Smart Pointers")
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rust-simple"))
        .args(["learn", "25"])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(output.stdout.is_empty());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("chapter must be 1..=24")
    );
}

#[test]
/// Demo đủ 17 bài, Source/header đúng, game đóng khi stdin null.
fn original_demo_exits_cleanly_on_closed_input() {
    let output = Command::new(env!("CARGO_BIN_EXE_rust-simple"))
        .args([
            "demo",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/hello.txt"),
        ])
        // stdin null tạo EOF ngay; demo không chờ người dùng trong CI/test.
        .stdin(Stdio::null())
        .output()
        .unwrap();
    assert!(output.status.success());
    let output = String::from_utf8(output.stdout).unwrap();
    assert!(output.contains("Game ended: input closed."));
    assert!(output.contains("LESSON [16]"));
    assert!(output.contains("LESSON [17]: MINI GAME"));
    assert_eq!(output.matches("📄 Source:").count(), 17);
    assert!(output.contains("📄 Source: src/demo/lessons.rs:"));
    assert!(
        output.contains("📄 Game logic: src/demo/game.rs (run_guessing_game)")
    );
}

#[test]
/// Safe wrapper giữ đúng vùng khi split ở giữa/biên, slice rỗng và zero-sized type.
fn unsafe_slice_wrapper_handles_boundaries_and_zero_sized_types() {
    let mut values = [1, 2, 3, 4];
    let (left, right) = book::split_at_mut(&mut values, 2);
    left[0] = 10;
    right[0] = 30;
    assert_eq!(values, [10, 2, 30, 4]);
    let (left, right) = book::split_at_mut(&mut values, 0);
    assert!(left.is_empty());
    assert_eq!(right.len(), 4);
    let (left, right) = book::split_at_mut(&mut values, 4);
    assert_eq!(left.len(), 4);
    assert!(right.is_empty());
    let mut empty: [u8; 0] = [];
    let (left, right) = book::split_at_mut(&mut empty, 0);
    assert!(left.is_empty() && right.is_empty());
    let mut zero_sized = [(); 4];
    let (left, right) = book::split_at_mut(&mut zero_sized, 2);
    assert_eq!((left.len(), right.len()), (2, 2));
}

#[test]
// Test chỉ pass nếu panic có thông báo được chỉ định, trước unsafe pointer arithmetic.
#[should_panic(expected = "split index exceeds slice length")]
/// Out-of-bounds phải panic trước khi chạm tới block unsafe.
fn unsafe_slice_wrapper_checks_bounds_before_pointer_arithmetic() {
    book::split_at_mut(&mut [1, 2], 3);
}

#[test]
/// CLI thật áp dụng flag/env và báo đường dẫn khi file không tồn tại.
fn cli_search_supports_flags_environment_and_file_errors() {
    let file_path =
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/search.txt");
    let output = Command::new(env!("CARGO_BIN_EXE_rust-simple"))
        .args(["search", "rust", file_path, "--ignore-case"])
        // Chỉ đổi environment của process con; không sửa env dùng chung của toàn test suite.
        .env_remove("IGNORE_CASE")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Rust is safe.\nTrust the compiler.\n"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rust-simple"))
        .args(["search", "rust", file_path])
        .env("IGNORE_CASE", "1")
        .output()
        .unwrap();
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "Rust is safe.\nTrust the compiler.\n"
    );
    let output = Command::new(env!("CARGO_BIN_EXE_rust-simple"))
        .args([
            "search",
            "rust",
            concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/missing.txt"),
        ])
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(
        String::from_utf8(output.stderr)
            .unwrap()
            .contains("missing.txt")
    );
}
