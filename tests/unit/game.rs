//! UNIT TEST: file được gắn vào module src bằng #[path], nên super là module đang được test.
//! Chạy cargo test --bin rust-simple; unwrap chỉ dùng trong test để fail nhanh nếu setup sai.
//! Mẫu đọc: Arrange chuẩn bị input → Act gọi code → Assert xác nhận kết quả.
//! assert_eq!(actual, expected) so sánh hai phía; unwrap_err yêu cầu hàm thật sự trả Err.

// Mượn tên private từ module cha; không có nghĩa các tên này là public API.
use super::*;
use std::io::{Cursor, ErrorKind};

#[test]
/// Sai thứ 4 hiện secret và return trước khi đọc dòng guess tiếp theo.
fn fourth_wrong_guess_reveals_answer_and_stops_before_next_input() {
    // Cursor biến bytes/text trong RAM thành reader để không cần gõ stdin khi test.
    let mut input = Cursor::new(b"10\n20\n30\n50\n42\n");
    // Vec<u8> thu output thật để test kiểm tra nội dung thay vì in ra terminal.
    let mut output = Vec::new();
    run_guessing_game(&mut input, &mut output, 42).unwrap();
    // Output là bytes; decode UTF-8 để dùng contains/matches so sánh text.
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("Hint: the secret number is 42."));
    assert!(output.contains("Game over! You made 4 incorrect guesses."));
    assert_eq!(output.matches("Enter your guess:").count(), 4);
    assert!(!output.contains("CONGRATULATIONS"));
    assert_eq!(input.position(), b"10\n20\n30\n50\n".len() as u64);
}

#[test]
/// Sau 3 lần sai chưa thua; EOF không được vô tình làm lộ đáp án.
fn three_wrong_guesses_do_not_reveal_the_answer() {
    let mut output = Vec::new();
    run_guessing_game(&mut Cursor::new(b"10\n20\n30\n"), &mut output, 42)
        .unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("input closed"));
    assert!(!output.contains("Hint:"));
    assert!(!output.contains("Game over!"));
}

#[test]
/// Thứ tự kiểm tra thắng trước hết lượt cho phép thắng ở lượt 4.
fn fourth_guess_can_still_win() {
    let mut output = Vec::new();
    run_guessing_game(&mut Cursor::new(b"10\n20\n30\n42\n"), &mut output, 42)
        .unwrap();
    let output = String::from_utf8(output).unwrap();
    assert!(output.contains("won in 4 attempts!"));
    assert!(!output.contains("Hint:"));
    assert!(!output.contains("Game over!"));
}

#[test]
/// Chữ, số âm, 0 và >1000 không làm tăng attempts.
fn invalid_input_does_not_use_up_guesses() {
    let mut output = Vec::new();
    let mut input = Cursor::new(b"invalid\n0\n1001\n-1\n10\n20\n30\n42\n");
    run_guessing_game(&mut input, &mut output, 42).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert_eq!(output.matches("Invalid input!").count(), 4);
    assert!(output.contains("won in 4 attempts!"));
    assert!(!output.contains("Game over!"));
}

#[test]
/// stdin đóng phải return, không lặp prompt mãi.
fn guessing_game_exits_on_eof() {
    let mut output = Vec::new();
    run_guessing_game(&mut Cursor::new(b""), &mut output, 42).unwrap();
    assert!(String::from_utf8(output).unwrap().contains("input closed"));
}

#[test]
/// Những lần nhập lỗi bị bỏ qua; kết quả thắng đếm đúng số hợp lệ.
fn guessing_game_counts_only_valid_guesses() {
    let mut input = Cursor::new(b"invalid\n0\n1001\n10\n100\n42\n");
    let mut output = Vec::new();
    run_guessing_game(&mut input, &mut output, 42).unwrap();
    let output = String::from_utf8(output).unwrap();
    assert_eq!(output.matches("Invalid input!").count(), 3);
    assert!(output.contains("Too small!"));
    assert!(output.contains("Too big!"));
    assert!(output.contains("won in 3 attempts!"));
}

#[test]
/// Lỗi UTF-8 và writer hết chỗ được truyền ra caller qua Result.
fn guessing_game_propagates_io_errors() {
    let mut output = Vec::new();
    let error = run_guessing_game(&mut Cursor::new(b"\xff\n"), &mut output, 42)
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidData);

    let mut full_output = &mut [][..];
    let error =
        run_guessing_game(&mut Cursor::new(b"42\n"), &mut full_output, 42)
            .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::WriteZero);
}
