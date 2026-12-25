//! ĐỌC THEO 3 BƯỚC: parse tham số → match Command → trả exit code.
//! `use` đưa tên vào scope; `mod` khai báo module của binary. Gõ `cargo run -- help` để thử.

//! Điểm vào binary: parse lệnh và chuyển việc cho module phù hợp.
//! Business logic nằm trong library để test và tái sử dụng độc lập với terminal.

mod cli;
mod demo;

use cli::Command;
use rust_simple::book::{self, SampleResult};
use std::io::{self, BufWriter, Write};
use std::process::ExitCode;

// SampleResult là Result<(), Box<dyn Error + Send + Sync>>; ? chuyển lỗi lên main.
fn run() -> SampleResult {
    // args_os gồm tên executable; skip(1) bỏ tên đó, giữ nguyên encoding đường dẫn.
    let command = Command::parse(std::env::args_os().skip(1))?;
    let stdin = io::stdin();
    let stdout = io::stdout();
    // Giữ lock suốt một lệnh để tránh lock/unlock cho từng dòng nhỏ.
    let mut input = stdin.lock();
    // Gom nhiều dòng vào một lần ghi hệ điều hành. Prompt của game vẫn flush trước read.
    let mut output = BufWriter::new(stdout.lock());
    match command {
        Command::Help => write!(output, "{}", cli::HELP)?,
        // Variant không mang dữ liệu: chỉ cần biết người dùng chọn list.
        Command::List => {
            rust_simple::presentation::write_banner(&mut output)?;
            for chapter in book::CHAPTERS {
                writeln!(output, "{:02}  {}", chapter.number, chapter.title)?;
            }
            writeln!(
                output,
                "\nRun a sample: cargo run -- learn 4; show commands: cargo run -- help"
            )?;
        }
        // Pattern lấy number ra khỏi variant; `learn 4` cho number = 4.
        Command::Chapter(number) => book::run_chapter(number, &mut output)?,
        Command::All => book::run_all(&mut output)?,
        // PathBuf sở hữu đường dẫn; &file_path chỉ mượn nó cho lời gọi hiện tại.
        Command::Demo(file_path) => {
            demo::run_all_demos(&mut input, &mut output, &file_path)?
        }
        Command::Guess => demo::play_guessing_game(&mut input, &mut output)?,
        // Destructure variant có named fields thành ba biến dùng ngay trong nhánh.
        Command::Search { query, file_path, ignore_case } => {
            // || là OR ngắn mạch: có flag HOẶC env tồn tại là bật, kể cả env mang giá trị "0".
            let ignore_case =
                ignore_case || std::env::var_os("IGNORE_CASE").is_some();
            rust_simple::search::run(
                &query,
                &file_path,
                ignore_case,
                &mut output,
            )?;
        }
        // None là chạy liên tục; Some(NonZeroUsize) giới hạn connections được accept.
        Command::Serve { address, request_limit } => {
            // Bind trước khi báo thành công; port 0 để OS chọn port trống.
            let listener = std::net::TcpListener::bind(&address)?;
            writeln!(
                output,
                "Serving http://{}; Ctrl-C to stop",
                listener.local_addr()?
            )?;
            // Flush dòng địa chỉ trước khi accept chờ request để người dùng biết server đã sẵn sàng.
            output.flush()?;
            rust_simple::server::serve_listener(listener, request_limit)?;
        }
    }
    // Đẩy hết output còn trong BufWriter trước khi trả thành công cho main.
    output.flush()?;
    Ok(())
}

fn main() -> ExitCode {
    // head đóng pipe sớm là tình huống CLI bình thường; trả SUCCESS cho BrokenPipe.
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        // Match guard thử nhìn lỗi tổng quát như io::Error bằng downcast_ref, không lấy ownership.
        Err(error)
            if error.downcast_ref::<io::Error>().is_some_and(|error| {
                error.kind() == io::ErrorKind::BrokenPipe
            }) =>
        {
            ExitCode::SUCCESS
        }
        Err(error) => {
            // Chủ động bỏ Result: nếu chính stderr hỏng thì không tạo thêm panic.
            let _ = writeln!(io::stderr().lock(), "rust-simple: {error}");
            ExitCode::FAILURE
        }
    }
}
