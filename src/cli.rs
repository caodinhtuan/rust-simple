//! CÁCH ĐỌC: enum mô tả input hợp lệ → parse chọn lệnh → helper lấy tham số.
//! `Self` trong impl Command là Command; `pub(crate)` chỉ mở cho crate binary này.

//! Parser CLI thuần, không làm I/O. Enum Command bảo đảm mỗi lệnh có đủ tham số.
//! OsString giữ encoding đường dẫn; chỉ tên lệnh/query/địa chỉ mới cần UTF-8.

use std::ffi::OsString;
use std::io;
use std::num::NonZeroUsize;
use std::path::PathBuf;

// Literal &'static str được nhúng trong binary, không tạo String mới mỗi lần in.
// Raw string r#"..."# cho phép example có dấu nháy mà không cần escape bằng \".
pub(crate) const HELP: &str = r#"Rust Book learning app

Usage:
  rust-simple [list]
  rust-simple learn <1..24|all>
  rust-simple demo [FILE]
  rust-simple guess
  rust-simple search QUERY FILE [--ignore-case]
  rust-simple serve [ADDRESS] [--requests COUNT]
  rust-simple help
  rust-simple --help
  rust-simple -h

Examples (chạy từ thư mục project):
  cargo run -- help                         # Xem hướng dẫn này
  cargo run -- --help                       # Cùng help, dùng flag của app
  cargo run -- list                         # Liệt kê 24 chương
  cargo run -- learn 4                      # Ownership và borrowing
  cargo run -- learn 17                     # Async/await
  cargo run -- learn 22                     # Kết hợp các smart pointer
  cargo run -- learn 23                     # Định dạng số bằng helper
  cargo run -- learn 24                     # Trait thanh toán cho nhiều phương thức
  cargo run -- learn all                    # Chạy tất cả sample, không chờ input
  cargo run -- guess                        # Game đoán số tương tác
  cargo run -- demo tests/fixtures/hello.txt          # Bộ demo cũ, dùng file chỉ định
  cargo run -- search Rust tests/fixtures/search.txt
  cargo run -- search rust tests/fixtures/search.txt --ignore-case
  cargo run -- search "ownership and borrowing" tests/fixtures/search.txt
  cargo run -- serve 127.0.0.1:7878 --requests 3

HTTP check (terminal khác, sau khi server hiện dòng Serving):
  curl -i http://127.0.0.1:7878/              # 200 OK
  curl -i http://127.0.0.1:7878/missing       # 404 Not Found
  curl -i -X POST http://127.0.0.1:7878/      # 405 Method Not Allowed

Defaults: list chapters; demo file tests/fixtures/hello.txt; server 127.0.0.1:7878.
QUERY/FILE/ADDRESS là giá trị cần thay; [option] là phần tùy chọn, không gõ dấu [].
Dấu -- sau cargo run chuyển các tham số phía sau cho app, không phải Cargo.
Set IGNORE_CASE to enable case-insensitive search, even when its value is 0.
Game: nhập số 1..1000; sai lần thứ 4 sẽ hiện đáp án và kết thúc.
EOF kết thúc game: Ctrl-D trên Unix, Ctrl-Z rồi Enter trên Windows.
Paths are relative to the working directory; quote paths or queries with spaces.
COUNT must be a positive integer; learn <1..=24> runs a sample, serve opens the server.
The server runs until interrupted, or drains workers after COUNT connections.
"#;

// derive nhờ compiler tạo Debug để in {:?} và PartialEq/Eq để assert_eq! trong test.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Help,
    List,
    // Tuple variant chứa số chương; u8 đủ cho 1..24.
    Chapter(u8),
    All,
    // PathBuf sở hữu đường dẫn; &Path chỉ là reference mượn đường dẫn.
    Demo(PathBuf),
    Guess,
    // Struct variant nhóm named fields cần thiết để chạy một lệnh search.
    Search {
        query: String,
        file_path: PathBuf,
        ignore_case: bool,
    },
    Serve {
        address: String,
        // None = không giới hạn; Some = có số lượng; NonZeroUsize không chứa giá trị 0.
        request_limit: Option<NonZeroUsize>,
    },
}

// impl Into<String> nhận &str hoặc String; gom việc tạo lỗi InvalidInput.
fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message.into())
}

// OsString không bắt buộc UTF-8; into_string có thể Err, map_err đổi thông báo lỗi.
fn text(value: OsString) -> io::Result<String> {
    value.into_string().map_err(|_| {
        invalid("command arguments must be valid UTF-8; file paths may use native encoding")
    })
}

