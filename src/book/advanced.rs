//! ĐỌC TỪ DỄ ĐẾN KHÓ: pointer ownership → thread/channel → async → trait/state → unsafe.
//! Mỗi bài độc lập: cargo run -- learn 15/16/17/18/19/20/21/22/23/24; test không cần network.

//! Chương 14–24: RAII, shared ownership, concurrency, async, trait objects, unsafe và helper.
//! Join/channel xác định thời điểm hoàn tất; không dùng sleep để chứng minh concurrency.

use super::SampleResult;
use crate::{SocialPost, Summary};
use std::cell::{Cell, RefCell};
use std::io::{self, Write};
use std::rc::Rc;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

/// Chương 14: ví dụ hướng dẫn lệnh Cargo, không tự publish crate.
pub(super) fn cargo(output: &mut dyn Write) -> SampleResult {
    writeln!(
        output,
        "Library + binary package; edition 2024; cargo build --release; cargo doc --no-deps."
    )?;
    Ok(())
}

// Tuple struct chứa shared counter; Rc không dùng để chia dữ liệu giữa OS threads.
struct DropTracker(Rc<Cell<usize>>);

impl Drop for DropTracker {
    // RAII: Drop chạy tự động khi giá trị rời scope.
    fn drop(&mut self) {
        // .0 lấy field đầu; Cell sửa một số Copy qua shared reference.
        self.0.set(self.0.get() + 1);
    }
}

/// Chương 15: Box sở hữu heap, Rc chia ownership, RefCell kiểm tra borrow lúc runtime.
pub(super) fn smart_pointers(output: &mut dyn Write) -> SampleResult {
    // Một owner cho Box; *boxed dereference tới giá trị bên trong.
    let boxed = Box::new(42);
    // Rc không tự cho mutation; RefCell cho borrow_mut và panic nếu các borrow xung đột.
    let shared = Rc::new(RefCell::new(vec![1, 2]));
    // Chỉ tăng strong count, không sao chép Vec trong RefCell.
    let owner = Rc::clone(&shared);
    // Weak không giữ đối tượng sống: tránh reference cycle giữa các owner.
    let weak = Rc::downgrade(&shared);
    // RefMut tạm thời bị drop ở dấu ;, shared.borrow phía dưới không xung đột.
    owner.borrow_mut().push(3);
    let drops = Rc::new(Cell::new(0));
    {
        // _tracker là binding thật sống tới hết scope, khác let _ = expr có thể drop ngay.
        let _tracker = DropTracker(Rc::clone(&drops));
    }
    writeln!(
        output,
        "Box dereference: {}; Rc owners: {}; RefCell: {:?}; Weak upgrade: {}; Drop count: {}",
        *boxed,
        Rc::strong_count(&shared),
        shared.borrow(),
        weak.upgrade().is_some(),
        drops.get()
    )?;
    // Bỏ một owner; object chỉ bị giải phóng khi mọi strong owner đều drop.
    drop(owner);
    drop(shared);
    writeln!(
        output,
        "Weak after owners drop: {}",
        weak.upgrade().is_none()
    )?;
    Ok(())
}

