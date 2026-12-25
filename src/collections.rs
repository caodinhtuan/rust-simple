//! THỬ: cargo run -- learn 10; cargo test largest.
//! `T` là kiểu phần tử bất kỳ; `PartialOrd` yêu cầu có phép so sánh <, >, <=, >=.

//! Generic algorithm dùng borrowed slice: không clone phần tử, không cấp phát heap.

/// Trả reference đến maximum, giữ phần tử đầu nếu hòa.
/// Với PartialOrd (ví dụ float), phần tử không so sánh được như NaN không thay thế kết quả.
/// `&[T]` mượn slice; `Option<&T>` là None nếu rỗng, hoặc reference tới phần tử gốc.
pub fn largest<T: PartialOrd>(list: &[T]) -> Option<&T> {
    // iter mượn từng phần tử; không lấy ownership như into_iter trên Vec.
    let mut items = list.iter();
    // next trả None cho slice rỗng: không cần index [0] có thể panic.
    let mut largest = items.next()?;

    // Phần tử đầu đã lấy bằng next; vòng này chỉ còn n-1 phần tử.
    for item in items {
        // So sánh giá trị được reference trỏ tới; không cần clone T.
        if item > largest {
            largest = item;
        }
    }
    // Some đóng gói reference; dấu ; bị bỏ có chủ đích để trả kết quả.
    Some(largest)
}
