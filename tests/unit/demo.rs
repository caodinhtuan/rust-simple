//! UNIT TEST: file được gắn vào module src bằng #[path], nên super là module đang được test.
//! Chạy cargo test --bin rust-simple; unwrap chỉ dùng trong test để fail nhanh nếu setup sai.
//! Mẫu đọc: Arrange chuẩn bị input → Act gọi code → Assert xác nhận kết quả.
//! assert_eq!(actual, expected) so sánh hai phía; unwrap_err yêu cầu hàm thật sự trả Err.

// Mượn tên private từ module cha; không có nghĩa các tên này là public API.
use super::*;
use rust_simple::collections::largest;
use rust_simple::storage::read_or_create_file;
use std::fs;

#[test]
/// Tạo đúng file thiếu rồi giữ nguyên nội dung ở lần đọc tiếp.
fn file_demo_creates_the_requested_path_and_preserves_content() {
    let directory = std::env::temp_dir().join(format!(
        "rust-simple-file-test-{}-{}",
        std::process::id(),
        rand::rng().random::<u64>()
    ));
    let file_path = directory.join("fixtures/hello.txt");
    assert_eq!(read_or_create_file(&file_path).unwrap(), "");
    assert!(file_path.is_file());
    fs::write(&file_path, "existing content").unwrap();
    assert_eq!(read_or_create_file(&file_path).unwrap(), "existing content");
    assert_eq!(fs::read_to_string(&file_path).unwrap(), "existing content");
    fs::remove_dir_all(directory).unwrap();
}

#[test]
/// Generic helper xử lý rỗng, một phần tử, maximum trùng và char.
fn largest_handles_empty_singleton_and_tied_values() {
    assert_eq!(largest::<i32>(&[]), None);
    assert_eq!(largest(&[42]), Some(&42));
    assert_eq!(largest(&[3, 9, 9, 1]), Some(&9));
    assert_eq!(largest(&['y', 'm', 'a', 'q']), Some(&'y'));
}
