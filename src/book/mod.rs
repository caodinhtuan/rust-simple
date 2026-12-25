//! ĐỌC: Chapter là dữ liệu một bài; CHAPTERS là danh sách; run_chapter/run_all là runner.
//! Thử `cargo run -- list`, rồi `cargo run -- learn 4` để nối registry với output thực tế.

//! Registry 24 chương: mỗi bài dùng chung một function-pointer signature.
//! `learn all` chạy hữu hạn, không mở port và không chờ stdin.

// Module con private: caller chạy qua runner, không gọi trực tiếp các sample nội bộ.
mod advanced;
mod basics;

// Riêng các helper cần dùng/test bên ngoài được re-export thành rust_simple::book::...
pub use advanced::split_at_mut;
pub use basics::{first_word, longest};

use std::error::Error;
use std::io::{self, Write};

// Lỗi chung tại tầng orchestration; search/storage vẫn trả io::Result cụ thể.
// type là bí danh, không tạo kiểu mới; Box chứa lỗi khác concrete type qua dyn Error.
// Send + Sync cho phép lỗi phù hợp khi đi qua các tầng có concurrency.
pub type SampleResult = Result<(), Box<dyn Error + Send + Sync>>;
// Function pointer: nhận mutable trait object writer, trả cùng SampleResult cho mọi bài.
type Sample = fn(&mut dyn Write) -> SampleResult;

pub struct Chapter {
    /// ID để chọn từ CLI, ví dụ learn 4.
    pub number: u8,
    /// Literal không đổi, tồn tại suốt process; không cấp phát String khi đọc registry.
    pub title: &'static str,
    /// Metadata đường dẫn để người học tìm code; không đọc/chạy file bằng đường dẫn này.
    pub source_file: &'static str,
    /// Tên hàm in ra cho người học; function pointer sample bên dưới mới thực sự được gọi.
    pub source_function: &'static str,
    // Private để caller chạy qua run, luôn có header và Source trước nội dung.
    sample: Sample,
}

impl Chapter {
    /// Mượn &self để có thể chạy bài nhiều lần; writer được truyền xuyên suốt các bước.
    pub fn run(&self, output: &mut dyn Write) -> SampleResult {
        crate::presentation::write_section_header(
            output,
            "CHAPTER",
            // Chuyển u8 sang usize một cách không mất dữ liệu để dùng formatter chung.
            usize::from(self.number),
            self.title,
        )?;
        writeln!(
            output,
            "  📄 Source: {} ({})",
            self.source_file, self.source_function
        )?;
        // Ngoặc phân biệt field chứa function pointer với method; không có ; để trả Result của bài.
        (self.sample)(output)
    }
}

