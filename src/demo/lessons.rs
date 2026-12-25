//! ĐỌC TỪNG BÀI: terminal.section in tiêu đề/source; các let/loop/match bên dưới là ví dụ thật.
//! `write!` không tự newline, `writeln!` có newline; cả hai trả io::Result nên dùng ?.
//! Format: {}=Display, {:?}=Debug, {:#?}=Debug nhiều dòng, {:.2}=2 chữ số thập phân,
//! {:<10}=căn trái tối thiểu 10 ký tự; DIM/RESET chỉ điều khiển style terminal.

//! Các bài ngắn từ biến/loop đến trait/closure.
//! Mượn &mut Terminal theo thứ tự; write!/writeln! + ? truyền lỗi cho caller.

use super::terminal::Terminal;
use rust_simple::collections::largest;
use rust_simple::presentation::colors::{
    BLUE, BOLD, DIM, GREEN, MAGENTA, RESET, YELLOW,
};
use rust_simple::storage::read_or_create_file;
use rust_simple::{
    Inventory, Rectangle, ShirtColor, SocialPost, Summary,
    returns_summarizable, returns_summarizable_v2,
};
use std::collections::HashMap;
use std::io::{self, Write};
use std::path::Path;

// Simple helper function
// Hàm thuần nhận hai i32 theo giá trị; biểu thức cuối không ; là kết quả trả về.
fn add(left: i32, right: i32) -> i32 {
    left + right
}

// ════════════════════════════════════════════════════════════
// RUST LEARNING MODULES & LESSONS
// ════════════════════════════════════════════════════════════

// 01. Variables, Data Types, and Constants
/// Bài biến/kiểu: let mặc định immutable, type annotation, const; thử cargo run -- demo.
pub(super) fn demo_variables_and_types(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("VARIABLES & DATA TYPES")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Variables are immutable by default in Rust.{}\n",
        DIM, RESET
    )?;

    writeln!(
        terminal.output,
        "  {}Status:{}\t\tHello World! I am learning Rust.",
        YELLOW, RESET
    )?;

    // &str trỏ tới literal; age được compiler suy luận là số nguyên, không cần ghi kiểu mỗi lần.
    let name = "Cao Dinh Tuan";
    let age = 30;
    writeln!(
        terminal.output,
        "  {}User Info:{}\t\tName: {}, Age: {}",
        YELLOW, RESET, name, age
    )?;

    // Dấu : ghi rõ kiểu; f64 là số thực 64-bit, {:.2} trong output chỉ format hiển thị.
    let price: f64 = 19.99;
    writeln!(
        terminal.output,
        "  {}Price tag:{}\t\t${:.2}",
        YELLOW, RESET, price
    )?;

    // const bắt buộc ghi kiểu và không thể đổi lúc runtime; tên thường viết HOA.
    const TUAN_CONST: i32 = 1234;
    writeln!(
        terminal.output,
        "  {}Constant:{}\t\tTUAN_CONST = {}",
        YELLOW, RESET, TUAN_CONST
    )?;
    Ok(())
}

// 02. Comparisons and Conditional Expressions
/// Bài điều kiện: bool từ so sánh và if trả một giá trị.
pub(super) fn demo_comparisons_and_conditionals(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("COMPARISONS & CONDITIONALS")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Conditional expressions (if/else) evaluate as expressions.{}\n",
        DIM, RESET
    )?;

    // Hai số cố định để nhìn kết quả các phép ==, !=, <, >= trả bool.
    let a = 5;
    let b = 10;

    writeln!(
        terminal.output,
        "  {}Comparison tests (a = {}, b = {}):{}",
        BLUE, a, b, RESET
    )?;
    writeln!(terminal.output, "    - 5 == 10: {:<5}", a == b)?;
    writeln!(terminal.output, "    - 5 != 10: {:<5}", a != b)?;
    writeln!(terminal.output, "    - 5 < 10:  {:<5}", a < b)?;
    writeln!(terminal.output, "    - 5 >= 10: {:<5}", a >= b)?;

    let time = 20;
    // if là expression trả &str, không chỉ là lệnh điều khiển; hai nhánh cùng kiểu.
    let greeting = if time < 18 { "Good day." } else { "Good evening." };
    writeln!(
        terminal.output,
        "\n  {}👉 Evaluated Greeting (Time: {}h):{} {}{}{}",
        GREEN, time, RESET, BOLD, greeting, RESET
    )?;
    Ok(())
}

