//! THỬ: cargo run -- learn 5; cargo test --test test.
//! `impl Rectangle` nhóm constructor và methods của kiểu, không tạo inheritance.

//! Struct, associated function, method và borrowing qua model Rectangle.

/// Model nhỏ có thể Copy; field public vì không có invariant kích thước bổ sung.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Rectangle {
    /// Chiều rộng không âm; pub cho phép đọc/gán trực tiếp vì model không cấm kích thước 0.
    pub width: u32,
    /// Chiều cao dùng cùng đơn vị với width; area trả tích theo đơn vị vuông.
    pub height: u32,
}

impl Rectangle {
    /// Associated function: gọi Rectangle::new mà chưa cần instance.
    // const fn có thể được đánh giá lúc compile nếu gọi trong const context; Self = Rectangle.
    pub const fn new(width: u32, height: u32) -> Self {
        // Field init shorthand: tương đương Self { width: width, height: height }.
        Self { width, height }
    }
    pub const fn area(&self) -> u64 {
        // Nâng từng toán hạng lên u64 TRƯỚC phép nhân để tránh overflow u32.
        // as chuyển số sang kiểu lớn hơn; không có dấu ; nên biểu thức này là return value.
        self.width as u64 * self.height as u64
    }
    /// Mượn hai hình chữ nhật; kích thước bằng nhau không được xem là chứa được.
    pub const fn can_hold(&self, other: &Self) -> bool {
        // && yêu cầu cả hai chiều đều lớn hơn, không xét xoay hình; &Self không move dữ liệu.
        self.width > other.width && self.height > other.height
    }
}