impl Command {
    // IntoIterator nhận Vec hoặc iterator; caller không bắt buộc cấp phát Vec.
    pub(crate) fn parse(
        arguments: impl IntoIterator<Item = OsString>,
    ) -> io::Result<Self> {
        // into_iter lấy ownership; peekable cho phép nhìn trước mà không lấy mất phần tử.
        let mut arguments = arguments.into_iter().peekable();
        // let-else: có Some thì bóc giá trị, không có tham số thì return List.
        let Some(command) = arguments.next() else {
            return Ok(Self::List);
        };

        // Dispatcher chỉ chọn parser; mỗi parser xử lý tham số của đúng một lệnh.
        let command = text(command)?;
        // match là expression, trả Command của nhánh phù hợp để gán cho parsed.
        let parsed = match command.as_str() {
            // | trong pattern: một trong ba tên đều hợp lệ.
            "help" | "--help" | "-h" => Self::Help,
            "list" => Self::List,
            "guess" => Self::Guess,
            "demo" => Self::Demo(
                arguments
                    .next()
                    // Option::map chỉ đổi khi có file; unwrap_or_else tạo đường dẫn mặc định nếu None.
                    .map(PathBuf::from)
                    .unwrap_or_else(|| "tests/fixtures/hello.txt".into()),
            ),
            "learn" => parse_chapter(&mut arguments)?,
            "search" => parse_search(&mut arguments)?,
            "serve" => parse_server(&mut arguments)?,
            // _ bắt mọi tên chưa xử lý; {:?} in tên input trong thông báo.
            _ => {
                return Err(invalid(format!(
                    "unknown command {command:?}; use help"
                )));
            }
        };

        // Parser con đã lấy đủ tham số; phần tử còn dư là lỗi cú pháp.
        if arguments.next().is_some() {
            return Err(invalid("unexpected extra arguments; use help"));
        }
        Ok(parsed)
    }
}

// &mut iterator cho phép next cập nhật vị trí; ok_or_else đổi Option thành Result.
fn required_argument(
    arguments: &mut impl Iterator<Item = OsString>,
    message: &str,
) -> io::Result<OsString> {
    arguments.next().ok_or_else(|| invalid(message))
}

// `all` là trường hợp riêng; số chương cần parse rồi kiểm tra trong registry.
fn parse_chapter(
    arguments: &mut impl Iterator<Item = OsString>,
) -> io::Result<Command> {
    let chapter = text(required_argument(
        arguments,
        "learn requires a chapter number or all",
    )?)?;
    if chapter == "all" {
        return Ok(Command::All);
    }

    // parse::<u8> chỉ biết số 0..255, chưa biết chương nào thật sự tồn tại.
    let number = chapter
        .parse::<u8>()
        .map_err(|_| invalid("chapter must be 1..=24 or all"))?;
    if !rust_simple::book::CHAPTERS
        .iter()
        // |chapter| là closure; any dừng ngay khi thấy một chương khớp.
        .any(|chapter| chapter.number == number)
    {
        return Err(invalid("chapter must be 1..=24"));
    }
    Ok(Command::Chapter(number))
}

// Lấy QUERY → FILE → flag, giữ đúng thứ tự của cú pháp CLI.
fn parse_search(
    arguments: &mut impl Iterator<Item = OsString>,
) -> io::Result<Command> {
    let query = text(required_argument(
        arguments,
        "search requires QUERY and FILE",
    )?)?;
    let file_path =
        PathBuf::from(required_argument(arguments, "search requires FILE")?);
    // Some(flag) if ... là match guard; flag khác không bị nhầm thành thiếu flag.
    let ignore_case = match arguments.next() {
        None => false,
        Some(flag) if flag == "--ignore-case" => true,
        Some(_) => return Err(invalid("search only supports --ignore-case")),
    };
    Ok(Command::Search { query, file_path, ignore_case })
}

// Generic Arguments được ràng buộc ở where: iterator phải trả về OsString.
fn parse_server<Arguments>(
    arguments: &mut std::iter::Peekable<Arguments>,
) -> io::Result<Command>
where
    Arguments: Iterator<Item = OsString>,
{
    let mut address = String::from("127.0.0.1:7878");
    let mut request_limit = None;

    // peek xem tham số tiếp theo mà chưa lấy ra: --requests không phải địa chỉ.
    if arguments
        .peek()
        // Chỉ kiểm tra khi peek có Some; không có tham số thì giữ địa chỉ mặc định.
        .is_some_and(|argument| argument != "--requests")
    {
        address =
            text(required_argument(arguments, "serve requires ADDRESS")?)?;
    }

    if let Some(flag) = arguments.next() {
        if flag != "--requests" {
            return Err(invalid("serve only supports --requests COUNT"));
        }
        let count = text(required_argument(
            arguments,
            "--requests requires a positive COUNT",
        )?)?;
        // Kiểu field giúp compiler suy luận parse thành NonZeroUsize; 0/âm/chữ đều lỗi.
        request_limit = Some(
            count
                .parse()
                .map_err(|_| invalid("COUNT must be a positive integer"))?,
        );
    }
    Ok(Command::Serve { address, request_limit })
}

// Chỉ compile test khi cargo test; #[path] nối file test ngoài src.
#[cfg(test)]
#[path = "../tests/unit/cli.rs"]
mod tests;
