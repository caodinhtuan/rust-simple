//! INTEGRATION TEST: dùng public API hoặc executable thật, giống cách caller bên ngoài sử dụng app.
//! Chạy cargo test --test performance_paths.
//! Mẫu đọc: Arrange chuẩn bị input → Act gọi code → Assert xác nhận kết quả.
//! assert_eq!(actual, expected) so sánh hai phía; unwrap_err yêu cầu hàm thật sự trả Err.

//! Kiểm tra semantics không đổi trên các đường xử lý được tối ưu.

use rust_simple::{search, server};
use std::io::{self, BufReader, Cursor, Read};

#[test]
/// Streaming giữ semantics của in-memory search, kể cả Greek sigma/UTF-8 qua chunk nhỏ.
fn streaming_search_matches_in_memory_search_across_buffer_boundaries() {
    let content = "Rust\r\nCHÀO Rust\n\nΟΣ\r\nΟσ\nİSTANBUL\nstraße\nfinal\r";
    for query in
        ["", "rust", "CHÀO", "ος", "οσ", "İ", "SS", "ß", "final\r", "absent"]
    {
        for ignore_case in [false, true] {
            let expected: Vec<_> = if ignore_case {
                let query = query.to_lowercase();
                content
                    .lines()
                    .filter(|line| line.to_lowercase().contains(&query))
                    .collect()
            } else {
                content
                    .lines()
                    .filter(|line| line.contains(query))
                    .collect()
            };
            if ignore_case {
                assert_eq!(
                    search::search_case_insensitive(query, content),
                    expected
                );
            }
            let expected = expected
                .iter()
                .map(|line| format!("{line}\n"))
                .collect::<String>();
            // Ép buffer nhỏ để mô phỏng dữ liệu bị chia qua nhiều lần đọc, không chỉ happy path một chunk.
            for capacity in [1, 2, 7, 256] {
                let mut input =
                    BufReader::with_capacity(capacity, Cursor::new(content));
                // Vec<u8> thu output thật để test kiểm tra nội dung thay vì in ra terminal.
                let mut output = Vec::new();
                search::search_reader(
                    &mut input,
                    query,
                    ignore_case,
                    &mut output,
                )
                .unwrap();
                assert_eq!(
                    String::from_utf8(output).unwrap(),
                    expected,
                    "query={query:?}, ignore_case={ignore_case}, capacity={capacity}"
                );
            }
        }
    }
}

#[test]
/// LF/CRLF, CR riêng và dòng cuối thiếu newline không bị đổi kết quả.
fn streaming_search_handles_empty_input_and_unterminated_lines() {
    for content in ["", "\n", "\r\n", "line", "line\n", "line\r", "line\r\n"] {
        let mut output = Vec::new();
        search::search_reader(
            &mut Cursor::new(content),
            "",
            false,
            &mut output,
        )
        .unwrap();
        let expected = content
            .lines()
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(String::from_utf8(output).unwrap(), expected);
    }
}

#[test]
/// Cho phép partial output trước lỗi đọc; không nuốt lỗi write.
fn streaming_search_propagates_read_and_write_errors() {
    let mut output = Vec::new();
    let error = search::search_reader(
        &mut Cursor::new(b"valid\n\xff\n"),
        "",
        false,
        &mut output,
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
    assert_eq!(output, b"valid\n");
    let error = search::search_reader(
        &mut Cursor::new("match\n"),
        "match",
        false,
        &mut &mut [][..],
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WriteZero);
}

#[test]
/// Parser xử lý chunk 1 byte và chỉ consume header, để body cho caller.
fn http_parser_handles_split_headers_and_leaves_the_body_unread() {
    let request = b"GET /?sample=1 HTTP/1.1\r\nHost: localhost\r\n\r\nbody";
    for capacity in [1, 2, 3, 7, 8192] {
        let mut input =
            BufReader::with_capacity(capacity, Cursor::new(request));
        let mut output = Vec::new();
        server::handle_request(&mut input, &mut output).unwrap();
        assert_eq!(output, server::response("GET", "/").as_bytes());
        let mut body = String::new();
        input.read_to_string(&mut body).unwrap();
        assert_eq!(body, "body");
    }
}

#[test]
/// 8192 bytes hợp lệ, 8193 bị từ chối, header UTF-8 lỗi vẫn trả Err.
fn http_header_size_limit_is_inclusive_and_utf8_errors_still_fail() {
    let prefix = "GET / HTTP/1.1\r\nX-Data: ";
    let suffix = "\r\n\r\n";
    for size in [8192, 8193] {
        let request = format!(
            "{prefix}{}{suffix}",
            "x".repeat(size - prefix.len() - suffix.len())
        );
        let mut input = BufReader::with_capacity(3, Cursor::new(request));
        let result = server::handle_request(&mut input, &mut Vec::new());
        if size == 8192 {
            assert!(result.is_ok());
        } else {
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::InvalidData);
        }
    }
    let error = server::handle_request(
        &mut Cursor::new(b"GET / HTTP/1.1\r\nX-Data: \xff\r\n\r\n"),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::InvalidData);
}

#[test]
/// Writer không còn chỗ phải trả WriteZero về caller.
fn http_response_write_errors_propagate() {
    let error = server::handle_request(
        &mut Cursor::new(b"GET / HTTP/1.1\r\n\r\n"),
        &mut &mut [][..],
    )
    .unwrap_err();
    assert_eq!(error.kind(), io::ErrorKind::WriteZero);
}