/// Chương 16: OS threads sửa tổng dưới Mutex và gửi kết quả bằng channel.
pub(super) fn concurrency(output: &mut dyn Write) -> SampleResult {
    // Arc chia ownership giữa thread; Mutex bảo vệ cập nhật dữ liệu bên trong.
    let total = Arc::new(Mutex::new(0));
    let (sender, receiver) = mpsc::channel();
    let mut workers = Vec::new();
    for number in 1..=4 {
        let sender = sender.clone();
        let total = Arc::clone(&total);
        // spawn trả JoinHandle ngay; move chuyển các bản clone sender/Arc vào thread.
        workers.push(thread::spawn(move || -> io::Result<()> {
            // lock trả MutexGuard; * truy cập số để +=; guard tạm thời thả ở cuối statement.
            *total
                .lock()
                .map_err(|error| io::Error::other(error.to_string()))? +=
                number;
            // Channel chuyển giá trị tới receiver; lỗi gửi được chuyển thành io::Error.
            sender.send(number * number).map_err(io::Error::other)
        }));
    }
    // Receiver chỉ kết thúc khi TẤT CẢ sender bị drop, gồm sender gốc này.
    drop(sender);
    // _ cho compiler suy luận item type; collect đợi channel đóng sau khi mọi sender drop.
    let mut messages: Vec<_> = receiver.into_iter().collect();
    for worker in workers {
        // join xử lý lỗi của thread; result xử lý lỗi của công việc bên trong.
        let result = worker
            .join()
            .map_err(|_| io::Error::other("worker panicked"))?;
        result?;
    }
    // Thứ tự thread hoàn tất không cố định; sort để output bài học ổn định.
    messages.sort_unstable();
    let total = total
        .lock()
        .map_err(|error| io::Error::other(error.to_string()))?;
    writeln!(
        output,
        "Thread messages: {messages:?}; shared total: {total}"
    )?;
    Ok(())
}

/// Chương 17: runtime poll Future; await nhường executor nếu Future chưa sẵn sàng.
pub(super) fn asynchronous(output: &mut dyn Write) -> SampleResult {
    // async tạo Future; runtime poll nó. Current-thread vẫn chạy task đồng thời.
    let runtime = tokio::runtime::Builder::new_current_thread().build()?;
    // block_on nối code sync với async, chặn caller đến khi async block trả kết quả.
    let values = runtime.block_on(async {
        // Bounded async channel có capacity 4; send(...).await chờ nếu queue đầy.
        let (sender, mut receiver) = tokio::sync::mpsc::channel(4);
        // Task sở hữu sender, không nhất thiết tạo OS thread; runtime này là current-thread.
        let task = tokio::spawn(async move {
            for number in 1..=3 {
                // Nhường executor cho task nhận, không block OS thread.
                tokio::task::yield_now().await;
                sender.send(number * 2).await.map_err(io::Error::other)?;
            }
            // Chỉ rõ kiểu lỗi cho compiler suy luận ?; _ để nó suy luận success là ().
            Ok::<_, io::Error>(())
        });
        let mut values = Vec::new();
        // Nhận tới khi sender của task bị drop; None nghĩa là kênh hết dữ liệu.
        while let Some(value) = receiver.recv().await {
            values.push(value);
        }
        // await có thể lỗi vì task panic; task_result có thể lỗi khi gửi dữ liệu.
        let task_result = task.await.map_err(io::Error::other)?;
        task_result?;
        Ok::<_, io::Error>(values)
    })?;
    writeln!(output, "Awaited task and async channel: {values:?}")?;
    Ok(())
}

// Trait object dùng chung method dù concrete type Button/Label khác nhau.
trait Draw {
    fn draw(&self) -> String;
}

struct Button {
    label: String,
}
struct Label {
    text: String,
}

impl Draw for Button {
    fn draw(&self) -> String {
        format!("[{}]", self.label)
    }
}
impl Draw for Label {
    fn draw(&self) -> String {
        self.text.clone()
    }
}

struct DraftPost {
    content: String,
}
struct PublishedPost {
    content: String,
}

impl DraftPost {
    // Tiêu thụ DraftPost để không thể publish cùng một draft hai lần.
    // self theo giá trị consume draft, khác &self chỉ mượn và vẫn dùng được lần nữa.
    fn publish(self) -> PublishedPost {
        PublishedPost { content: self.content }
    }
}