/// Shared reference tới slice tĩnh; &[] giữ số lượng phần tử linh hoạt, không clone cả danh sách.
pub static CHAPTERS: &[Chapter] = &[
    // Mỗi record khai báo ID/title/source và địa chỉ hàm. Tên hàm không có () nên chưa chạy.
    Chapter {
        number: 1,
        title: "Getting Started",
        source_file: "src/book/basics.rs",
        source_function: "getting_started",
        sample: basics::getting_started,
    },
    Chapter {
        number: 2,
        title: "Programming a Guessing Game",
        source_file: "src/book/basics.rs",
        source_function: "guessing_game",
        sample: basics::guessing_game,
    },
    Chapter {
        number: 3,
        title: "Common Programming Concepts",
        source_file: "src/book/basics.rs",
        source_function: "concepts",
        sample: basics::concepts,
    },
    Chapter {
        number: 4,
        title: "Understanding Ownership",
        source_file: "src/book/basics.rs",
        source_function: "ownership",
        sample: basics::ownership,
    },
    Chapter {
        number: 5,
        title: "Using Structs",
        source_file: "src/book/basics.rs",
        source_function: "structs",
        sample: basics::structs,
    },
    Chapter {
        number: 6,
        title: "Enums and Pattern Matching",
        source_file: "src/book/basics.rs",
        source_function: "enums",
        sample: basics::enums,
    },
    Chapter {
        number: 7,
        title: "Packages, Crates, and Modules",
        source_file: "src/book/basics.rs",
        source_function: "modules",
        sample: basics::modules,
    },
    Chapter {
        number: 8,
        title: "Common Collections",
        source_file: "src/book/basics.rs",
        source_function: "collections",
        sample: basics::collections,
    },
    Chapter {
        number: 9,
        title: "Error Handling",
        source_file: "src/book/basics.rs",
        source_function: "errors",
        sample: basics::errors,
    },
    Chapter {
        number: 10,
        title: "Generic Types, Traits, and Lifetimes",
        source_file: "src/book/basics.rs",
        source_function: "generics",
        sample: basics::generics,
    },
    Chapter {
        number: 11,
        title: "Writing Automated Tests",
        source_file: "src/book/basics.rs",
        source_function: "testing",
        sample: basics::testing,
    },
    Chapter {
        number: 12,
        title: "An I/O Project",
        source_file: "src/book/basics.rs",
        source_function: "io_project",
        sample: basics::io_project,
    },
    Chapter {
        number: 13,
        title: "Iterators and Closures",
        source_file: "src/book/basics.rs",
        source_function: "iterators",
        sample: basics::iterators,
    },
    Chapter {
        number: 14,
        title: "Cargo and Crates.io",
        source_file: "src/book/advanced.rs",
        source_function: "cargo",
        sample: advanced::cargo,
    },
    Chapter {
        number: 15,
        title: "Smart Pointers",
        source_file: "src/book/advanced.rs",
        source_function: "smart_pointers",
        sample: advanced::smart_pointers,
    },
    Chapter {
        number: 16,
        title: "Fearless Concurrency",
        source_file: "src/book/advanced.rs",
        source_function: "concurrency",
        sample: advanced::concurrency,
    },
    Chapter {
        number: 17,
        title: "Asynchronous Programming",
        source_file: "src/book/advanced.rs",
        source_function: "asynchronous",
        sample: advanced::asynchronous,
    },
    Chapter {
        number: 18,
        title: "Object Oriented Programming",
        source_file: "src/book/advanced.rs",
        source_function: "objects",
        sample: advanced::objects,
    },
    Chapter {
        number: 19,
        title: "Patterns and Matching",
        source_file: "src/book/advanced.rs",
        source_function: "patterns",
        sample: advanced::patterns,
    },
    Chapter {
        number: 20,
        title: "Advanced Features",
        source_file: "src/book/advanced.rs",
        source_function: "advanced_features",
        sample: advanced::advanced_features,
    },
    Chapter {
        number: 21,
        title: "Multithreaded Web Server",
        source_file: "src/book/advanced.rs",
        source_function: "web_server",
        sample: advanced::web_server,
    },
    Chapter {
        number: 22,
        title: "Combining Smart Pointers",
        source_file: "src/book/advanced.rs",
        source_function: "combined_smart_pointers",
        sample: advanced::combined_smart_pointers,
    },
    Chapter {
        number: 23,
        title: "Formatting Numbers with a Helper",
        source_file: "src/book/advanced.rs",
        source_function: "number_formatting",
        sample: advanced::number_formatting,
    },
    Chapter {
        number: 24,
        title: "Traits for Payment Methods",
        source_file: "src/book/advanced.rs",
        source_function: "payment_traits",
        sample: advanced::payment_traits,
    },
];

/// Tìm theo ID; số không tồn tại trả InvalidInput thay vì index mảng có thể panic.
pub fn run_chapter(number: u8, output: &mut dyn Write) -> SampleResult {
    let chapter = CHAPTERS
        .iter()
        // find trả Option<&Chapter>, dừng ở match đầu tiên, không copy record.
        .find(|chapter| chapter.number == number)
        // Tạo lỗi chỉ khi find trả None; ? thoát hàm với lỗi đó.
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("unknown chapter {number}; choose 1..=24"),
            )
        })?;
    chapter.run(output)
}

/// Chạy tuần tự toàn bộ registry; bản thân lệnh này không chờ input hay mở server.
pub fn run_all(output: &mut dyn Write) -> SampleResult {
    crate::presentation::write_banner(output)?;
    // chapter là borrowed &Chapter; registry tĩnh vẫn còn nguyên cho các lần gọi sau.
    for chapter in CHAPTERS {
        chapter.run(output)?;
    }
    Ok(())
}
