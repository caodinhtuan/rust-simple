//! THỬ: cargo bench --bench performance (Cargo tự dùng optimized bench profile).
//! Đây là đo thời gian, không phải assertion pass/fail hay số request/giây qua network.

//! Benchmark nhỏ, không thêm dependency. Chạy bằng cargo bench --bench performance.
//! Median của 7 lượt giảm ảnh hưởng của nhiễu; đây không phải tải HTTP qua network.

use rust_simple::{search, server};
use std::fs;
use std::hint::black_box;
use std::io::{self, Cursor};
use std::time::{Duration, Instant};

// Nhận closure FnMut để workload được phép sửa writer/buffer qua từng lần đo.
fn measure(name: &str, iterations: u32, mut operation: impl FnMut()) {
    // Warm-up không tính vào kết quả; _ nghĩa là không cần dùng index.
    for _ in 0..5 {
        operation();
    }
    // Reserve đúng 7 chỗ để chính việc gom mẫu không realloc trong vòng đo.
    let mut samples = Vec::with_capacity(7);
    for _ in 0..7 {
        // Instant là đồng hồ monotonic, phù hợp đo khoảng thời gian.
        let start = Instant::now();
        for _ in 0..iterations {
            operation();
        }
        // Chia tổng thời gian cho số lần lặp để có thời gian trung bình một operation của mẫu.
        samples.push(start.elapsed() / iterations);
    }
    // Sau sort, phần tử ở giữa 7 mẫu là median, bớt nhạy với một lần máy bị nhiễu.
    samples.sort_unstable();
    let median: Duration = samples[samples.len() / 2];
    println!(
        "{name}: {:.2} us/iteration",
        median.as_secs_f64() * 1_000_000.0
    );
}

// harness=false trong Cargo.toml cho phép benchmark có main riêng, không cần nightly #[bench].
fn main() -> io::Result<()> {
    // repeat tạo fixture trước khi đo, không đưa thời gian sinh input vào workload search.
    let ascii =
        "Rust is FAST and safe; compiler performance matters.\n".repeat(8192);
    let unicode = "Xin CHÀO Rust; ΟΣ; tiếng Việt và Unicode.\n".repeat(8192);

    measure("search_sensitive", 30, || {
        // black_box khiến compiler khó bỏ phép tính vì kết quả không được dùng vào logic chương trình.
        black_box(search::search(black_box("Rust"), black_box(&ascii)));
    });
    measure("search_ascii_ignore_case", 30, || {
        black_box(search::search_case_insensitive(
            black_box("rUsT"),
            black_box(&ascii),
        ));
    });
    measure("search_unicode_ignore_case", 10, || {
        black_box(search::search_case_insensitive(
            black_box("CHÀO"),
            black_box(&unicode),
        ));
    });

    let request = b"GET / HTTP/1.1\r\nHost: localhost\r\nAccept: */*\r\n\r\n";
    measure("http_handler", 20_000, || {
        // Writer của benchmark là Vec, không có socket/network; vẫn tính chi phí tạo/drop output Vec.
        let mut output = Vec::with_capacity(256);
        server::handle_request(
            &mut Cursor::new(black_box(request)),
            &mut output,
        )
        .unwrap();
        black_box(output);
    });

    // PID tách fixture theo process; chỉ xóa file do benchmark này tạo sau khi đo xong.
    let file_path = std::env::temp_dir()
        .join(format!("rust-simple-bench-{}.txt", std::process::id()));
    fs::write(&file_path, &ascii)?;
    measure("search_file_ignore_case", 20, || {
        search::run(black_box("rUsT"), &file_path, true, &mut io::sink())
            .unwrap();
    });
    fs::remove_file(file_path)?;
    Ok(())
}
