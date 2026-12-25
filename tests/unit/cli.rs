//! UNIT TEST: file được gắn vào module src bằng #[path], nên super là module đang được test.
//! Chạy cargo test --bin rust-simple; unwrap chỉ dùng trong test để fail nhanh nếu setup sai.
//! Mẫu đọc: Arrange chuẩn bị input → Act gọi code → Assert xác nhận kết quả.
//! assert_eq!(actual, expected) so sánh hai phía; unwrap_err yêu cầu hàm thật sự trả Err.

// Mượn tên private từ module cha; không có nghĩa các tên này là public API.
use super::*;

fn parse(arguments: &[&str]) -> io::Result<Command> {
    // Helper đổi array &str ngắn gọn thành iterator OsString giống args_os của executable.
    Command::parse(arguments.iter().map(OsString::from))
}

#[test]
/// CLI mặc định list; learn/demo/search/serve tạo đúng enum cùng dữ liệu.
fn parses_commands_and_defaults() {
    assert_eq!(parse(&[]).unwrap(), Command::List);
    assert_eq!(parse(&["learn", "17"]).unwrap(), Command::Chapter(17));
    assert_eq!(parse(&["learn", "23"]).unwrap(), Command::Chapter(23));
    assert_eq!(parse(&["learn", "24"]).unwrap(), Command::Chapter(24));
    assert_eq!(parse(&["learn", "all"]).unwrap(), Command::All);
    assert_eq!(
        parse(&["demo"]).unwrap(),
        Command::Demo("tests/fixtures/hello.txt".into())
    );
    assert_eq!(
        parse(&["search", "Rust", "hello.txt", "--ignore-case"]).unwrap(),
        Command::Search {
            query: "Rust".into(),
            file_path: "hello.txt".into(),
            ignore_case: true
        }
    );
    assert_eq!(
        parse(&["serve", "--requests", "2"]).unwrap(),
        Command::Serve {
            address: "127.0.0.1:7878".into(),
            request_limit: NonZeroUsize::new(2)
        }
    );
}

#[test]
/// Input thiếu/sai/dư phải trả Err, không panic hay âm thầm bỏ qua.
fn rejects_incomplete_or_invalid_arguments() {
    for arguments in [
        vec!["learn"],
        vec!["learn", "0"],
        vec!["learn", "25"],
        vec!["search", "rust"],
        vec!["serve", "--requests", "0"],
        vec!["serve", "--requests"],
        vec!["serve", "127.0.0.1:9000", "--requests", "invalid"],
        vec!["serve", "127.0.0.1:9000", "--unknown"],
        vec!["serve", "--requests", "2", "extra"],
        vec!["search", "rust", "hello.txt", "--unknown"],
        vec!["list", "extra"],
        vec!["unknown"],
    ] {
        assert!(parse(&arguments).is_err(), "{arguments:?}");
    }
}

#[test]
/// Địa chỉ mặc định/tùy chọn hoạt động đúng dù có hoặc không có --requests.
fn parses_server_address_with_or_without_request_limit() {
    assert_eq!(
        parse(&["serve"]).unwrap(),
        Command::Serve {
            address: "127.0.0.1:7878".into(),
            request_limit: None
        }
    );
    assert_eq!(
        parse(&["serve", "127.0.0.1:9000"]).unwrap(),
        Command::Serve {
            address: "127.0.0.1:9000".into(),
            request_limit: None
        }
    );
    assert_eq!(
        parse(&["serve", "127.0.0.1:9000", "--requests", "3"]).unwrap(),
        Command::Serve {
            address: "127.0.0.1:9000".into(),
            request_limit: NonZeroUsize::new(3)
        }
    );
}
