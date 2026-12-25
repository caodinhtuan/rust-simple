# Catalog API - Backend Guide

Cấu hình, kiến trúc, database, nghiệp vụ, import/reset, SQL và trạng thái toàn project.
Chạy lệnh từ repo root. Hướng dẫn nhanh: [API README](../apps/catalog-api/README.md).

[Docs](README.md) · [API](api.md) · [Web](web.md) · [Learning Rust](learning-rust.md)

## Contents

- [Setup and Run](#setup-and-run)
- [Catalog API](#catalog-api)
- [Database and Business Rules](#database-and-business-rules)
- [PostgreSQL and Data Import](#postgresql-and-data-import)
- [Database Reset and Demo Seed](#database-reset-and-demo-seed)
- [Query Optimization](#query-optimization)
- [Dependency Audit](#dependency-audit)
- [Project Status and Production Backlog](#project-status-and-production-backlog)

## Setup and Run

Cần Rust stable, Node.js/pnpm, Trunk và PostgreSQL nếu chạy v2.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
pnpm --dir apps/catalog-web install --frozen-lockfile
test -f apps/catalog-api/.env || cp apps/catalog-api/.env.example apps/catalog-api/.env
test -f apps/catalog-web/.env || cp apps/catalog-web/.env.example apps/catalog-web/.env
```

Sửa `apps/catalog-api/.env` (file mẫu đang dùng URL SQLite):

```dotenv
BIND_ADDR=127.0.0.1:3000
DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog?schema=public
CORS_ALLOWED_ORIGIN=http://127.0.0.1:8080,http://localhost:8080
LOG_DIR=logs/api
RUST_LOG=info
```

Trong `apps/catalog-web/.env`: `CATALOG_API_URL=http://127.0.0.1:3000`.
API origin được nhúng lúc build; thay origin cần build lại Web và khớp CORS API.
Biến môi trường ưu tiên hơn dotenv. Startup API tự migrate; Ctrl-C shutdown graceful.

```sh
make dev       # API PostgreSQL debug + web + CSS watch
make dev LAB=1 # Bật learning routes + các trang lab

make build        # Build API và Web lab release
make help
```

Health: `/health`; Swagger: `/docs/`; OpenAPI: `/api-docs/openapi.json`.
API ghi mặc định vào `logs/api/YYYY-MM-DD/log-api` ở gốc repo, theo ngày UTC. `LOG_DIR` hỗ trợ cả đường dẫn tương đối từ gốc repo và đường dẫn tuyệt đối.
`make api API_VERSIONS=v1` chọn riêng v1; đường dẫn SQLite tương
đối tính từ repo root. Đổi URL không đổi driver đã compile.

## Catalog API

### Thành phần

API là Axum + SQLx, một process có thể chạy cả SQLite v1 và PostgreSQL v2.
Cargo features `sqlite` và `postgres` quyết định engine có trong binary.
`API_ENABLED_VERSIONS` chọn
version bật lúc startup. `/api/v1/*` dùng source v1/pool SQLite;
`/api/v2/*` dùng source v2/pool PostgreSQL. Feature `lab` độc lập.
Shared SQL được instantiate theo engine để giữ pool/transaction đúng kiểu.

| Source trong `apps/catalog-api/`    | Trách nhiệm                                                           |
|-------------------------------------|-----------------------------------------------------------------------|
| `src/main.rs`, `src/bin/support.rs` | Chọn backend, dotenv/logging, startup và shutdown                     |
| `src/lib.rs`                        | Public exports và kiểm tra feature                                    |
| `src/shared/`                       | Error contract, pagination, read models, validation, server, learning |
| `src/v1/`                           | SQLite routes/handlers/repositories/config/seeder                     |
| `src/v2/`                           | PostgreSQL composition root và implementation tương ứng               |
| `migrations/v1/`, `migrations/v2/`  | Migration riêng từng DB; giữ nguyên migration đã áp dụng              |
| `tests/`                            | Integration/contract tests theo domain và backend                     |
| `tools/catalog-import/` ở repo root | Công cụ snapshot import, tách khỏi API runtime                        |

Handler đọc extractor → validate → gọi repository/transaction → map lỗi thành HTTP.
Category có repository port dùng chung; không coi toàn bộ resource đã được chuyển
sang domain/application ports. SQL và transaction semantics vẫn riêng theo DB.

### API và dữ liệu đọc

Nguồn payload/filter chính xác là Swagger `/docs/` và `/api-docs/openapi.json`.
CRUD có Category, Product, Brand, Tag, Customer/Address và Warehouse; nghiệp vụ
có Product Tags, Inventory và Orders. Xem quan hệ/invariant trong [database](#database-and-business-rules).

- List hỗ trợ page/filter/search và thứ tự có ID để ổn định giữa các lần đọc.
  Thông thường `page=1`, `per_page=20`, tối đa 100; dùng metadata server trả về.
- `/api/v1/lookups/{resource}` tìm kiếm/phân trang quan hệ, hydrate selected IDs;
  `count=false` dùng `has_more`, không trả total giả. Address giữ điều kiện customer.
- `/api/v1/dashboard/summary` tổng hợp từ SQL; không cộng các trang trên frontend.
- Inventory balances/movements phân trang riêng; tổng tồn tính trên toàn kho.
  `GET /api/v1/warehouses/{id}/inventory?product_id=123` lọc số dư và tổng tồn
  theo một sản phẩm, không phụ thuộc trang đang xem. ID sản phẩm phải dương;
  chưa có số dư trong kho trả danh sách rỗng và tổng 0.

### Lỗi và retry

Response lỗi dùng envelope `error` với code/message; validation có field errors
để frontend giữ input và hiển thị inline. Không trả SQL, connection string hoặc
đường dẫn nội bộ cho client. Chi tiết variants nằm ở
[`shared/error.rs`](../apps/catalog-api/src/shared/error.rs).

| Trường hợp                                                             | Kết quả                  |
|------------------------------------------------------------------------|--------------------------|
| Input/field không hợp lệ                                               | 422; field errors khi có |
| Không tìm thấy entity                                                  | 404                      |
| UNIQUE/FK theo operation, state/stock conflict                         | 409                      |
| SQLite BUSY/LOCKED; PostgreSQL serialization/deadlock/lock unavailable | 503, lỗi DB tạm thời     |
| Lỗi DB không phân loại được                                            | 500, log nội bộ          |

Mapper nằm ở `src/v1/db_error.rs` và `src/v2/db_error.rs`; không đổi mọi SQL error
thành conflict. Validation và business error phải dùng variant đúng ngữ nghĩa.
Không retry mutation tự động: order create chưa có idempotency chung. Inventory
adjustment và order confirm/cancel có contract replay riêng trong [database](#database-and-business-rules).

### Runtime và ranh giới

API đọc `apps/catalog-api/.env`, biến terminal ưu tiên hơn. Startup tự migrate,
CORS dùng allowlist origin cụ thể, Ctrl-C shutdown graceful. Logs theo UTC day;
`LOG_DIR`/`RUST_LOG` cấu hình output/filter. `/health` không thay thế DB readiness
cho triển khai production. Bản build không `lab` bỏ learning endpoints.

## Database and Business Rules

### Chỉnh sửa sản phẩm trong đơn nháp

`PUT /api/v1/orders/{id}/items` nhận `{"items":[{"product_id":1,"quantity":2}]}`
và thay toàn bộ danh sách sản phẩm trong một transaction (cả SQLite v1 và PostgreSQL v2).
Đơn phải còn `draft`; `confirmed`/`cancelled` trả `409 invalid_order_state`.
Giữ 1–100 sản phẩm không trùng nhau, số lượng nguyên 1–10.000; sản phẩm thêm mới
phải tồn tại và active. API giữ snapshot tên/SKU/giá của sản phẩm còn trong đơn,
lấy giá catalog cho sản phẩm mới và tính lại tổng VND bằng phép toán kiểm tra overflow.
Lỗi validation trả 422 và không lưu một phần dữ liệu. Không thay đổi tồn kho khi sửa nháp.
PostgreSQL khóa hàng order bằng `FOR UPDATE`; SQLite bắt đầu bằng `BEGIN IMMEDIATE`
để việc chỉnh sửa không xen ngang confirm/cancel. Endpoint xuất hiện trong Swagger.

Schema hiện tại có **12 bảng nghiệp vụ**, thêm `demo_seed_orders` cho metadata seed
và bảng lịch sử migration của SQLx. PostgreSQL là backend mặc định; SQLite có
migration riêng. Nguồn chính là [v2 migrations](../apps/catalog-api/migrations/v2)
và [v1 migrations](../apps/catalog-api/migrations/v1).

### Quan hệ và dữ liệu

```mermaid
erDiagram
    categories ||--o{ products: groups
    brands o|--o{ products: brands
    products ||--o{ product_tags: has
    tags ||--o{ product_tags: labels
    customers ||--o{ customer_addresses: owns
    customers ||--o{ orders: places
    warehouses ||--o{ orders: fulfills
    orders ||--|{ order_items: contains
    products ||--o{ order_items: references
    warehouses ||--o{ inventory_balances: stores
    products ||--o{ inventory_balances: stocked
    inventory_balances ||--o{ inventory_movements: records
    orders o|--o{ inventory_movements: causes
```

| Bảng                  | Nội dung/ràng buộc chính                                                                          |
|-----------------------|---------------------------------------------------------------------------------------------------|
| `categories`          | Name, description; name unique                                                                    |
| `brands`, `tags`      | Name; unique không phân biệt case                                                                 |
| `products`            | Category bắt buộc, Brand tùy chọn; SKU uppercase unique; giá VND nguyên không âm; active/inactive |
| `product_tags`        | Composite PK product/tag; thay toàn bộ assignments trong transaction                              |
| `customers`           | Full name, email chuẩn hóa/unique, active/inactive                                                |
| `customer_addresses`  | Recipient, phone, address, city; thuộc đúng một customer                                          |
| `warehouses`          | Code uppercase unique, name, active/inactive                                                      |
| `inventory_balances`  | PK warehouse/product, quantity nguyên không âm                                                    |
| `inventory_movements` | Delta khác 0, kind, order tùy chọn, idempotency key; composite FK tới balance                     |
| `orders`              | Customer/warehouse, status, total VND và shipping snapshot                                        |
| `order_items`         | Product, SKU/name/price snapshot, quantity; unique order/product                                  |

ID/FK dương; entity timestamps là UTC text trong schema hiện tại. Tiền/tồn kho
là integer i64; tính toán dùng checked arithmetic. Phone là text để giữ `+` và
số 0 đầu. Validation length/enum/ASCII rules nằm trong DTO/validators và CHECK
constraints; xem OpenAPI cho request hiện hành.

### Ownership và xóa dữ liệu

Address phải thuộc customer trong URL/request, không chỉ tồn tại. Đây là kiểm tra
quan hệ dữ liệu; app chưa có authentication/authorization theo user.

| Quan hệ                           | Khi xóa parent                                     |
|-----------------------------------|----------------------------------------------------|
| Category/Brand → Product          | RESTRICT                                           |
| Product/Tag → product_tags        | CASCADE liên kết                                   |
| Customer → Address                | CASCADE nếu các quan hệ khác cho phép xóa customer |
| Customer/Warehouse → Order        | RESTRICT                                           |
| Product → Order Item hoặc Balance | RESTRICT                                           |
| Balance → Movement                | RESTRICT                                           |
| Order → Item/Movement             | Không có API hard delete Order                     |

Đổi/xóa Address hoặc Product không sửa snapshot trong đơn cũ. Product có lịch sử
không hard delete được; dùng trạng thái inactive khi phù hợp.

### Order lifecycle

```text
create → draft → confirmed → cancelled
           └──────────────→ cancelled
```

1. Create nhận customer/warehouse/address và 1..100 items, mỗi product một dòng;
   quantity 1..10000. Server đọc giá, chụp shipping/product snapshot và tính total.
   Insert header/items trong cùng transaction, lỗi rollback toàn bộ. Draft chưa
   giữ hoặc trừ tồn kho; không tự retry POST tạo đơn.
2. Confirm kiểm tra lại Customer/Warehouse/Product active; trừ từng balance có
   điều kiện đủ tồn, ghi movement âm và đổi status trong cùng transaction.
   Thiếu hàng trả 409, rollback; đơn vẫn draft.
3. Cancel draft chỉ đổi state. Cancel confirmed hoàn đúng số lượng, ghi movement
   dương và đổi state trong một transaction. Nếu cộng trả vượt i64, trả 409
   `inventory_capacity_exceeded`, rollback; đơn vẫn confirmed.
4. Confirm lại confirmed/cancel lại cancelled trả trạng thái hiện tại, không thêm
   movement. Confirm cancelled trả 409. Kiểm tra replay trước active validation.

Không có API sửa item draft hoặc PUT status tùy ý. Chưa có payment/shipment,
stock reservation hoặc repricing lúc confirm.

### Inventory, concurrency và truy vấn

Adjustment dùng `idempotency_key`: replay cùng nội dung không cộng tồn lần hai;
key cũ với nội dung khác là conflict. Balance và movement ghi cùng transaction.
Balance chưa có được đọc như tồn 0; adjustment dương đầu tiên tạo balance.

SQLite có một writer; PostgreSQL dùng locking/conditional updates theo backend.
Không chia query của một use case ra connection ngoài transaction. Tests kiểm
tra concurrency, stock không âm, ledger, replay và rollback trên DB disposable.

Orders và movements có index theo filter/sort. Balances/count/sum dùng cùng
snapshot; tổng không tính từ trang UI. Xem [optimization](web.md#optimization)
cho query plans và giới hạn benchmark. Không sửa migration đã áp dụng.

## PostgreSQL and Data Import

[API README](../apps/catalog-api/README.md) giữ cấu hình và lệnh chạy local.
API mặc định compile cả hai engine. Runtime dùng DATABASE_URL_V1 và DATABASE_URL_V2 riêng; PostgreSQL phục vụ
`/api/v2/`.

### Chọn backend

```sh
make api          # dual + lab, đọc URL riêng trong apps/catalog-api/.env
make api API_VERSIONS=v1 # v1 + lab, đọc DATABASE_URL_V1
make build              # API + Web release
make test               # Root + API engines + Web native tests
```

`src/v1` và `src/v2` sở hữu SQL/config/migrations riêng; `shared` chứa phần dùng
chung. Hai engine có thể compile đồng thời; chọn `lab` riêng theo loại deployment. PostgreSQL `schema=...` trong
URL được chuyển thành search_path. Startup tự chạy migration của backend đã chọn.

### Test PostgreSQL

Chỉ dùng database disposable; user test cần quyền tạo schema. Tests tạo schema
riêng và dọn schema của chúng, không dùng database dev để thử reset/import.

```sh
CATALOG_V2_TEST_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_test make test-v2-db
CATALOG_V2_IMPORT_TEST_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_test cargo test --locked -p catalog-import --test snapshot_import -- --ignored
```

Kết quả lịch sử và giới hạn xem [project status](#project-status-and-production-backlog).

### Import snapshot SQLite → PostgreSQL

Công cụ [`tools/catalog-import`](../tools/catalog-import) mở snapshot read-only,
kiểm tra integrity/FK, migrate target v2, từ chối target đã có dữ liệu và copy
12 bảng nghiệp vụ cùng metadata demo nếu có. Import dùng transaction, kiểm tra
row counts, FK, ledger/order totals và chỉnh identity sequences; lỗi rollback.
Schema migrations xảy ra trước data import, nên rollback data không đồng nghĩa
hoàn tác DDL/migration đã chạy. Không có tùy chọn ghi đè target.

```sh
CATALOG_V2_IMPORT_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_import \
  cargo run --locked -p catalog-import -- --sqlite-snapshot /absolute/path/catalog-snapshot.db
```

Định danh target bằng biến `CATALOG_V2_IMPORT_DATABASE_URL`; nếu thiếu, CLI fallback
`DATABASE_URL` từ môi trường/API dotenv. Luôn kiểm tra target trước khi chạy.

### Cutover và rollback

Trước khi dùng dữ liệu thật: dừng ghi vào SQLite, tạo snapshot/backup nhất quán,
kiểm tra row counts/FK, diễn tập import vào target riêng và smoke business flows
trên v2. Sau đó mới chuyển API URL/config, theo dõi writes và giữ backup có retention.

Không có đồng bộ hai chiều hoặc dual-write. Chạy lại binary SQLite không đưa
writes mới từ PostgreSQL về SQLite. Rollback phải xử lý dữ liệu phát sinh và
migration cụ thể; production cutover/restore chưa được nghiệm thu.

## Database Reset and Demo Seed

### Phạm vi

`reset_data` xóa dữ liệu trong 13 bảng Catalog, gồm business data và metadata
seed. PostgreSQL dùng `TRUNCATE … RESTART IDENTITY RESTRICT` trong transaction;
SQLite dùng `BEGIN IMMEDIATE`, DELETE theo thứ tự FK, không tắt foreign keys.
SQLite hiện dùng `INTEGER PRIMARY KEY` không AUTOINCREMENT; sau khi bảng rỗng,
implicit ID tiếp theo là 1. PostgreSQL identity sequences khởi động lại từ 1.

Các bảng: `inventory_movements`, `demo_seed_orders`, `order_items`, `orders`,
`inventory_balances`, `product_tags`, `customer_addresses`, `products`,
`warehouses`, `customers`, `tags`, `brands`, `categories`.

Reset xóa cả idempotency keys và seed ownership, nên có thể seed lại từ đầu.
Không thực hiện confirm/cancel ngược từng order; dữ liệu của toàn hệ thống
Catalog được xóa cùng một transaction. Nếu bất kỳ bước nào lỗi, toàn bộ reset
rollback. Không dùng CASCADE để tránh xóa dữ liệu ngoài Catalog; FK từ bảng khác
tham chiếu Catalog sẽ làm reset fail.

Giữ nguyên schema, indexes, constraints, `_sqlx_migrations` và bảng ngoài Catalog.
Đây là reset dữ liệu + ID, không phải drop database hay migrate fresh. Lệnh
không tự migrate DB cũ/missing tables, không tự seed và không tạo SQLite file mới.

### Chạy local

Dừng API/seeder đang chạy trước reset. Chạy từ repository root; CLI đọc cùng
`apps/catalog-api/.env` như API. Output cho biết đường dẫn SQLite hoặc
host/port/database/schema PostgreSQL, không in username/password.

```sh
# PostgreSQL v2 mặc định
make db-reset                 # Chỉ SELECT count trên từng bảng
make db-reset CONFIRM=yes     # Thực sự xóa dữ liệu và reset ID
make db-seed                  # Tùy chọn seed lại 100 records/object
make api                     # Khởi động API trở lại

# SQLite v1
make db-reset-v1
make db-reset-v1 CONFIRM=yes
make db-seed-v1
make api API_VERSIONS=v1
```

Ghi đè DB cho một lần chạy bằng biến môi trường:

```sh
DATABASE_URL_V2='postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_local?schema=public' make db-reset
DATABASE_URL_V2='postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_local?schema=public' make db-reset CONFIRM=yes

DATABASE_URL_V1=sqlite:///tmp/catalog-local.sqlite make db-reset-v1
DATABASE_URL_V1=sqlite:///tmp/catalog-local.sqlite make db-reset-v1 CONFIRM=yes
```

Không thay URL giữa bước xem trước/reset nếu muốn tác động đúng DB đã kiểm tra.
PostgreSQL chỉ reset trong schema được chọn qua `?schema=` (mặc định `public`).
Không đổi feature v1/v2 theo URL tự động; chọn đúng target Make.
Khi PostgreSQL không lấy được lock trong 5 giây, reset thất bại thay vì chờ mãi.
Các chương trình ghi dữ liệu khác phải dừng để DB không được ghi thêm sau commit.

Không thêm `CONFIRM=yes` thì không có thao tác xóa. Tương đương CLI:

```sh
cargo run --locked -p catalog-api --no-default-features --features postgres --bin reset_data -- --help
cargo run --locked -p catalog-api --no-default-features --features postgres --bin reset_data
cargo run --locked -p catalog-api --no-default-features --features postgres --bin reset_data -- --yes
```

Reset DB không xóa state browser: reload trang sau reset; lookup cache trong tab
hiện tại có TTL 30 giây. LocalStorage theme/locale, log files, BDD artifacts và
build outputs không thuộc DB nên vẫn còn.

### Kiểm chứng

Chỉ kiểm tra trên DB disposable; chưa reset DB dev của Tuấn.

- SQLite contract PASS: 13 bảng đều có dữ liệu trước reset; xem trước không đổi
  count; external FK gây lỗi và rollback; reset bảng rỗng lặp lại được; migration
  history/bảng ngoài Catalog còn nguyên; IDs về 1; seed lại đủ và idempotent.
- SQLite CLI smoke PASS: help/argument lỗi, DB chưa có không bị tạo mới,
  preview giữ dữ liệu, `--yes` xóa đủ 13 bảng và seed lại được. Evidence:
  `/tmp/catalog-reset-sqlite.9obdf85b/`.
- Clippy `-D warnings` cả v1/v2 PASS.
- Full contract SQLite v1: **6/6 PASS**; `/tmp/catalog-reset-contract-v1.log`.
- PostgreSQL v2 contract: **6/6 PASS**, gồm external FK rollback và identity
  restart. CLI preview/reset/reseed PASS trên cluster riêng port 55469; cluster
  đã dừng sau test. Evidence `/tmp/catalog-reset-pg.NMxIf1iz/` và
  `/tmp/catalog-reset-postgres-smoke.log`.
- Format, documentation links và `git diff --check` PASS.

```sh
cargo test --locked -p catalog-api --no-default-features --features sqlite --test api_contract_v1
CATALOG_V2_TEST_DATABASE_URL=postgresql://USER@127.0.0.1:PORT/catalog_test cargo test --locked -p catalog-api --no-default-features --features postgres --test api_contract_v2 -- --ignored
```

## Query Optimization

Release/render measurements xem [Web optimization](web.md#optimization).

### Số đo SQL local - 06/11

PostgreSQL disposable, 50.000 orders/250 customers, một lượt warm-cache
EXPLAIN ANALYZE/BUFFERS; không kiểm soát cache/order nên không suy ra tỷ lệ
cải thiện HTTP production. Index tăng storage và chi phí ghi.

| Query                       | Trước (ms) | Sau (ms) | Quan sát                           |
|-----------------------------|-----------:|---------:|------------------------------------|
| List LIMIT 20 OFFSET 2000   |     53.218 |    1.124 | Index Scan, bỏ Sort                |
| Status LIMIT 20 OFFSET 2000 |     20.198 |    1.331 | Index Scan, bỏ Sort                |
| Customer LIMIT 20           |      1.658 |    0.156 | Index Scan                         |
| COUNT status                |      5.682 |    6.154 | Seq Scan; chưa chứng minh tăng tốc |

Row lookup benchmark gồm build index + clone row, median 7 samples: 20/100/150
rows lần lượt **3.177/31.600/62.854 µs → 3.014/14.748/22.355 µs**. Không bao gồm
reactive scheduler/DOM/layout/network, không suy thành phần trăm render nhanh hơn.

## Dependency Audit

Audit local **16/11/2026**, cargo-deny 0.20.2 với advisory database hiện tại.
Kiểm tra cả root/API/importer và workspace Web.

| Workspace             | Advisories                      | Bans | Licenses | Sources |
|-----------------------|---------------------------------|------|----------|---------|
| Root + API + importer | PASS                            | PASS | PASS     | PASS    |
| Catalog Web           | PASS (paste transitive warning) | PASS | PASS     | PASS    |

`libsqlite3-sys` đã được nâng lên 0.39.1. Vì crates.io SQLx 0.9.0 chưa cho phép
phiên bản đã vá, workspace áp dụng bản vá tối thiểu cho `sqlx-sqlite` trong
[`patches/sqlx-sqlite`](../patches/sqlx-sqlite), chỉ nới giới hạn phiên bản
`libsqlite3-sys` lên `<0.40.0`. `paste 1.0.15` là dependency transitive của
Leptos có finding unmaintained. Cấu hình yêu cầu package không được duy trì nếu
là dependency trực tiếp; dependency bắc cầu vẫn hiện warning để theo dõi.
Duplicate versions cũng chỉ là warning theo policy.

Packages ứng dụng nội bộ được đánh dấu `publish = false` và bỏ qua trong license
check; không khai báo license phân phối chưa được chọn. `Zlib`, `CC0-1.0` và
`Unicode-3.0` đã được allow theo dependency hiện tại. `BSL-1.0` là Boost Software
License 1.0 của dependency `xxhash-rust` và cũng đã được allow.

GitHub Actions chạy hai lệnh audit trong workflow
[`dependency-audit.yml`](../.github/workflows/dependency-audit.yml) cho workspace
root/API/importer và workspace Catalog Web. Workflow chạy khi Cargo manifest,
lockfile hoặc `deny.toml` thay đổi, đồng thời có thể chạy thủ công.

Có thể chạy lại tại máy bằng hai lệnh:

```sh
cargo deny --manifest-path Cargo.toml --workspace --all-features --locked --config deny.toml check
cargo deny --manifest-path apps/catalog-web/Cargo.toml --workspace --all-features --locked --config deny.toml check
```

Chạy cả hai kể cả lệnh đầu fail. `--all-features` ở đây phân tích dependency;
API hỗ trợ dual features; chọn `lab` có chủ đích khi compile/test. `deny.toml` giữ
advisory ignores rỗng, unknown sources deny; không tắt checks để che lỗi.

## Project Status and Production Backlog

Rà soát lại ngày **2026-11-12**, source base `f6641f5`. Đã đối chiếu code,
workflow và log local, chạy lại browser BDD và checks cho patch hiện tại. DB
integration, dependency audit và Sonar không chạy lại trong đợt này. Các kết quả
dưới là evidence theo thời điểm,
không phải chứng nhận patch hiện tại hoặc production.

### Đã có trong code

- API Axum/SQLx với v2/PostgreSQL mặc định, v1/SQLite chọn riêng; `lab` độc lập.
- Catalog/Customer/Address/Warehouse CRUD, Product Tags, inventory ledger,
  order draft/confirm/cancel, constraints/replay/rollback và demo seeder/reset.
- Web Leptos: shared CRUD routes, remote lookups, typed models, scoped reads,
  abort/timeout/Retry, SQL dashboard, locale/theme, responsive shell và admin build.
- BDD serial/disposable, Make shortcuts, async Slow Motion và log repo-root
  `logs/test-catalog-bdd/`. Tiêu đề tab không dùng raw ID `invalid`.
- SQL/read/render optimizations P1–P6 và frontend O00–O07 có local evidence;
  không suy ra hiệu năng production hoặc toàn bộ architecture ports đã hoàn tất.

### Evidence gần nhất được ghi nhận

| Đợt                  | Kết quả                                                                                    | Giới hạn                                                            |
|----------------------|--------------------------------------------------------------------------------------------|---------------------------------------------------------------------|
| 06/11 optimization   | Admin 59 scenarios/254 steps PASS; PostgreSQL contract 5 + integration 5 + importer 2 PASS | Snapshot trước đợt reset/BDD mới                                    |
| 06/11 full lab       | 59/60 scenarios; lookup timing được sửa và targeted 1/1 PASS                               | Chưa full rerun sau sửa timing                                      |
| 06/11 Product headed | 5/7 scenarios, hai WaitTimeout                                                             | Chưa có lượt headed xanh thay thế                                   |
| Reset DB             | SQLite/PostgreSQL contracts 6/6 mỗi backend, CLI reset/reseed PASS                         | DB disposable; xem [report reset](#database-reset-and-demo-seed)    |
| 09/11 Slow Motion    | 27 Web native + 4 delay tests PASS, BDD Categories 1 scenario/9 steps PASS                 | Smoke một feature; không full suites                                |
| 09/11 browser title  | CRUD errors + async reads: 19 scenarios/67 steps PASS; WASM/Clippy PASS                    | Targeted headless; không full admin/lab                             |
| 09/11 repo-root log  | Path resolution 6 cases + startup/error logging từ ngoài repo PASS                         | Không chạy browser cho thay đổi đường dẫn                           |
| 10/11 full lab       | 61 scenarios/265 steps PASS, exit 0 (`run.J3NaADkb`)                                       | Trước các chỉnh sửa inventory/dev mới hơn; không thay admin release |
| 10/11 inventory      | 3 scenarios/20 steps PASS, exit 0 (`run.Md16cJKe`), sau các lượt inventory fail            | Targeted; cần full suite trên patch chốt                            |
| 10/11 Sonar          | Quality Gate OK, duplication 0 dòng/0 block, issues 0 (`logs/sonar/results.json`)          | Snapshot local; coverage vẫn chưa đo                                |
| 12/11 full lab       | 62 scenarios/274 steps PASS, exit 0 (`run.Pt9TTdUe`)                                       | Local headless, SQLite disposable; không thay hosted CI/headed      |
| 12/11 checks         | `make check`, `make check LAB=0`, 30 Web unit + 4 BDD delay tests PASS                     | Full format còn lệch sẵn ở `pages/orders/item_quantity.rs`          |
| 12/11 dev lab        | Web khởi động, Source tự publish ví dụ Rust thêm/xóa; Ctrl+C dừng watcher                  | Chạy `API=0`; không khởi động/migrate PostgreSQL dev                |

Số liệu optimization chi tiết ở [optimization](web.md#optimization); report dependency
ngày 04/11 vẫn có findings; không gọi dependency audit hiện tại xanh.
Các đường dẫn artifact `/tmp/...` là lịch sử và có thể đã bị dọn.

### Backlog còn mở

- Invoice cho Orders mới ở mức [kế hoạch review](orders/invoice-plan.md), chưa có
  route/view/print/PDF trong source.
- Recheck Product headed timeout và xác minh GitHub Actions sau bản sửa BDD;
  kết quả local headless không thay nghiệm thu headed/hosted.
- Sửa format sẵn có ở `apps/catalog-web/src/pages/orders/item_quantity.rs` trước
  khi gọi `make pre-push` xanh toàn bộ.
- Nghiệm thu screen reader nghe thủ công, locale/theme và thiết bị mobile thật;
  Orca speech-generation/AX smoke không đóng gate này.
- Dependency/license findings còn lại trong [audit](#dependency-audit).
- Auth/RBAC server + UI, bảo vệ learning execution/Swagger, HTTPS/proxy và limits.
- Deploy/process supervision, DB readiness, migration/cutover rollback, backup/restore
  drill, retention, request correlation, metrics/alerts.
- Workflow đã bật push/PR và manual dispatch với matrix lab/admin; cần xác minh
  hosted run thật. Public hosting/CDN và staging/production vẫn chưa nghiệm thu.

## Runtime API version routing

[Plan và evidence](api/version-routing-plan.md) mô tả các phase và giới hạn kiểm chứng.
Xem [API README](../apps/catalog-api/README.md) cho cấu hình hai URL, capabilities,
readiness/Swagger theo version và lệnh seed/reset chọn một target.
Frontend version selector chỉ chọn prefix, không truyền credentials/database URL.
Không đồng bộ dữ liệu hoặc tự chuyển request sang engine khác khi một DB lỗi.