// 03. Match Expressions (Pattern Matching)
/// Bài match: pattern số/range và fallback phải bao phủ mọi trường hợp.
pub(super) fn demo_match_expressions(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("MATCH EXPRESSIONS")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Match is Rust's powerful equivalent of a switch-case statement.{}\n",
        DIM, RESET
    )?;

    let day = 7;
    // match so sánh từng pattern; _ là fallback để bao phủ ngày không hợp lệ.
    let day_name = match day {
        1 => "Monday",
        2 => "Tuesday",
        3 => "Wednesday",
        4 => "Thursday",
        5 => "Friday",
        6 => "Saturday",
        7 => "Sunday",
        _ => "Invalid day",
    };
    writeln!(
        terminal.output,
        "  📅 Day {} corresponds to: {}{}{}",
        day, MAGENTA, day_name, RESET
    )?;

    // 1..=5 gồm cả hai đầu; pattern range tránh viết riêng từng ngày.
    let category = match day {
        1..=5 => "Weekday 🏢",
        6..=7 => "Weekend 🌴",
        _ => "Unknown",
    };
    writeln!(
        terminal.output,
        "  🏷️  Category type: {}{}{}",
        BLUE, category, RESET
    )?;
    Ok(())
}

// 04. Loops (while and for loops)
/// Bài vòng lặp: while đếm tay, for duyệt range, break thoát vòng hiện tại.
pub(super) fn demo_loops(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("LOOPS DEMO")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Iterating safely using while loops and ranges.{}\n",
        DIM, RESET
    )?;

    write!(terminal.output, "  🔄 While loop counting: ")?;
    // while kiểm tra điều kiện trước mỗi lượt; mut cho phép count += 1.
    let mut count = 1;
    while count <= 5 {
        write!(terminal.output, "{}{}{} ", GREEN, count, RESET)?;
        count += 1;
    }
    writeln!(terminal.output,)?;

    write!(terminal.output, "  🛑 For loop with break (stop at 6): ")?;
    // 1..10 không gồm 10; bài này in tới 6 rồi break, không chạy các lượt còn lại.
    for i in 1..10 {
        write!(terminal.output, "{} ", i)?;
        if i == 6 {
            write!(terminal.output, "(break!)")?;
            break;
        }
    }
    writeln!(terminal.output,)?;
    Ok(())
}

// 05. Functions and String Formatting
/// Bài function/String: truyền tham số và format dữ liệu vào chuỗi mới.
pub(super) fn demo_functions_and_strings(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("FUNCTIONS & STRINGS")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: String concatenation and macro formatting (`format!`).{}\n",
        DIM, RESET
    )?;

    // Gọi hàm bằng (); giá trị trả về được gán cho sum, không phải function pointer.
    let sum = add(3, 4);
    writeln!(
        terminal.output,
        "  ➕ Custom function add(3, 4) = {}{}{}",
        GREEN, sum, RESET
    )?;

    // Ba String sở hữu dữ liệu; format! mượn chúng để tạo String kết quả, không consume chúng.
    let greeting = String::from("Hello");
    let language = String::from("Rust");
    let playground = String::from("Playground!");
    let result = format!("{} | {} | {}", greeting, language, playground);
    writeln!(terminal.output, "  📝 Formatted string: \"{}\"", result)?;
    Ok(())
}

