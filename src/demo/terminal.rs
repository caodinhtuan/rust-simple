//! THỬ: cargo run -- demo; header sẽ tăng 01 → 17 trong cùng một lần chạy.
//! `Terminal<Writer>` là generic struct: stdout và Vec<u8> dùng cùng implementation.

//! State của demo cũ: counter bài học và writer; header/màu nằm ở presentation.
//! Generic Write cho phép dùng stdout, Vec<u8> hoặc mock writer.

use rust_simple::presentation::write_section_header;
use std::io::{self, Write};

pub(super) struct Terminal<Writer> {
    // Terminal sở hữu Writer; Writer có thể chính là &mut writer do caller cho mượn.
    pub output: Writer,
    // Counter private; chỉ section cập nhật sau khi ghi header/source thành công.
    next_section: usize,
}

impl<Writer: Write> Terminal<Writer> {
    // pub(super) chỉ mở trong module cha demo, không thành public API của library.
    pub(super) fn new(output: Writer) -> Self {
        Self { output, next_section: 1 }
    }
    // Thuộc tính này chuyển vị trí caller vào hàm để Source trỏ tới bài học, không trỏ formatter.
    #[track_caller]
    pub(super) fn section(&mut self, title: &str) -> io::Result<()> {
        // Chapter và demo dùng chung formatter; counter vẫn thuộc Terminal này.
        write_section_header(
            &mut self.output,
            "LESSON",
            self.next_section,
            title,
        )?;
        // track_caller lấy đúng file/dòng của bài gọi section, không phải terminal.rs.
        let source = std::panic::Location::caller();
        writeln!(
            self.output,
            "  📄 Source: {}:{}",
            source.file(),
            source.line()
        )?;
        // += cập nhật tại chỗ; mỗi instance có counter riêng, không chia global state.
        self.next_section += 1;
        Ok(())
    }
}
