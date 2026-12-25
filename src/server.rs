//! LỘ TRÌNH: accept TCP → queue của ThreadPool → worker → parse HTTP → response.
//! Buffer 8 KiB có giới hạn; method/path mượn từ buffer và chỉ sống trong request này.

//! Dự án chương 21: HTTP server nhỏ với bounded queue và thread pool tự cleanup.
//! Teaching server: một request/connection, không TLS/keep-alive.

use std::fmt;
use std::io::{self, BufRead, BufReader, BufWriter, Write};
use std::net::{TcpListener, TcpStream};
use std::num::NonZeroUsize;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

// FnOnce cho job tiêu thụ captured data; Send + 'static cho phép chuyển qua thread.
type Job = Box<dyn FnOnce() + Send + 'static>;

const MAX_HEADER_BYTES: usize = 8192;
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(5);

/// Pool sở hữu sender và JoinHandle; Drop đóng channel, drain rồi join.
pub struct ThreadPool {
    // Option cho phép take sender ra khi shutdown mà không move toàn bộ pool.
    sender: Option<mpsc::SyncSender<Job>>,
    workers: Vec<JoinHandle<()>>,
}

impl ThreadPool {
    /// Số worker khác 0; tạo OS thread vẫn có thể lỗi nên trả io::Result.
    pub fn new(worker_count: NonZeroUsize) -> io::Result<Self> {
        // get lấy usize ra khỏi wrapper, không trả Option.
        let count = worker_count.get();
        if count > 64 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "at most 64 workers are supported",
            ));
        }
        // Queue hữu hạn tạo backpressure: send chờ khi worker chưa xử lý kịp.
        let (sender, receiver) = mpsc::sync_channel::<Job>(count * 2);
        // Receiver không clone được: Arc chia ownership, Mutex cho một worker recv mỗi lượt.
        let receiver = Arc::new(Mutex::new(receiver));
        let mut pool =
            Self { sender: Some(sender), workers: Vec::with_capacity(count) };
        for worker_id in 0..count {
            // Tăng reference count, không copy queue/jobs.
            let receiver = Arc::clone(&receiver);
            let worker = thread::Builder::new()
                .name(format!("worker-{worker_id}"))
                // move giao Arc cho closure; 'static yêu cầu không mượn dữ liệu ngắn hạn.
                .spawn(move || run_worker(receiver))?;
            pool.workers.push(worker);
        }
        Ok(pool)
    }

    /// Send closure vào bounded queue; send có thể chờ khi queue đầy.
    pub fn execute(
        &self,
        job: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        let sender = self
            .sender
            // Mượn sender trong Option để pool vẫn giữ ownership cho lần execute sau.
            .as_ref()
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::BrokenPipe, "thread pool closed")
            })?;
        sender
            // Box chứa các closure khác kích thước sau cùng kiểu dyn FnOnce + Send.
            .send(Box::new(job))
            .map_err(|_| {
                io::Error::new(io::ErrorKind::BrokenPipe, "all workers stopped")
            })
    }
}

// Tách vòng lặp worker khỏi constructor để dễ thấy hai việc: tạo thread và chạy job.
fn run_worker(receiver: Arc<Mutex<mpsc::Receiver<Job>>>) {
    loop {
        let job = {
            // Thả MutexGuard trước khi chạy job, nếu không các worker sẽ bị chạy tuần tự.
            // Lock có thể lỗi nếu poisoned; guard được thả khi block kết thúc.
            let Ok(receiver) = receiver.lock() else {
                return;
            };
            // Chờ job; Err khi sender đã đóng và queue không còn phần tử.
            receiver.recv()
        };

        // Thoát worker khi hết job; không busy-loop kiểm tra queue.
        let Ok(job) = job else {
            return;
        };
        // Job panic không làm mất worker; Drop của pool vẫn drain được queue.
        // Không rollback mutation của job và không bắt được panic=abort.
        let _ = catch_unwind(AssertUnwindSafe(job));
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        // Đóng channel trước: workers drain queue rồi recv trả Err; sau đó mới join.
        self.sender.take();
        // drain(..) lấy hết handle; join chờ thread thực sự kết thúc.
        for worker in self.workers.drain(..) {
            let _ = worker.join();
        }
    }
}

// &'static str trỏ vào literal; các field không cấp phát String riêng.
struct HttpResponse {
    status: &'static str,
    body: &'static str,
    allow: &'static str,
}

// Match tuple: GET / → 200; GET còn lại → 404; method khác → 405.
fn route(method: &str, path: &str) -> HttpResponse {
    let (status, body) = match (method, path) {
        ("GET", "/") => ("200 OK", "<h1>Hello from Rust!</h1>"),
        ("GET", _) => ("404 Not Found", "<h1>Not Found</h1>"),
        _ => ("405 Method Not Allowed", "<h1>Method Not Allowed</h1>"),
    };
    let allow = if method == "GET" { "" } else { "Allow: GET\r\n" };
    HttpResponse { status, body, allow }
}

// Display định nghĩa cách {} render; formatter ghi từng mảnh, không cần String trung gian.
impl fmt::Display for HttpResponse {
    fn fmt(&self, output: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            output,
            "HTTP/1.1 {}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\n{}Connection: close\r\n\r\n{}",
            self.status,
            // HTTP Content-Length tính bytes UTF-8, không phải số ký tự.
            self.body.len(),
            self.allow,
            self.body
        )
    }
}