/// Chương 18: dyn Draw cho polymorphism; type DraftPost/PublishedPost giữ state của bài đăng.
pub(super) fn objects(output: &mut dyn Write) -> SampleResult {
    // Vec cần một item type; Box<dyn Draw> là kiểu ngoài chung cho Button và Label.
    let components: Vec<Box<dyn Draw>> = vec![
        Box::new(Button { label: "Submit".into() }),
        Box::new(Label { text: "Rust UI".into() }),
    ];
    for component in components {
        writeln!(output, "Trait object: {}", component.draw())?;
    }
    let draft =
        DraftPost { content: "Ownership encodes state transitions".into() };
    let published = draft.publish();
    writeln!(output, "Published content: {}", published.content)?;
    Ok(())
}

/// Chương 19: destructure Option/tuple, let-else, range, match guard và @ binding.
pub(super) fn patterns(output: &mut dyn Write) -> SampleResult {
    // enumerate trả (vị_trí, giá_trị); pattern trong for tách hai phần tại chỗ.
    for (index, value) in
        [Some((2, 3)), None, Some((10, 20))].into_iter().enumerate()
    {
        // else của let-else phải thoát flow hiện tại; continue chuyển sang item tiếp theo.
        let Some((left, right)) = value else {
            writeln!(output, "Entry {index}: absent (let-else)")?;
            continue;
        };
        match (left, right) {
            // @ vừa kiểm tra range vừa đặt tên number; guard kiểm tra thêm other.
            (number @ 1..=5, other) if other < 10 => {
                writeln!(output, "Guard and binding: {number}, {other}")?
            }
            pair => writeln!(output, "Destructured fallback: {pair:?}")?,
        }
    }
    Ok(())
}

// Lặp các expr phân cách bằng dấu phẩy; $(,)? cho phép dấu phẩy cuối tùy chọn.
macro_rules! total { ($($value:expr),+ $(,)?) => { 0 $(+ $value)+ }; }

// Newtype tạo kiểu khác thực sự; alias Distance chỉ là tên khác của cùng kiểu.
struct Metres(u32);
impl std::ops::Add for Metres {
    // Associated type của Add quy định kiểu kết quả +, ở đây vẫn là Metres.
    type Output = Self;
    fn add(self, other: Self) -> Self {
        Self(self.0 + other.0)
    }
}

// fn(i32)->i32 là function pointer; closure không capture có thể chuyển sang kiểu này.
fn apply_twice(function: fn(i32) -> i32, value: i32) -> i32 {
    function(function(value))
}

/// API safe bao bọc unsafe, minh họa chương 20.
/// Exclusive borrow giữ caller khỏi truy cập vùng nhớ khi kết quả còn sống.
/// Hai vùng kết quả nằm trong slice gốc và không chồng lấp.
///
/// # Panics
/// Panic nếu mid lớn hơn độ dài slice.
///
/// ```
/// let mut values = [1, 2, 3, 4];
/// let (left, right) = rust_simple::book::split_at_mut(&mut values, 2);
/// left[0] = 10;
/// right[0] = 30;
/// assert_eq!(values, [10, 2, 30, 4]);
/// ```
pub fn split_at_mut<Value>(
    values: &mut [Value],
    mid: usize,
) -> (&mut [Value], &mut [Value]) {
    let length = values.len();
    assert!(mid <= length, "split index exceeds slice length");
    // Raw pointer không còn tự bảo đảm borrow rules khi dereference; unsafe phải giữ invariant.
    let pointer = values.as_mut_ptr();
    // SAFETY: mid <= length; input là exclusive borrow và hai vùng không chồng lấp.
    // Pointer giữ alignment/lifetime của input, kể cả slice rỗng và zero-sized type.
    unsafe {
        (
            std::slice::from_raw_parts_mut(pointer, mid),
            std::slice::from_raw_parts_mut(pointer.add(mid), length - mid),
        )
    }
}