// 06. Collections (Arrays & Vectors)
/// Bài collections: array cố định, Vec grow được, lặp bằng borrow.
pub(super) fn demo_collections(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("COLLECTIONS (ARRAYS & VECTORS)")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Fixed-size arrays vs growable heap-allocated vectors.{}\n",
        DIM, RESET
    )?;

    // Array có độ dài cố định trong kiểu; vec! bên dưới tạo Vec có thể grow trên heap.
    let numbers = [1, 2, 3, 4, 5];
    writeln!(terminal.output, "  📦 Array items:   {:?}", numbers)?;

    let mut cars = vec!["Volvo", "BMW", "Ford"];
    // Vec mut cho phép thêm phần tử; len là số phần tử, không phải capacity đã cấp phát.
    cars.push("Mazda");
    writeln!(terminal.output, "  🚗 Vector items:  {:?}", cars)?;
    writeln!(terminal.output, "  📏 Vector length: {}", cars.len())?;

    write!(terminal.output, "  🍎 Iterating array: ")?;
    let fruits = ["apple", "banana", "orange"];
    // &array lặp bằng reference, không lấy mất ownership của collection.
    for fruit in &fruits {
        write!(terminal.output, "[{}] ", fruit)?;
    }
    writeln!(terminal.output,)?;
    Ok(())
}

// 07. HashMaps
/// Bài HashMap: insert/get, Option và destructure key/value.
pub(super) fn demo_hashmap(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("HASHMAP DIRECTORY")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Key-value data storage using hash maps.{}\n",
        DIM, RESET
    )?;

    // Compiler suy luận HashMap<&str, &str> từ các lần insert; key/value ở đây là literal.
    let mut capital_cities = HashMap::new();
    capital_cities.insert("England", "London");
    capital_cities.insert("Germany", "Berlin");
    capital_cities.insert("Norway", "Oslo");

    // get trả Option: chỉ chạy block khi tìm thấy key, không cần unwrap có thể panic.
    if let Some(city) = capital_cities.get("England") {
        writeln!(
            terminal.output,
            "  🔍 Lookup 'England' ➔ Capital: {}{}{}",
            GREEN, city, RESET
        )?;
    }

    writeln!(terminal.output, "\n  🌍 Formatted Directory List:")?;
    // Destructure tuple key/value được mượn; thứ tự HashMap không cố định.
    for (country, city) in &capital_cities {
        writeln!(terminal.output, "      • {:<10} ➔  {}", country, city)?;
    }
    Ok(())
}

// 08. Variable Shadowing
/// Bài scope: khai báo lại tên không giống mutation của biến cũ.
pub(super) fn demo_shadowing(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("SHADOWING DEMO")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Re-declaring a variable name with `let` in the same or inner scope.{}\n",
        DIM, RESET
    )?;

    // Shadowing: x đầu = 5, x tiếp = 6; biến trong scope nhỏ bên dưới = 12.
    let x = 5;
    let x = x + 1;

    {
        // x nội bộ chỉ che x ngoài trong block; ra khỏi block thì x ngoài vẫn bằng 6.
        let x = x * 2;
        writeln!(
            terminal.output,
            "  🔒 The value of x in the inner scope is: {x}"
        )?;
    }

    writeln!(
        terminal.output,
        "  🔓 The value of x in the outer scope is: {x}"
    )?;
    Ok(())
}

// 09. Disambiguating With Loop Labels
/// Bài loop label: kiểm soát thoát một trong các vòng lồng nhau.
pub(super) fn demo_disambiguating_with_loop_label(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("DISAMBIGUATING WITH LOOP LABEL")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Using named loop labels (`'label`) to break nested loops.{}\n",
        DIM, RESET
    )?;

    let mut count = 0;
    // 'counting_up là LABEL, không phải lifetime; dùng để chọn vòng ngoài cần break.
    'counting_up: loop {
        writeln!(terminal.output, "  🔄 Outer loop count = {count}")?;
        let mut remaining = 10;

        loop {
            if remaining == 9 {
                break;
            }
            if count == 2 {
                writeln!(
                    terminal.output,
                    "  ⚡ Reached count == 2. Breaking outer loop labeled 'counting_up!"
                )?;
                // break có label thoát cả vòng ngoài; break không label chỉ thoát loop gần nhất.
                break 'counting_up;
            }
            remaining -= 1;
        }

        count += 1;
    }
    writeln!(terminal.output, "  ✅ Final count = {count}")?;
    Ok(())
}

