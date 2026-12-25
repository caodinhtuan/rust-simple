//! LUỒNG: run mở file → search_reader đọc dòng → matcher so sánh → ghi ngay match.
//! &str mượn text; String sở hữu buffer. Không trả reference tới buffer sẽ bị clear.

//! Minigrep chương 12/13: tách search thuần khỏi đọc file và ghi kết quả.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;

/// Kết quả mượn dòng từ content, không phụ thuộc lifetime của query và không clone dòng.
/// 'content nối lifetime dòng kết quả với content, không nối với query.
pub fn search<'content>(
    query: &str,
    content: &'content str,
) -> Vec<&'content str> {
    content
        // lines là iterator lười; filter giữ dòng khớp; collect gom reference vào Vec.
        .lines()
        .filter(|line| line.contains(query))
        .collect()
}

/// Kết quả vẫn mượn dòng gốc; buffer lowercase chỉ dùng để kiểm tra.
pub fn search_case_insensitive<'content>(
    query: &str,
    content: &'content str,
) -> Vec<&'content str> {
    // Lowercase query một lần; đây không phải Unicode case folding đầy đủ.
    let query = query.to_lowercase();
    let mut lowercase_line = String::new();
    content
        .lines()
        .filter(|line| contains_ignore_case(line, &query, &mut lowercase_line))
        .collect()
}

// Query đã lowercase một lần; scratch dùng lại allocation cho từng dòng ASCII.
fn contains_ignore_case(
    line: &str,
    lowercase_query: &str,
    scratch: &mut String,
) -> bool {
    // Mọi chuỗi đều chứa chuỗi rỗng; không cần lowercase dòng.
    if lowercase_query.is_empty() {
        return true;
    }
    if !line.is_ascii() {
        // Giữ str::to_lowercase để xử lý đúng Unicode theo ngữ cảnh, ví dụ Greek sigma.
        return line.to_lowercase().contains(lowercase_query);
    }

    // Dòng ASCII dùng lại allocation thay vì tạo String mới cho từng dòng.
    // clear xóa dữ liệu nhưng giữ capacity; push_str dùng lại allocation còn đủ.
    scratch.clear();
    scratch.push_str(line);
    // Đổi ASCII tại chỗ, không tạo String mới; Unicode đã đi nhánh riêng.
    scratch.make_ascii_lowercase();
    scratch.contains(lowercase_query)
}

/// Tìm và xuất ngay từng dòng, bộ nhớ phụ thuộc dòng dài nhất thay vì kích thước file.
/// BufRead có thể là file/Cursor; Write có thể là stdout/Vec. ? truyền lỗi I/O.
pub fn search_reader(
    input: &mut impl BufRead,
    query: &str,
    ignore_case: bool,
    output: &mut impl Write,
) -> io::Result<()> {
    // String::new chưa cấp phát heap; chỉ chuẩn bị lowercase query khi ignore_case bật.
    let lowercase_query =
        if ignore_case { query.to_lowercase() } else { String::new() };
    let mut input_line = String::new();
    let mut lowercase_line = String::new();

    loop {
        input_line.clear();
        // 0 = EOF; Err là lỗi I/O/UTF-8. ? chỉ thoát với lỗi, không coi EOF là lỗi.
        if input.read_line(&mut input_line)? == 0 {
            return Ok(());
        }
        // Cùng semantics với str::lines: bỏ LF/CRLF, giữ CR nếu đứng riêng ở cuối file.
        // strip_suffix trả Option<&str>; or_else thử LF khi không có CRLF, không clone text.
        let line = input_line
            .strip_suffix("\r\n")
            .or_else(|| input_line.strip_suffix('\n'))
            .unwrap_or(&input_line);
        let matches = if ignore_case {
            contains_ignore_case(line, &lowercase_query, &mut lowercase_line)
        } else {
            line.contains(query)
        };
        // Ghi ngay kết quả để không cần Vec giữ mọi match; write error được truyền bằng ?.
        if matches {
            writeln!(output, "{line}")?;
        }
    }
}

/// Tầng file I/O: mở file, dùng BufReader, thêm đường dẫn vào lỗi để debug.
pub fn run(
    query: &str,
    file_path: &Path,
    ignore_case: bool,
    output: &mut impl Write,
) -> io::Result<()> {
    // Giữ error kind gốc và thêm đường dẫn để thông báo lỗi có ngữ cảnh.
    let file = File::open(file_path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("{}: {error}", file_path.display()),
        )
    })?;
    search_reader(&mut BufReader::new(file), query, ignore_case, output)
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("{}: {error}", file_path.display()),
            )
        })
}
