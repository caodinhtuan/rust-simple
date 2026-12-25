//! CÁCH HỌC: chạy learn NUMBER, đọc hàm tương ứng và đối chiếu output từng bước.
//! Signature chung: output là &mut dyn Write; SampleResult cho phép ? truyền lỗi ghi.

//! Chương 1–13: mỗi hàm tập trung một khái niệm, dùng output được inject.
//! Dữ liệu cố định giúp đối chiếu output/code mà không cần DB/network.

use super::SampleResult;
use crate::{Inventory, NewsArticle, Rectangle, ShirtColor, Summary};
use std::collections::HashMap;
use std::io::Write;

/// Chương 1: `cargo run -- learn 1`; writeln! ghi một dòng rồi Ok(()) báo xong.
pub(super) fn getting_started(output: &mut dyn Write) -> SampleResult {
    writeln!(
        output,
        "Hello, Rust! Run with cargo run; validate with cargo test."
    )?;
    Ok(())
}

/// Chương 2: `learn 2` dùng secret cố định để học cmp; `guess` mới là game ngẫu nhiên.
pub(super) fn guessing_game(output: &mut dyn Write) -> SampleResult {
    let secret = 42;
    // Array đưa ba lần thử; cmp trả enum Ordering::Less/Greater/Equal, không trả bool.
    for guess in [10, 90, 42] {
        writeln!(output, "Guess {guess}: {:?}", guess.cmp(&secret))?;
    }
    writeln!(output, "For interactive input: cargo run -- guess")?;
    Ok(())
}

/// Chương 3: `learn 3` minh họa mut, vòng for, shadowing, if expression và tuple.
pub(super) fn concepts(output: &mut dyn Write) -> SampleResult {
    let mut count = 0;
    // ..= gồm cả số 5: count sau vòng for là 1+2+3+4+5 = 15.
    for number in 1..=5 {
        count += number;
    }
    // let khai báo biến mới che biến cũ; không phải gán lại count, kết quả 30.
    let count = count * 2;
    // if trả giá trị cho biến; hai nhánh phải cùng kiểu, ở đây đều &str.
    let category = if count > 20 { "large" } else { "small" };
    // Tuple giữ các kiểu khác nhau theo vị trí, khác array phải cùng kiểu.
    let pair: (i32, bool) = (count, true);
    writeln!(
        output,
        "Shadowed sum: {count}; category: {category}; tuple: {pair:?}"
    )?;
    Ok(())
}

/// Trả slice mượn từ text; split_whitespace không cắt giữa ký tự UTF-8.
///
/// ```
/// assert_eq!(rust_simple::book::first_word("xin chào Rust"), "xin");
/// ```
pub fn first_word(text: &str) -> &str {
    text.split_whitespace().next().unwrap_or_default()
}

/// Chương 4: `learn 4`; phân biệt move quyền sở hữu, borrow dữ liệu và clone có sao chép.
pub(super) fn ownership(output: &mut dyn Write) -> SampleResult {
    let original = String::from("Rust ownership");
    // MOVE quyền sở hữu String: original không còn dùng được sau dòng này.
    let mut moved = original;
    // Có mut nên thêm text được; không thể dùng original sau khi nó đã move vào moved.
    moved.push_str(" and borrowing");
    // Borrow không chuyển ownership; borrow kết thúc sau lần dùng cuối (NLL).
    let borrowed: &str = &moved;
    writeln!(
        output,
        "Borrowed: {borrowed}; slice: {}",
        first_word(borrowed)
    )?;
    // Clone tạo String/heap độc lập; cả moved và copied vẫn dùng được sau dòng này.
    let copied = moved.clone();
    writeln!(
        output,
        "Explicit clone: {copied}; original remains: {moved}"
    )?;
    Ok(())
}

/// Chương 5: `learn 5`; Rectangle::new là associated function, area/can_hold là method.
pub(super) fn structs(output: &mut dyn Write) -> SampleResult {
    let rectangle = Rectangle::new(30, 50);
    writeln!(
        output,
        "{rectangle:?}; area: {}; fits 10x20: {}",
        rectangle.area(),
        rectangle.can_hold(&Rectangle::new(10, 20))
    )?;
    Ok(())
}

/// Chương 6: `learn 6`; xử lý Option theo Some có guard, Some thường và None.
pub(super) fn enums(output: &mut dyn Write) -> SampleResult {
    let values = [Some(3), None, Some(8)];
    for value in values {
        match value {
            // Guard là điều kiện bổ sung; nhánh đúng đầu tiên được chọn, không fall through.
            Some(number) if number > 5 => {
                writeln!(output, "Large value: {number}")?
            }
            Some(number) => writeln!(output, "Small value: {number}")?,
            None => writeln!(output, "Missing value")?,
        }
    }
    Ok(())
}

/// Chương 7: `learn 7`; crate:: bắt đầu từ library root, pub use cho đường dẫn import ngắn.
pub(super) fn modules(output: &mut dyn Write) -> SampleResult {
    let rectangle = crate::geometry::Rectangle::new(2, 3);
    writeln!(
        output,
        "Public module path: crate::geometry::Rectangle; re-export: crate::Rectangle; area: {}",
        rectangle.area()
    )?;
    Ok(())
}

