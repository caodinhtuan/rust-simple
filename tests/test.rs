//! INTEGRATION TEST: dùng public API hoặc executable thật, giống cách caller bên ngoài sử dụng app.
//! Chạy cargo test --test test.
//! Mẫu đọc: Arrange chuẩn bị input → Act gọi code → Assert xác nhận kết quả.
//! assert_eq!(actual, expected) so sánh hai phía; unwrap_err yêu cầu hàm thật sự trả Err.

use rust_simple::Rectangle;

#[test]
/// Hình lớn chứa được hình nhỏ khi cả width lẫn height đều lớn hơn.
fn larger_can_hold_smaller() {
    let larger = Rectangle { width: 8, height: 7 };

    let smaller = Rectangle { width: 5, height: 1 };

    assert!(larger.can_hold(&smaller));
}

#[test]
/// Đảo hai hình không được vô tình vẫn trả true.
fn smaller_cannot_hold_larger() {
    let larger = Rectangle { width: 8, height: 7 };

    let smaller = Rectangle { width: 5, height: 1 };

    assert!(!smaller.can_hold(&larger));
}

#[test]
/// Phép nhân nâng lên u64 trước khi tính, không overflow ở kích thước u32 lớn nhất.
fn rectangle_area_handles_full_u32_dimensions() {
    let rectangle = Rectangle { width: u32::MAX, height: u32::MAX };
    assert_eq!(rectangle.area(), u64::from(u32::MAX).pow(2));
}

#[test]
/// Hai kích thước bằng nhau không thỏa điều kiện chứa nghiêm ngặt.
fn equal_dimensions_do_not_fit() {
    let rectangle = Rectangle { width: 8, height: 7 };
    assert!(!rectangle.can_hold(&rectangle));
}
