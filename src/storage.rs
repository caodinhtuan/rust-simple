//! THỬ: cargo run -- demo tests/fixtures/hello.txt; cargo test file_demo.
//! `&Path` chỉ mượn đường dẫn; `io::Result<String>` sở hữu text đọc được hoặc chứa lỗi.

//! File I/O: chỉ tạo khi NotFound, bảo toàn nội dung và truyền lỗi qua Result.

use std::fs::{self, OpenOptions};
use std::io::{self, ErrorKind, Read};
use std::path::Path;

/// Đọc UTF-8; không coi PermissionDenied hay InvalidData là file thiếu.
pub fn read_or_create_file(file_path: &Path) -> io::Result<String> {
    // Đường đi thường gặp kết thúc ngay; chỉ trường hợp thiếu file chạy phần bên dưới.
    // read_to_string mở/đọc/đóng file qua RAII; dữ liệu không phải UTF-8 trả Err.
    match fs::read_to_string(file_path) {
        // Move String vào Ok cho caller sở hữu; file handle tự đóng khi ra khỏi scope.
        Ok(content) => return Ok(content),
        // Match guard chỉ cho lỗi thiếu file đi tiếp; không nuốt PermissionDenied/InvalidData.
        Err(error) if error.kind() == ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }

    if let Some(parent) = file_path
        .parent()
        // File ở working directory có parent rỗng; không cố create_dir_all("").
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        // Tạo cả chuỗi thư mục thiếu; đã có thư mục thì vẫn Ok.
        fs::create_dir_all(parent)?;
    }

    // Không truncate: process khác có thể đã tạo file giữa lần read và open.
    // Builder chain chỉ cấu hình; .open(...) mới thật sự mở file.
    let mut file = OpenOptions::new()
        // Cần đọc nội dung và quyền write để tạo mới; create(true) không tự truncate.
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(file_path)?;
    let mut content = String::new();
    // Mượn mutable String để nối bytes UTF-8; giữ nội dung file nếu có process tạo trước.
    file.read_to_string(&mut content)?;
    Ok(content)
}
