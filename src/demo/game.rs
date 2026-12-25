//! THỬ: cargo run -- guess; test: cargo test --bin rust-simple demo::game::tests.
//! Luồng: prompt → read → parse/range → tăng lượt → thắng → hết lượt → gợi ý.
//! `continue` nhập lại mà không tăng lượt; `return Ok(())` kết thúc cả hàm.

//! Vòng lặp I/O của game. Secret truyền vào để test không phụ thuộc random.

use rust_simple::presentation::colors::{BOLD, GREEN, RESET, YELLOW};
use std::io::{self, BufRead, Write};

pub(super) const MIN_GUESS: u32 = 1;
pub(super) const MAX_GUESS: u32 = 1000;
// Sai > 3 lần nghĩa là kết thúc ở lần sai thứ 4; input không hợp lệ không tính lượt.
pub(super) const MAX_ATTEMPTS: u32 = 4;

// Secret được inject giúp unit test dùng 42 thay vì phụ thuộc random; runtime caller tự sinh số.
pub(super) fn run_guessing_game(
    input: &mut impl BufRead,
    output: &mut impl Write,
    secret_number: u32,
) -> io::Result<()> {
    // String sở hữu input; mut cần cho read_line và clear. attempts chỉ đếm số hợp lệ.
    let mut input_line = String::new();
    let mut attempts = 0;

    loop {
        write!(output, "  {}👉 Enter your guess: {}", BOLD, RESET)?;
        // Prompt không có newline: flush trước khi read chờ người dùng nhập.
        output.flush()?;

        // Tái sử dụng allocation, xóa dữ liệu lượt cũ trước lần đọc tiếp theo.
        input_line.clear();
        // 0 là EOF; retry ở đây sẽ lặp vô hạn khi stdin bị đóng.
        if input.read_line(&mut input_line)? == 0 {
            writeln!(output, "\n  Game ended: input closed.")?;
            return Ok(());
        }

        // trim mượn &str bỏ whitespace hai đầu; parse::<u32> trả Result<u32, ParseIntError>.
        let guess = match input_line.trim().parse::<u32>() {
            // Guard yêu cầu số nằm trong khoảng gồm cả hai đầu; => number là giá trị gán cho guess.
            Ok(number) if (MIN_GUESS..=MAX_GUESS).contains(&number) => number,
            // _ gồm cả parse Err lẫn Ok nhưng ngoài khoảng; không unwrap nên input xấu không panic.
            _ => {
                writeln!(
                    output,
                    "  {}⚠️ Invalid input! Please enter a number between {} and {}.{}\n",
                    YELLOW, MIN_GUESS, MAX_GUESS, RESET
                )?;
                // Quay về đầu loop ngay, bỏ qua attempts += 1 và mọi kiểm tra thắng/thua phía dưới.
                continue;
            }
        };

        // Chỉ chạy khi parse + range hợp lệ; input chữ/âm/0/>1000 không dùng lượt.
        attempts += 1;

        // 1. Kiểm tra thắng trước, kể cả khi đây là lượt thứ 4.
        // Kiểm tra này phải trước hết lượt: lượt 4 đúng vẫn thắng.
        if guess == secret_number {
            writeln!(
                output,
                "\n  {GREEN}🎉 CONGRATULATIONS! You won in {attempts} attempts! 🎉{RESET}\n"
            )?;
            return Ok(());
        }

        // 2. Đoán sai ở lượt cuối: hiện đáp án rồi kết thúc, không yêu cầu nhập tiếp.
        // Đã chắc chắn guess sai vì nhánh thắng đã return; lần sai thứ 4 hiện secret và thoát.
        if attempts == MAX_ATTEMPTS {
            writeln!(
                output,
                "\n  {YELLOW}💡 Hint: the secret number is {secret_number}.{RESET}"
            )?;
            writeln!(
                output,
                "  Game over! You made {attempts} incorrect guesses.\n"
            )?;
            return Ok(());
        }

        // 3. Còn lượt thì hướng dẫn người chơi đoán cao hơn hoặc thấp hơn.
        if guess < secret_number {
            writeln!(output, "     📈 Too small! Try a higher number.\n")?;
        } else {
            writeln!(output, "     📉 Too big! Try a lower number.\n")?;
        }
    }
}

// Chỉ kết nối test file khi cargo test, không đưa assertion vào executable release.
#[cfg(test)]
#[path = "../../tests/unit/game.rs"]
mod tests;