// 10. Structs and Methods
/// Bài struct: khởi tạo field, truy cập field và gọi method.
pub(super) fn demo_program_using_structs(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("PROGRAM USING STRUCTS")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Defining custom composite types with structs.{}\n",
        DIM, RESET
    )?;

    // Struct literal gán từng field; đây là cách tạo thay thế Rectangle::new.
    let rectangle = Rectangle { width: 30, height: 50 };

    writeln!(
        terminal.output,
        "  📐 Rectangle dimensions: {}x{}",
        // Không có ; nên width là key trả về của closure; không phải giá trị height.
        rectangle.width,
        rectangle.height
    )?;
    writeln!(
        terminal.output,
        "  📐 The area of the rectangle is {}{}{} square pixels.",
        GREEN,
        // Method mượn &rectangle, không move struct; phép nhân trong model trả u64 tránh overflow u32.
        rectangle.area(),
        RESET
    )?;
    Ok(())
}

// 12. Vector Iteration and Mutation
/// Bài mutable references: *value thay đổi dữ liệu gốc trong Vec.
pub(super) fn demo_sample_with_vector(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("DEMO WITH VECTOR SAMPLE")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Mutating vector elements in place using mutable references (`&mut v`).{}\n",
        DIM, RESET
    )?;

    // Vec sở hữu số; &mut values bên dưới mượn từng số để sửa tại chỗ.
    let mut values = vec![100, 32, 57];
    for value in &mut values {
        // value là &mut i32; * dereference để cập nhật số thật, không phải đổi reference.
        *value += 50;
    }

    writeln!(
        terminal.output,
        "  📊 Updated Vector values rendered to terminal:"
    )?;
    // iter mượn giá trị, enumerate thêm index đếm từ 0.
    for (index, value) in values.iter().enumerate() {
        writeln!(terminal.output, "     • Index [{index}]: value = {value}")?;
    }
    Ok(())
}

// 13. Recoverable Errors with Result & File I/O
/// Bài Result: I/O lỗi trả về caller, không panic vì file không đọc được.
pub(super) fn demo_recoverable_errors(
    terminal: &mut Terminal<impl Write>,
    file_path: &Path,
) -> io::Result<()> {
    terminal.section("DEMO WITH RECOVERABLE ERROR")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Handling recoverable errors using `Result`, `match`, and `?`.{}\n",
        DIM, RESET
    )?;

    // ? chuyển lỗi file lên runner; không mở file thêm một lần trong lesson.
    let file_content = read_or_create_file(file_path)?;

    if file_content.is_empty() {
        writeln!(terminal.output, "  📄 The file is empty.")?;
    } else {
        writeln!(
            terminal.output,
            "  📄 The content of the file is:\n{}",
            file_content
        )?;
    }
    Ok(())
}

// 14. Generic Data Types & Safety with Option
/// Bài generic: cùng largest dùng cho số và char, trả Option<&T>.
pub(super) fn demo_generic_data_type(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("DEMO WITH GENERIC DATA TYPE")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Writing reusable functions using Generics (`<T: PartialOrd>`) and `Option` safety.{}\n",
        DIM, RESET
    )?;

    let number_list = [34, 50, 25, 100, 65];
    // largest trả reference trong Option; nếu array rỗng sẽ là None và không vào block.
    if let Some(result) = largest(&number_list) {
        writeln!(
            terminal.output,
            "  🔢 The largest number is {}{}{}",
            GREEN, result, RESET
        )?;
    }

    let char_list = ['y', 'm', 'a', 'q'];
    if let Some(result) = largest(&char_list) {
        writeln!(
            terminal.output,
            "  🔤 The largest char is {}{}{}",
            GREEN, result, RESET
        )?;
    }
    Ok(())
}

