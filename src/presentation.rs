//! THỬ: cargo run -- learn 4 hoặc cargo run -- demo.
//! `write!`/`writeln!` là macro format ra writer; `format!` trả String mới.

//! Header dùng chung cho chapter và demo, giữ khung Unicode và ANSI style ban đầu.

use std::io::{self, Write};

/// Một bảng màu cho toàn app, tránh khai báo lặp lại ở header, lesson và game.
/// ANSI escape codes là text điều khiển màu cho terminal, không phải màu trong dữ liệu model.
pub mod colors {
    // \x1b là ESC; [0m reset style, [1m bold, các mã 3xm đổi foreground color.
    pub const RESET: &str = "\x1b[0m";
    pub const BOLD: &str = "\x1b[1m";
    pub const CYAN: &str = "\x1b[36m";
    pub const GREEN: &str = "\x1b[32m";
    pub const YELLOW: &str = "\x1b[33m";
    pub const MAGENTA: &str = "\x1b[35m";
    pub const BLUE: &str = "\x1b[34m";
    pub const DIM: &str = "\x1b[2m";
}

use colors::{MAGENTA, RESET};

const COLORS: [&str; 4] =
    [colors::CYAN, colors::GREEN, colors::YELLOW, colors::BLUE];

/// Render tiêu đề có số thứ tự, dùng cùng format cho LESSON và CHAPTER.
/// Write + ?Sized nhận cả writer cụ thể và dyn Write; không buộc cấp phát Box.
pub fn write_section_header(
    output: &mut (impl Write + ?Sized),
    label: &str,
    number: usize,
    title: &str,
) -> io::Result<()> {
    // saturating_sub tránh underflow nếu number=0; modulo xoay vòng trong 4 màu.
    let color = COLORS[number.saturating_sub(1) % COLORS.len()];
    // :02 là số tối thiểu 2 chữ số, thêm 0 bên trái: 4 thành 04.
    let header = format!("🔥 {label} [{number:02}]: {title}");
    writeln!(output)?;
    writeln!(
        output,
        "{color}╔═══════════════════════════════════════════════════════════════════════╗{RESET}"
    )?;
    // :<68 căn trái với chiều rộng tối thiểu 68 ký tự theo formatter, không cắt title dài.
    writeln!(output, "{color}║ {header:<68} ║{RESET}")?;
    writeln!(
        output,
        "{color}╚═══════════════════════════════════════════════════════════════════════╝{RESET}"
    )
}

/// Banner ứng dụng giữ nguyên title, author và màu Magenta của demo.rs ban đầu.
/// Duyệt từng literal, bọc Magenta/Reset và ghi ra writer được mượn.
pub fn write_banner(output: &mut (impl Write + ?Sized)) -> io::Result<()> {
    writeln!(output)?;
    // Array cố định sống trong scope; không cần Vec để thêm/bớt dòng banner.
    for line in [
        "╔═══════════════════════════════════════════════════════════════════════╗",
        "║                     RUST LEARNING PLAYGROUND & LAB                    ║",
        "║-----------------------------------------------------------------------║",
        "║        Author: Cao Đình Tuấn  |  Engineered for Newbie Developers     ║",
        "╚═══════════════════════════════════════════════════════════════════════╝",
    ] {
        writeln!(output, "{MAGENTA}{line}{RESET}")?;
    }
    Ok(())
}
