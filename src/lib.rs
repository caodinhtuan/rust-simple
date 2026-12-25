//! Library của app học Rust: model, thuật toán, file I/O, search và web server.
//! Hướng dẫn đọc từng ký hiệu và lần theo luồng code: `docs/rust-learning-guide.md`.
//!
//! # Vai trò của lib.rs
//!
//! Cargo tự nhận `src/lib.rs` là crate root của library, còn `src/main.rs` là
//! crate root của binary. Hai crate thuộc cùng package nhưng có vai trò khác nhau:
//! main đọc lệnh CLI và điều phối; library chứa chức năng có thể dùng lại.
//! File này không cần `fn main()` và không tự khởi chạy ứng dụng.
//!
//! Package tên `rust-simple` trong Cargo.toml, nhưng khi import trong Rust phải
//! viết `rust_simple`. Binary, integration tests và benchmark đều dùng library
//! qua tên này, chẳng hạn `use rust_simple::Rectangle;`.
//!
//! # Module và quyền truy cập
//!
//! `pub mod geometry;` khai báo module công khai và nối với code trong
//! `src/geometry.rs` (hoặc `src/geometry/mod.rs` nếu tổ chức dạng thư mục).
//! Các item bên trong vẫn cần `pub` nếu muốn được truy cập từ ngoài library.
//!
//! `mod examples;` giữ module private. Code bên ngoài không được đi qua đường dẫn
//! `rust_simple::examples`, nhưng library vẫn có thể re-export riêng các hàm public.
//!
//! # Re-export bằng pub use
//!
//! `pub use geometry::Rectangle;` cho phép dùng `rust_simple::Rectangle` thay cho
//! `rust_simple::geometry::Rectangle`. Cả hai đường dẫn đều chỉ tới cùng một kiểu:
//! re-export không sao chép hay di chuyển code khỏi file định nghĩa.
//!
//! ```
//! use rust_simple::Rectangle;
//!
//! let rectangle = Rectangle::new(10, 20);
//! assert_eq!(rectangle.area(), 200);
//! ```
//!
//! Các dòng `//!` này là tài liệu cho library, có thể xem bằng
//! `cargo doc --open --no-deps`. Comment `//` bên dưới giải thích từng nhóm khai báo.

// Module công khai: main.rs, integration tests và benchmark có thể gọi các API pub.
/// Registry và ví dụ cho 24 chương; đây là nơi CLI learn tìm số chương.
pub mod book;
/// Thuật toán generic largest trên borrowed slice, không clone phần tử.
pub mod collections;
// Module private: chỉ công khai hai factory cần dùng thông qua pub use phía dưới.
mod examples;
/// Model Rectangle: constructor, area và can_hold.
pub mod geometry;
/// Model tồn kho: bảo vệ counter private và phát áo có giảm stock.
pub mod inventory;
/// Format banner/header và bảng màu ANSI dùng chung.
pub mod presentation;
/// Tìm trên text trong RAM hoặc streaming file, hỗ trợ ignore-case.
pub mod search;
/// HTTP teaching server, bounded thread pool và shutdown/drain.
pub mod server;
/// Đọc/tạo file UTF-8, giữ lỗi thật và không truncate nội dung cũ.
pub mod storage;
/// Trait Summary cùng các kiểu implement nó để học polymorphism.
pub mod summary;

// Công khai riêng các hàm từ module private, giữ phần tổ chức nội bộ được ẩn đi.
pub use examples::{returns_summarizable, returns_summarizable_v2};
// Re-export model/trait thường dùng để caller có đường dẫn import ngắn, dễ nhớ.
pub use geometry::Rectangle;
pub use inventory::{Inventory, ShirtColor};
pub use summary::{NewsArticle, SocialPost, Summarizable, Summary};