// 15. Traits and Polymorphism Demo
/// Bài trait: cùng summarize chạy trên struct, enum dispatch và trait object.
pub(super) fn demo_traits(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("TRAIT OBJECTS DEMO")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Polymorphism via Traits, Static Dispatch (`impl Summary`).{}\n",
        DIM, RESET
    )?;

    // String fields có ownership riêng; reply/repost là bool được đặt tường minh.
    let post = SocialPost {
        username: String::from("tuan_dev"),
        content: String::from("Learning Rust ownership and traits today! 🚀"),
        reply: false,
        repost: false,
    };

    writeln!(terminal.output, "  💬 Struct Summary: {}", post.summarize())?;

    // impl Summary là một concrete enum type ẩn; caller chỉ dựa vào method của trait.
    let item = returns_summarizable(true);
    writeln!(
        terminal.output,
        "  📌 Static dispatch summary:  {}",
        item.summarize()
    )?;

    // Box<dyn Summary> dùng heap + dynamic dispatch; khác với enum dispatch ở trên.
    let item_v2 = returns_summarizable_v2(false);
    writeln!(
        terminal.output,
        "  📦 Dynamic dispatch summary: {}",
        item_v2.summarize()
    )?;
    Ok(())
}

// ════════════════════════════════════════════════════════════
// 16. CLOSURES & INVENTORY GIVEAWAY DEMO
// ════════════════════════════════════════════════════════════
/// Bài closure: Inventory::giveaway dùng filter/or_else để kiểm tra và fallback lười.
pub(super) fn demo_closures_inventory(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("CLOSURES & INVENTORY GIVEAWAY")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Using closures with `Option::filter` and `Option::or_else` for lazy fallback.{}\n",
        DIM, RESET
    )?;

    // Inventory giữ counter riêng; giveaway cần &mut vì thực sự trừ stock.
    let mut store =
        Inventory::new([ShirtColor::Blue, ShirtColor::Red, ShirtColor::Blue]);

    // Some là có preference; None phía dưới là không chọn màu, không phải một màu đặc biệt.
    let user_pref1 = Some(ShirtColor::Red);
    // Kết quả là Option<ShirtColor>: None khi hết hàng, Some khi đã phát một áo.
    let giveaway1 = store.giveaway(user_pref1);
    writeln!(
        terminal.output,
        "  👕 User with preference {:?} gets: {}{:?}{}",
        user_pref1, GREEN, giveaway1, RESET
    )?;

    let user_pref2 = None;
    let giveaway2 = store.giveaway(user_pref2);
    writeln!(
        terminal.output,
        "  👕 User with preference {:?} (fallback to most stocked) gets: {}{:?}{}",
        user_pref2, GREEN, giveaway2, RESET
    )?;
    Ok(())
}

// ════════════════════════════════════════════════════════════
// 17. CLOSURES CAPTURING ENVIRONMENT DEMO
// ════════════════════════════════════════════════════════════
/// Bài FnMut: sort closure giữ mutable borrow của counter trong lúc sort.
pub(super) fn demo_closure_environment_capture(
    terminal: &mut Terminal<impl Write>,
) -> io::Result<()> {
    terminal.section("CLOSURES CAPTURING ENVIRONMENT")?;
    writeln!(
        terminal.output,
        "  {}💡 Concept: Closures can mutably borrow and modify outer scope variables (`FnMut`).{}\n",
        DIM, RESET
    )?;

    let mut list = [
        Rectangle { width: 10, height: 1 },
        Rectangle { width: 3, height: 5 },
        Rectangle { width: 7, height: 12 },
    ];

    let mut sort_key_calls = 0;
    // Closure mượn mut counter ở ngoài; sort gọi nó để lấy key width khi cần.
    list.sort_by_key(|rectangle| {
        sort_key_calls += 1;
        rectangle.width
    });

    writeln!(
        terminal.output,
        "  {:#?}, sorted with {} key evaluations",
        list, sort_key_calls
    )?;
    Ok(())
}