/// Chương 20: các kỹ thuật riêng biệt; unsafe không mặc nhiên có nghĩa là nhanh hơn.
pub(super) fn advanced_features(output: &mut dyn Write) -> SampleResult {
    // Bí danh hỗ trợ đọc domain, không thêm type boundary như newtype.
    type Distance = Metres;
    let distance: Distance = Metres(3) + Metres(4);
    // Tạo raw pointer là safe; dereference mới cần unsafe và proof hợp lệ.
    let pointer = std::ptr::from_ref(&distance.0);
    let doubled = apply_twice(|number| number * 2, 3);
    let post = SocialPost::new("rust_dev", "Advanced traits");
    writeln!(
        output,
        "Newtype + associated Output: {}; function pointer: {doubled}; macro: {}; raw pointer non-null: {}; qualified trait: {}",
        distance.0,
        total!(1, 2, 3),
        !pointer.is_null(),
        Summary::summarize(&post)
    )?;
    let mut values = [1, 2, 3, 4];
    let (left, right) = split_at_mut(&mut values, 2);
    left[0] = 10;
    right[0] = 30;
    writeln!(
        output,
        "Disjoint mutable slices via a safe wrapper around unsafe: {values:?}"
    )?;
    Ok(())
}

/// Chương 21: in response mẫu; dùng lệnh serve mới mở socket/listen thật.
pub(super) fn web_server(output: &mut dyn Write) -> SampleResult {
    writeln!(
        output,
        "HTTP response sample:\n{}",
        crate::server::response("GET", "/")
    )?;
    writeln!(
        output,
        "Start the four-worker server: cargo run -- serve 127.0.0.1:7878 --requests 2"
    )?;
    Ok(())
}

/// Chương 22: ghép Rc, RefCell, Arc và Mutex theo phạm vi chia sẻ dữ liệu.
/// Ý tưởng dựa trên [Tour of Rust 103](https://tourofrust.com/103_vi.html).
pub(super) fn combined_smart_pointers(output: &mut dyn Write) -> SampleResult {
    // Kiểu cục bộ giúp toàn bộ sample hiện đầy đủ trong Learn Study.
    #[derive(Debug)]
    struct Foo {
        value: usize,
    }

    // Rc<Vec<Foo>> cho nhiều owner đọc chung một vector bất biến trên heap.
    let values = Rc::new(vec![Foo { value: 1 }, Foo { value: 2 }]);
    let reader = Rc::clone(&values);
    writeln!(
        output,
        "Rc<Vec<Foo>>: shared allocation={}, values={reader:?}",
        Rc::ptr_eq(&values, &reader)
    )?;

    // Rc<RefCell<Foo>> cho nhiều owner chia sẻ Foo và kiểm tra borrow lúc runtime.
    let value = Rc::new(RefCell::new(Foo { value: 1 }));
    let observer = Rc::clone(&value);
    value.borrow_mut().value += 1;
    writeln!(
        output,
        "Rc<RefCell<Foo>>: second owner sees value={}",
        observer.borrow().value
    )?;

    // Arc<Mutex<Foo>> chia sẻ an toàn giữa threads; mỗi cập nhật giữ lock độc quyền.
    let value = Arc::new(Mutex::new(Foo { value: 0 }));
    let mut workers = Vec::new();
    for _ in 0..3 {
        let value = Arc::clone(&value);
        workers.push(thread::spawn(move || -> io::Result<()> {
            for _ in 0..100 {
                let mut value = value
                    .lock()
                    .map_err(|error| io::Error::other(error.to_string()))?;
                value.value += 1;
            }
            Ok(())
        }));
    }
    for worker in workers {
        worker
            .join()
            .map_err(|_| io::Error::other("smart-pointer worker panicked"))??;
    }
    let total = value
        .lock()
        .map_err(|error| io::Error::other(error.to_string()))?
        .value;
    writeln!(
        output,
        "Arc<Mutex<Foo>>: three workers applied 300 updates; value={total}"
    )?;
    Ok(())
}

