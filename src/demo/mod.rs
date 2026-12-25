//! ĐỌC: run_all_demos chạy bài cơ bản trước; run_game được dùng chung cho demo và guess.
//! input/output là mutable borrow, nên các bài dùng lần lượt một terminal, không clone stream.

//! Bộ 17 demo ban đầu dưới lệnh `demo`; reader/writer được inject để dễ test.
//! Terminal giữ counter theo từng lần chạy, không dùng global state.

mod game;
mod lessons;
mod terminal;

use rand::RngExt;
use std::io::{self, BufRead, Write};
use std::path::Path;
use terminal::Terminal;

// Thứ tự các lời gọi dưới đây là thứ tự output; ? dừng runner nếu một bài lỗi I/O.
pub(crate) fn run_all_demos(
    input: &mut impl BufRead,
    output: &mut impl Write,
    file_path: &Path,
) -> io::Result<()> {
    // Terminal giữ writer và counter; các bài sau chỉ mượn &mut terminal tạm thời.
    let mut terminal = Terminal::new(output);
    rust_simple::presentation::write_banner(&mut terminal.output)?;
    lessons::demo_variables_and_types(&mut terminal)?;
    lessons::demo_comparisons_and_conditionals(&mut terminal)?;
    lessons::demo_match_expressions(&mut terminal)?;
    lessons::demo_loops(&mut terminal)?;
    lessons::demo_functions_and_strings(&mut terminal)?;
    lessons::demo_collections(&mut terminal)?;
    lessons::demo_hashmap(&mut terminal)?;
    lessons::demo_shadowing(&mut terminal)?;
    lessons::demo_disambiguating_with_loop_label(&mut terminal)?;
    lessons::demo_program_using_structs(&mut terminal)?;
    lessons::demo_sample_with_vector(&mut terminal)?;
    lessons::demo_recoverable_errors(&mut terminal, file_path)?;
    lessons::demo_generic_data_type(&mut terminal)?;
    lessons::demo_traits(&mut terminal)?;
    lessons::demo_closures_inventory(&mut terminal)?;
    lessons::demo_closure_environment_capture(&mut terminal)?;
    run_game(input, &mut terminal)
}

// Chạy độc lập: tạo Terminal mới nên game có header LESSON [01].
pub(crate) fn play_guessing_game(
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<()> {
    let mut terminal = Terminal::new(output);
    run_game(input, &mut terminal)
}

// Cùng helper nhưng nhận Terminal có sẵn để số bài của demo tiếp tục đúng 17.
fn run_game(
    input: &mut impl BufRead,
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    // Dùng chung Terminal khi chạy demo để bài game tiếp tục số thứ tự 17.
    terminal.section("MINI GAME: GUESS THE NUMBER")?;
    writeln!(
        terminal.output,
        "  📄 Game logic: src/demo/game.rs (run_guessing_game)"
    )?;
    writeln!(
        terminal.output,
        "Guess a number between {} and {}.",
        game::MIN_GUESS,
        game::MAX_GUESS
    )?;
    writeln!(
        terminal.output,
        "After {} incorrect guesses, the secret number is revealed and the game ends.",
        game::MAX_ATTEMPTS
    )?;
    // Khoảng ..= gồm cả 1 và 1000; secret chỉ sinh một lần, không đổi sau mỗi guess.
    let secret = rand::rng().random_range(game::MIN_GUESS..=game::MAX_GUESS);
    game::run_guessing_game(input, &mut terminal.output, secret)
}

// Các test private nằm ngoài src; #[path] gắn chúng lại vào module demo.
#[cfg(test)]
#[path = "../../tests/unit/demo.rs"]
mod tests;
