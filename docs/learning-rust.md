# Learning Rust - Source and TDD Guide

Học Rust qua CLI/source, lộ trình TDD B00–B17/E01–E08 và performance thư viện.
Chạy lệnh từ repo root; code/migrations hiện có là nguồn đối chiếu cho các bài học.

[Docs](README.md) · [API](api.md) · [Web](web.md) · [Learning Rust](learning-rust.md)

## Contents

- [Rust and TDD Learning](#rust-and-tdd-learning)
- [Performance](#performance)

## Rust and TDD Learning

### Đọc source theo mục tiêu

```sh
cargo run -- list
cargo run -- learn 4
cargo run -- learn 23
cargo run -- learn 24
cargo run -- guess
cargo run -- search rust tests/fixtures/search.txt --ignore-case
cargo run -- serve 127.0.0.1:7878 --requests 3
```

Đọc `//!` đầu module, `///` của API và dòng Source trên output; lần theo input,
state, nhánh xử lý và output. Giải thích ownership/Result/async ở đoạn code đang
chạy trước khi mở rộng sang toàn bộ Rust Book.

| Chủ đề                            | Source bắt đầu                                                                  |
|-----------------------------------|---------------------------------------------------------------------------------|
| CLI/entrypoint                    | `src/main.rs`, `src/cli.rs`, `src/lib.rs`                                       |
| Rust Book                         | `src/book/mod.rs`, `basics.rs`, `advanced.rs`                                   |
| Smart pointer combinations        | `cargo run -- learn 22` (`Rc<Vec<Foo>>`, `Rc<RefCell<Foo>>`, `Arc<Mutex<Foo>>`) |
| Number formatting helper          | `cargo run -- learn 23` (grouping digits, custom separator, negative values)    |
| Payment traits                    | `cargo run -- learn 24` (`MomoWallet`, `CreditCard`, `Payable`)                 |
| Ownership/struct/trait/generic    | `src/inventory.rs`, `geometry.rs`, `summary.rs`, `collections.rs`               |
| Game/input/EOF/errors             | `src/demo/game.rs`, `tests/unit/game.rs`                                        |
| Search/lifetime/streaming/Unicode | `src/search.rs`, `tests/performance_paths.rs`                                   |
| Threads/channel/HTTP/shutdown     | `src/server.rs`                                                                 |
| Tests và đo đạc                   | `tests/`, `benches/performance.rs`                                              |

`&T` mượn bất biến; `&mut T` mượn độc quyền; move chuyển ownership; clone tạo dữ
liệu mới theo implementation. Lifetime mô tả quan hệ reference, không kéo dài
thời gian sống. `Option` phân biệt có/không; `Result` giữ lỗi; `?` trả lỗi sớm.
Generic/trait thường static dispatch, `dyn Trait` dùng dynamic dispatch. Async
future cần được poll/await; thao tác blocking không được chặn runtime tùy tiện.
Drop/RAII quản lý resource và shutdown; đọc unsafe/buffer code cùng invariant.

### Chu trình TDD cho API

1. Chọn một behavior và viết assertion quan sát được qua response/DB.
2. Chạy test để thấy RED đúng nguyên nhân. Compile error, 0 tests hoặc fixture
   hardcode không chứng minh behavior đang thiếu.
3. Viết implementation nhỏ nhất để GREEN, giữ validate/error/transaction contract.
4. Refactor khi test xanh, chạy lại target và regression liên quan.
5. Ghi command, kết quả, backend/DB fixture, giới hạn và bước tiếp theo.

HTTP tests dùng router thật và DB tempfile; không cần mở TCP trừ lifecycle test.
Config parser nên nhận input tường minh; tránh đổi process env global trong tests
song song. SQL phải bind input. UNIQUE/FK/check/transaction là lớp bảo vệ cuối,
không chỉ dựa vào pre-check trước INSERT.

### Lộ trình B00–B17, đã rút gọn

| Giai đoạn | Behavior học và assertion chính                                             |
|-----------|-----------------------------------------------------------------------------|
| B00–B02   | Workspace/router/health; status + JSON qua in-process request               |
| B03       | Error envelope: invalid JSON/path/query, 404/405/415/413 và 422             |
| B04       | SQLite tempfile/migrations/pool; FK/CHECK/UNIQUE thật sự enforce            |
| B05       | Category DTO: trim, blank/length/unknown fields                             |
| B06       | POST: 201, generated ID, persistence, duplicate 409, failure không thêm row |
| B07       | GET detail/list: 404, pagination/total/order ổn định                        |
| B08       | PUT: giữ ID/created_at, sửa dữ liệu, invalid/duplicate không mutation       |
| B09       | DELETE: 204 empty body, repeat/missing 404                                  |
| B10–B12   | Product DTO/SKU/price/status + create/read/update/delete                    |
| B13       | FK Category/Product; delete referenced parent 409                           |
| B14       | Search/filter/pagination, escaping %, _, !, dữ liệu nhiều trang             |
| B15       | OpenAPI/Swagger, unique operation IDs và đúng query parameter location      |
| B16       | Config/logging/startup/shutdown, database sống sau reopen                   |
| B17       | Regression, README/smoke và ghi evidence có phạm vi                         |

E01–E08 mở rộng Brand/Tag, Customer/Address, Warehouse, Inventory, Order,
confirm/cancel, concurrency và schema upgrade. Source đã có implementation;
không ghi đè router thành stub hoặc chạy lại scaffold theo bài học cũ.

Bài học SQLite dùng backend tường minh vì API hiện mặc định PostgreSQL:

```sh
cargo test --locked -p catalog-api --no-default-features --features sqlite,lab --test categories
cargo test --locked -p catalog-api --no-default-features --features sqlite,lab --test products
cargo test --locked -p rust-simple
cargo test --doc -p rust-simple
cargo doc --no-deps -p rust-simple
```

Source SQLite ở `apps/catalog-api/src/v1/`, PostgreSQL ở `src/v2/`, dùng chung ở
`src/shared/`. Khi test CRUD, assert status + body + state DB, input khác nhau,
rollback và replay. “query_as runtime” không phải compile-time SQL validation;
chỉ chuyển sang SQLx macros khi đã có kế hoạch metadata/offline/CI phù hợp.

## Performance

Search CLI dùng BufReader/tái sử dụng buffer và ghi match ngay; RAM phụ thuộc
buffer/dòng dài nhất thay vì toàn file, nhưng có thể xuất kết quả trước lỗi đọc
phía sau. Unicode giữ lowercase semantics. HTTP examples dùng bounded header
buffer và borrowed stream, stdout dùng buffering nhưng prompt vẫn flush.

Benchmark local rustc 1.98.1: ASCII ignore-case 8192 dòng **245.27→203.10 µs**;
Unicode gần như không đổi; file nhỏ mọi dòng match **272.33→290.99 µs** (chậm hơn).
Peak RSS workload search 66.25 MiB **69,944→2,176 KiB**; không suy ra mọi input đều
cải thiện tương tự. `cargo bench --bench performance` tái lập microbenchmarks;
network throughput cần phép đo riêng.