/// Chương 23: helper định dạng số nguyên với dấu phân cách nhóm tùy chọn.
pub(super) fn number_formatting(output: &mut dyn Write) -> SampleResult {
    fn format_number(num: i64, separator: char) -> String {
        let is_negative = num < 0;
        // Lấy giá trị tuyệt đối và chuyển thành chuỗi; unsigned_abs xử lý cả i64::MIN.
        let num_str = num.unsigned_abs().to_string();
        let mut result = String::new();

        // Duyệt ngược từ phải sang trái để chèn dấu phân cách sau mỗi 3 chữ số
        for (count, ch) in num_str.chars().rev().enumerate() {
            if count > 0 && count % 3 == 0 {
                result.push(separator);
            }
            result.push(ch);
        }

        if is_negative {
            result.push('-');
        }

        // Đảo ngược chuỗi lại cho đúng thứ tự ban đầu
        result.chars().rev().collect()
    }

    let price = 1_500_000;
    let debt = -25_000_000;

    writeln!(
        output,
        "Giá tiền (kiểu Việt Nam): {} đ",
        format_number(price, '.')
    )?;
    writeln!(output, "Số âm (kiểu Quốc tế): {}", format_number(debt, ','))?;
    Ok(())
}

/// Chương 24: hai kiểu thanh toán dùng chung hành vi qua trait Payable.
pub(super) fn payment_traits(output: &mut dyn Write) -> SampleResult {
    fn format_number(num: u64, separator: char) -> String {
        let digits = num.to_string();
        let mut result = String::new();
        for (count, ch) in digits.chars().rev().enumerate() {
            if count > 0 && count % 3 == 0 {
                result.push(separator);
            }
            result.push(ch);
        }
        result.chars().rev().collect()
    }

    // 1. STRUCT: Chỉ lo việc lưu trữ dữ liệu riêng của từng cổng thanh toán
    struct MomoWallet {
        phone_number: String,
        balance: u64,
    }

    struct CreditCard {
        card_number: String,
        cvv: String,
    }

    // 2. TRAIT: Định nghĩa hành vi chung "Có thể thanh toán" mà không cần biết bên trong có dữ liệu gì
    trait Payable {
        fn pay(&self, amount: u64) -> Result<String, String>;
    }

    // 3. KẾT HỢP (impl Trait for Struct): Gắn hành vi thanh toán vào từng loại dữ liệu
    impl Payable for MomoWallet {
        fn pay(&self, amount: u64) -> Result<String, String> {
            if self.balance >= amount {
                Ok(format!(
                    "Đã thanh toán {}đ qua ví Momo {}",
                    format_number(amount, '.'),
                    self.phone_number
                ))
            } else {
                Err(String::from("Số dư ví Momo không đủ!"))
            }
        }
    }

    impl Payable for CreditCard {
        fn pay(&self, amount: u64) -> Result<String, String> {
            if self.cvv.is_empty() {
                return Err(String::from("Mã CVV không được để trống!"));
            }
            Ok(format!(
                "Đã quẹt thẻ {} số tiền {}đ",
                self.card_number,
                format_number(amount, '.')
            ))
        }
    }

    // Hàm xử lý đơn hàng: Nhận vào BẤT KỲ thứ gì có gắn trait Payable
    fn checkout(
        payment_method: &impl Payable,
        total: u64,
        output: &mut dyn Write,
    ) -> io::Result<()> {
        match payment_method.pay(total) {
            Ok(msg) => writeln!(output, "Thành công: {}", msg),
            Err(err) => writeln!(output, "Thất bại: {}", err),
        }
    }

    let momo = MomoWallet {
        phone_number: String::from("0909123456"),
        balance: 500_000,
    };
    let visa = CreditCard {
        card_number: String::from("4111-xxxx"),
        cvv: String::from("123"),
    };

    // Cả hai struct khác nhau đều dùng chung được hàm checkout nhờ có chung trait Payable
    checkout(&momo, 200_000, output)?;
    checkout(&visa, 1_500_000, output)?;
    Ok(())
}