/// Chương 8: `learn 8`; Vec tăng kích thước, String là UTF-8, HashMap nhóm key/value.
pub(super) fn collections(output: &mut dyn Write) -> SampleResult {
    let mut numbers = vec![1, 2, 3];
    // push cần &mut Vec; Vec có thể cấp phát lại nếu capacity cũ đã đầy.
    numbers.push(4);
    let text = String::from("xin chào Rust");
    let mut counts = HashMap::new();
    for word in "rust rust book".split_whitespace() {
        // entry lấy ô giá trị của key; or_insert tạo 0 nếu thiếu; * sửa số được &mut trỏ tới.
        *counts.entry(word).or_insert(0) += 1;
    }
    writeln!(
        output,
        "Vector: {numbers:?}; safe indexing: {:?}",
        // get ngoài biên trả None; dùng numbers[10] sẽ panic, nên ví dụ dùng get.
        numbers.get(10)
    )?;
    writeln!(
        output,
        "UTF-8: {text}; characters: {}; rust count: {}",
        // chars đếm Unicode scalar values, không phải bytes hay mọi ký tự hiển thị kết hợp.
        text.chars().count(),
        counts["rust"]
    )?;
    Ok(())
}

/// Chương 9: `learn 9`; match Ok/Err để lỗi parse là dữ liệu có thể xử lý.
pub(super) fn errors(output: &mut dyn Write) -> SampleResult {
    // Cùng một hàm parse có thể thành công hoặc lỗi tùy input; không unwrap input của user.
    for text in ["42", "invalid"] {
        match text.parse::<u32>() {
            Ok(number) => writeln!(output, "Parsed: {number}")?,
            Err(error) => writeln!(output, "Recoverable error: {error}")?,
        }
    }
    writeln!(
        output,
        "Real file errors propagate with Result and ? in storage and search."
    )?;
    Ok(())
}

/// Lifetime mô tả quan hệ borrow, không kéo dài thời gian sống của input.
/// So sánh độ dài theo byte của UTF-8.
///
/// ```
/// assert_eq!(rust_simple::book::longest("Rust", "ownership"), "ownership");
/// ```
///
/// Kết quả không thể sống lâu hơn input:
///
/// ```compile_fail
/// let result;
/// {
///     let temporary = String::from("ownership");
///     result = rust_simple::book::longest("Rust", &temporary);
/// }
/// println!("{result}");
/// ```
/// Hai input có thể sống khác nhau; compiler chọn lifetime chung phù hợp, không kéo dài input.
pub fn longest<'text>(left: &'text str, right: &'text str) -> &'text str {
    if left.len() >= right.len() { left } else { right }
}

/// Chương 10: `learn 10`; generic largest, trait Summary và lifetime longest là ba khái niệm riêng.
pub(super) fn generics(output: &mut dyn Write) -> SampleResult {
    let numbers = [34, 50, 25, 100];
    let article = NewsArticle::new(
        "Learning Rust",
        "Vietnam",
        "Tuan",
        "Traits and lifetimes",
    );
    writeln!(
        output,
        "Generic maximum: {:?}; trait: {}; lifetime-bound result: {}",
        crate::collections::largest(&numbers),
        article.summarize(),
        longest("short", "longer")
    )?;
    Ok(())
}

/// Chương 11: `learn 11` in ví dụ; chạy `cargo test` mới thực sự thực thi assertion.
pub(super) fn testing(output: &mut dyn Write) -> SampleResult {
    let rectangle = Rectangle::new(u32::MAX, u32::MAX);
    writeln!(
        output,
        "Overflow-safe area: {}; regression tests: cargo test",
        rectangle.area()
    )?;
    Ok(())
}

/// Chương 12: `learn 12` dùng text cố định; `search QUERY FILE` mới mở file thật.
pub(super) fn io_project(output: &mut dyn Write) -> SampleResult {
    let content = "Rust:\nsafe, fast, productive.\nTrust me.\n";
    writeln!(
        output,
        "Case-sensitive matches: {:?}",
        crate::search::search("Rust", content)
    )?;
    writeln!(
        output,
        "Case-insensitive matches: {:?}",
        crate::search::search_case_insensitive("rust", content)
    )?;
    writeln!(
        output,
        "Real files: cargo run -- search Rust tests/fixtures/hello.txt"
    )?;
    Ok(())
}

/// Chương 13: `learn 13`; pipeline iterator chỉ chạy khi collect/sum tiêu thụ nó.
pub(super) fn iterators(output: &mut dyn Write) -> SampleResult {
    let factor = 2;
    let numbers: Vec<_> = (1..=5)
        // Closure mượn factor từ môi trường; map biến 1..=5 thành 2,4,6,8,10.
        .map(|number| number * factor)
        // filter nhận reference tới item nên cần *; chỉ giữ 6,8,10.
        .filter(|number| *number > 4)
        .collect();
    // iter mượn numbers; sum tiêu thụ iterator chứ không lấy mất Vec gốc.
    let total: i32 = numbers.iter().sum();
    let mut inventory =
        Inventory::new([ShirtColor::Red, ShirtColor::Blue, ShirtColor::Blue]);
    writeln!(
        output,
        "Closure captures factor: {numbers:?}; iterator sum: {total}; giveaway: {:?}",
        inventory.giveaway(None)
    )?;
    Ok(())
}