/// API tiện dụng trả owned String; handle_request dùng Display để tránh allocation này.
pub fn response(method: &str, path: &str) -> String {
    // API String được giữ cho ví dụ; đường xử lý request dùng Display trực tiếp, không alloc.
    route(method, path).to_string()
}

/// Luồng HTTP: đọc headers → parse request line → tạo response → ghi ra client.
pub fn handle_request(
    input: &mut impl BufRead,
    output: &mut impl Write,
) -> io::Result<()> {
    // Header có giới hạn nhỏ, dùng stack thay vì Vec cấp phát lại trên mỗi request.
    // [value; length] tạo fixed array; 0_u8 chỉ rõ phần tử là byte.
    let mut headers = [0_u8; MAX_HEADER_BYTES];
    let length = read_headers(input, &mut headers)?;
    // Chỉ giải mã bytes đã đọc, không lấy phần zeros còn dư trong array.
    let headers = std::str::from_utf8(&headers[..length])
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    let (method, path) = parse_request_line(headers)?;
    write!(output, "{}", route(method, path))?;
    output.flush()
}

// Trả số bytes được điền vào buffer đã mượn, không tạo buffer khác.
fn read_headers(
    input: &mut impl BufRead,
    headers: &mut [u8],
) -> io::Result<usize> {
    let mut length = 0;
    let mut line_start = 0;
    loop {
        // Mượn buffer sẵn có của BufRead; consume chỉ phần đã xử lý, không đọc lố body.
        let available = input.fill_buf()?;
        if available.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::UnexpectedEof,
                "incomplete HTTP headers",
            ));
        }
        // position tìm newline đầu tiên; không có newline thì dùng toàn chunk qua map_or.
        let consumed = available
            .iter()
            .position(|byte| *byte == b'\n')
            .map_or(available.len(), |position| position + 1);
        // Kiểm tra chỗ trống trước copy để luôn giữ length <= headers.len().
        if consumed > headers.len() - length {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "HTTP headers exceed 8 KiB",
            ));
        }
        // Hai slice cùng độ dài; copy bytes vào phần buffer còn trống.
        headers[length..length + consumed]
            .copy_from_slice(&available[..consumed]);
        let newline = available[consumed - 1] == b'\n';
        // Không dùng available sau consume; fill_buf tiếp theo có thể trả vùng nhớ khác.
        input.consume(consumed);
        length += consumed;
        if newline {
            // CRLF trống kết thúc headers; body vẫn nằm trong input cho caller nếu cần.
            if &headers[line_start..length] == b"\r\n" {
                return Ok(length);
            }
            line_start = length;
        }
    }
}

// Lifetime elision: hai &str kết quả mượn từ request, vì chỉ có một input reference.
fn parse_request_line(request: &str) -> io::Result<(&str, &str)> {
    // Chỉ dòng đầu có dạng GET /path HTTP/1.1; iterator không tạo Vec token.
    let mut parts = request
        .lines()
        .next()
        .unwrap_or_default()
        .split_whitespace();
    let method = parts.next().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "missing HTTP method")
    })?;
    let path = parts.next().ok_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidData, "missing request path")
    })?;
    let version = parts.next();
    // matches! trả bool; parts.next tiếp theo từ chối token thứ tư dư.
    if !matches!(version, Some("HTTP/1.1" | "HTTP/1.0"))
        || parts.next().is_some()
    {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "invalid HTTP request line",
        ));
    }
    // Query string không tham gia route: /?name=rust vẫn là trang /.
    let path = path.split('?').next().unwrap_or(path);
    Ok((method, path))
}

// Worker sở hữu stream; reader và writer chỉ mượn nó trong phạm vi hàm.
fn handle_connection(stream: TcpStream) -> io::Result<()> {
    // Timeout tránh một client chậm giữ worker mãi mãi.
    stream.set_read_timeout(Some(CONNECTION_TIMEOUT))?;
    stream.set_write_timeout(Some(CONNECTION_TIMEOUT))?;
    // &TcpStream hỗ trợ cả Read/Write: không cần duplicate socket handle.
    // BufWriter gom các mảnh format của response trước khi gửi ra socket.
    handle_request(
        &mut BufReader::new(&stream),
        &mut BufWriter::with_capacity(512, &stream),
    )
}

/// Bind địa chỉ, truyền listener vào server; lỗi port được trả về caller.
pub fn serve(
    address: &str,
    request_limit: Option<NonZeroUsize>,
) -> io::Result<()> {
    let listener = TcpListener::bind(address)?;
    serve_listener(listener, request_limit)
}

/// Nhận listener đã bind để main có thể in port thật trước khi accept.
pub fn serve_listener(
    listener: TcpListener,
    request_limit: Option<NonZeroUsize>,
) -> io::Result<()> {
    let workers = NonZeroUsize::new(4)
        .ok_or_else(|| io::Error::other("invalid worker count"))?;
    let pool = ThreadPool::new(workers)?;
    // incoming chờ connection; enumerate đếm từ 0 nên số đã accept là index + 1.
    for (index, stream) in listener.incoming().enumerate() {
        let stream = stream?;
        // Move stream vào job để nó không bị drop khi vòng accept đi sang connection sau.
        pool.execute(move || {
            if let Err(error) = handle_connection(stream) {
                let _ =
                    writeln!(io::stderr().lock(), "HTTP connection: {error}");
            }
        })?;
        // None không dừng; Some(limit) ngừng accept khi đủ, rồi Drop của pool lo drain.
        if request_limit.is_some_and(|limit| index + 1 >= limit.get()) {
            break;
        }
    }
    Ok(())
}
