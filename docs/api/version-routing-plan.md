# Kế hoạch định tuyến API v1/v2 và cấu hình frontend

**Ngày:** 2026-11-12  
**Trạng thái:** Registry, dual routing và runtime resolve đã triển khai. Xem mục nghiệm thu để biết kết quả từng cấu hình.
**Mục tiêu:** một API process nhận prefix và gọi đúng implementation, dùng pool database tương ứng; mỗi frontend build
dùng version được cấu hình trong `apps/catalog-web/.env`.

## 1. Hiện trạng đã đối chiếu source

- Cargo features `sqlite`, `postgres` và `lab` độc lập với HTTP version. API mặc định hỗ trợ cả hai engine.
- `runtime/registry.rs` khai báo metadata, backend và constructor của từng HTTP contract. `runtime/backends.rs`
  giữ một pool theo engine. Runtime mount những version được bật có backend sẵn sàng.
- Web nhúng `CATALOG_API_VERSION` làm version ưu tiên. Khi chạy, `/api/versions/resolve` chọn version hiệu lực.
- BDD có runner `v1`, `v2`, `v1,v2`, SQLite disposable và PostgreSQL schema tạo riêng theo run.

## 2. Thiết kế đích

| Request                            | Router/source            | Database                                 |
|------------------------------------|--------------------------|------------------------------------------|
| `/api/v1/*`                        | `src/v1/`                | SQLite pool                              |
| `/api/v2/*`                        | `src/v2/`                | PostgreSQL pool                          |
| `/health`                          | Composition root         | Liveness của process                     |
| `/api/versions`                    | Composition root         | Danh sách version bật, backend và prefix |
| `/api/v1/health`, `/api/v2/health` | Router version tương ứng | Readiness của pool tương ứng             |
| `/docs/v1/`, `/docs/v2/`           | Swagger theo version     | OpenAPI đúng version                     |

```text
Frontend: build với version v1 hoặc v2 đã cấu hình
    │
    ├── /api/v1/products → v1 handler → SQLite repository → SQLite
    └── /api/v2/products → v2 handler → PostgreSQL repository → PostgreSQL
```

Runtime merge Axum router đã gắn state theo descriptor. URL nghiệp vụ và Swagger giữ prefix tại module HTTP contract.
Mỗi subrouter giữ state với pool đúng kiểu.

Quy ước đích: v1 là SQLite, v2 là PostgreSQL. DTO nghiệp vụ và validation chung vẫn tái sử dụng được; SQL, transaction
và migrations thuộc từng backend. Không đưa toàn bộ query vào SQLx `Any` chỉ để tránh tách code.

### Cấu hình server

Cấu hình API:

```dotenv
API_ENABLED_VERSIONS=v1,v2
DATABASE_URL_V1=sqlite://data/catalog-v1.db
DATABASE_URL_V2=postgresql://USER:PASSWORD@HOST:5432/catalog
DATABASE_SCHEMA_V2=public
BIND_ADDR=127.0.0.1:4000
CORS_ALLOWED_ORIGIN=http://127.0.0.1:8080,http://localhost:8080
```

- Compile hỗ trợ cả hai engine cho workflow mặc định; vẫn giữ build một engine cho môi trường chỉ cần một version.
- Runtime `API_ENABLED_VERSIONS` chọn tập version bật trong binary đã compile. Cấu hình yêu cầu version chưa compile
  phải báo lỗi rõ ràng.
- Chỉ connect/migrate database của version được bật, thực hiện một lần trước khi nhận request. Không migrate theo từng
  request.
- Lỗi cấu hình hoặc migration làm startup thất bại và đóng pool đã mở. Connect timeout hoặc I/O làm các version
  dùng pool đó không được mount cho đến khi API restart.
- PostgreSQL database phải tồn tại trước; migration tạo bảng/schema theo cơ chế được kiểm tra trong repo. Không tự tạo
  database production từ request.
- Version bị tắt hoặc không tồn tại trả 404 với error code rõ ràng; DB lỗi sau startup trả 503 cho readiness. Không
  chuyển request sang database khác.
- `DATABASE_URL` cũ chỉ giữ trong giai đoạn chuyển tiếp khi bật đúng một version, có thông báo deprecated. Bật cả hai
  yêu cầu biến riêng, tránh đoán target.
- Log version, engine, prefix và schema/path đã loại credentials; shutdown đóng tất cả pool.

### Version API trên web

- `CATALOG_API_VERSION` trong `apps/catalog-web/.env` chọn prefix `v1` hoặc `v2` và được nhúng lúc build; biến môi
  trường được truyền trực tiếp cho build có độ ưu tiên cao hơn file.
- Không có bộ chọn version, localStorage hay chuyển database khi đang chạy. Muốn đổi version, sửa cấu hình rồi build
  lại frontend.
- Frontend gọi `/api/versions/resolve` khi khởi động. Resolver thử version ưu tiên rồi đúng một version liền trước.
  Nếu cả hai không sẵn sàng, web báo lỗi. URL nghiệp vụ tường minh vẫn giữ đúng prefix.
- API request, readiness và link Swagger dùng version hiệu lực. Không cung cấp ô nhập database URL hoặc
  credentials trên frontend.
- Khi resolve lại ra version hiệu lực khác, web tải lại từ trang chủ để bỏ state của phiên cũ.

## 3. Tương thích và phạm vi dữ liệu

- Dữ liệu hai database độc lập. Không đồng bộ/replicate hay tự import SQLite sang PostgreSQL trong scope này.
- Chuyển backend PostgreSQL từ `/api/v1` sang `/api/v2` là thay đổi với client cũ. Cập nhật frontend, README, script và
  consumer đã biết cùng đợt.
- Không giữ alias `/api/v1` → PostgreSQL trong dual mode: prefix này thuộc SQLite. Nếu cần cửa sổ chuyển đổi, dùng
  deployment cũ tách biệt trước cutover.
- Không chỉnh lại migration SQL đã áp dụng chỉ để đổi route.
- `/docs/` có thể là trang chọn tài liệu; mỗi tài liệu version có path và operation ID riêng, không ghi đè Swagger
  state.
- Seed/reset lấy version và backend từ registry đã compile. Khi registry có nhiều version, cần chỉ định một
  `--version` trước khi connect. Version dùng chung backend dùng cùng cấu hình database của backend đó.
- Learning/Source/Performance vẫn phụ thuộc feature `lab`; kiểm tra endpoint/source asset nào cần version hóa, endpoint
  nào là static. Admin tiếp tục không expose learning routes.

## 4. Các phase triển khai

### Phase 1 - Cho phép hai implementation cùng compile

- [x] `lib.rs` cho phép sqlite/postgres compile riêng hoặc đồng thời và từ chối build không có storage engine. Binary composition root gọi runtime chung.
- [x] Đổi import nội bộ về đường dẫn module rõ ràng; không để v2 vô tình sử dụng alias root của v1.
- [x] Audit toàn bộ `cfg(feature = "v1"/"v2")`, gồm shared code, bins, tests và benches; không chỉ sửa các file đã nêu.
- [x] Tách wrapper theo backend cho shared SQL; dùng generic/trait khi hợp lý, giữ transaction/isolation riêng cho
  PostgreSQL. Không tạo hai định nghĩa trùng tên khi compile đồng thời.
- [x] Giữ single-engine entry points và alias tương thích hiện tại trong `lib.rs` cho test và caller cũ.
- [x] Seed/reset chọn database engine bằng binary feature riêng; không đi qua HTTP version resolver. Cần đối chiếu semantics CLI `--version` theo mục phase 5.
- [x] Kiểm tra compile/test cho v1-only, v2-only và dual; kiểm tra đầy đủ các binary.

**Điều kiện hoàn tất:** dual build không xung đột type/symbol; single-engine contract tests vẫn dùng đúng engine.

### Phase 2 - Composition root và routes theo version

- [x] Composition root gắn liveness, capabilities và middleware chung. Readiness và Swagger theo từng HTTP contract
  cùng prefix được đăng ký tại module version.
- [x] Mount v1 vào `/api/v1`, v2 vào `/api/v2`; lookup/dashboard/orders/inventory và learning routes đi đúng backend.
- [x] Runtime khởi tạo/migrate/shutdown pool cho version enabled và xử lý startup failure. Registry deduplicate backend trước khi mở pool.
- [x] Capabilities, resolver, readiness, JSON 404/405 và log requested/effective đã có. Cần bổ sung test rõ cho disabled prefix.
- [x] Cập nhật OpenAPI paths/operation IDs, Swagger và contract v2 sang prefix mới.
- [x] Test CRUD trùng ID ở hai DB, prefix không biết và prefix đã tắt trả 404.

**Điều kiện hoàn tất:** một process phục vụ hai prefix độc lập, dữ liệu viết qua một prefix không xuất hiện ở DB còn
lại.

### Phase 3 - Web resolve theo version ưu tiên lúc build

- [x] Build script nhúng `CATALOG_API_VERSION`; biến môi trường truyền trực tiếp được ưu tiên hơn file.
- [x] API URL helper, lookup, readiness và Swagger đọc version hiệu lực từ registry resolve. Các raw fetch trong BDD tiếp tục audit.
- [x] Web dùng resolver và báo lỗi khi cả version ưu tiên lẫn version liền trước không sẵn sàng.
- [x] Cập nhật dev/release/BDD build để chọn version rõ ràng qua `.env` hoặc biến môi trường.
- [x] Test riêng artifact cấu hình v1 và v2; đổi version yêu cầu build lại, không có runtime selector hay giá trị version
  lưu trong browser.

**Điều kiện hoàn tất:** mỗi artifact dùng một version ưu tiên đã nhúng và các request nghiệp vụ theo prefix hiệu lực.

### Phase 4 - Cucumber và môi trường disposable cho hai engine

- [x] Thêm tham số chọn backend test; phân biệt với `CATALOG_BDD_VARIANT=lab|admin` hiện có.
- [x] V1 BDD dùng SQLite disposable riêng từng run và lưu dưới logs.
- [x] V2 BDD dùng URL PostgreSQL test tường minh, schema duy nhất theo run và cleanup theo schema sở hữu.
- [x] Kiểm tra quyền tạo/drop schema trên DB test trước suite. Cleanup chỉ drop schema do run sở hữu sau khi đóng pool;
  nếu giữ để debug, ghi rõ target và lệnh cleanup. Giữ logs/artifacts kể cả khi cleanup lỗi.
- [x] Runner dual khởi chạy SQLite và PostgreSQL disposable trong một API process; mỗi frontend test build chọn một
  version cố định.
- [x] Parameterize fixtures/assertions theo version: URL API, fetch interception, mock response, health và Swagger.
  Fixture Cucumber setup qua HTTP; `CATALOG_BDD_SQLITE_PATH` chỉ phục vụ profile metrics v1.
- [x] Dữ liệu fixture vẫn prepare trong `Given`; không dùng demo seed toàn cục thay thế fixture của scenario.
- [x] Giữ tương thích FEATURE/GROUP/DELAY, headed/headless, lab/admin, logging và DB disposable. Headed đã kiểm tra wiring bằng dry-run.
- [x] Chạy cùng feature CRUD/lifecycle cho từng version bằng các frontend build riêng; không cần feature chuyển version
  lúc runtime.

**Điều kiện hoàn tất:** Cucumber v1, v2 và dual-server có evidence riêng, không đụng dữ liệu app.

### Phase 5 - Lệnh chạy, docs và nghiệm thu

- [x] Cập nhật Makefile, dev/release scripts, `.env.example`, app READMEs và `docs/api.md`, `docs/web.md`.
- [x] Ghi rõ lệnh chạy một version, cả hai version, seed/reset một DB và Cucumber theo version.
- [x] Cập nhật CI/check/clippy matrix; bật hai engine có chủ đích, kiểm tra `lab` riêng thay vì mặc định all-features.
- [x] Kiểm tra admin release với version ưu tiên từ biến build, Swagger, CORS và server health/readiness.
- [x] Ghi command, ngày, kết quả và giới hạn xác minh; PostgreSQL tests bị skip không được đánh dấu PASS.

Lệnh dev và BDD theo version (v2/dual BDD cần `CATALOG_V2_TEST_DATABASE_URL` disposable):

```bash
make dev API_VERSIONS=v1,v2
make dev API_VERSIONS=v1
make dev API_VERSIONS=v2
make test-bdd API_VERSIONS=v1 FEATURE=products
make test-bdd API_VERSIONS=v2 FEATURE=products
make test-bdd API_VERSIONS=v1,v2 FEATURE=products
```

## 5. Checklist nghiệm thu tổng

- [x] API dual chạy bằng một process và một origin; hai prefix truy cập đúng implementation/pool.
- [x] CRUD, relationships, lookup paging, dashboard, order confirm/cancel và inventory giữ contract trên cả hai backend.
- [x] Test chứng minh create/update/delete ở v1 không đổi v2 và ngược lại, kể cả khi record ID trùng nhau.
- [x] Web build dùng version ưu tiên từ cấu hình build; BDD tạo/sửa/refresh theo cùng prefix hiệu lực.
  BDD dùng biến môi trường override để ép từng version.
- [x] Đổi version ưu tiên cần build lại. Resolver chỉ thử thêm đúng một version liền trước.
- [x] Disabled prefix trả 404, invalid config báo lỗi, Swagger giữ đúng version. Đã thử mất kết nối và
  phục hồi bằng PostgreSQL tạm.
- [x] Seed/reset chọn đúng một target; BDD chỉ dùng database/schema disposable đã xác minh.
- [x] Single-engine, dual, lab và admin đều có kiểm chứng phù hợp; ghi rõ mục chưa chạy.

## 6. Nghiệm thu 2026-11-27

| Lệnh / kiểm tra | Kết quả |
|---|---|
| `make check` và `make check LAB=0` | PASS cho API dual và WASM lab/admin. |
| `cargo test --locked -p catalog-api --no-default-features --features sqlite,lab -- --include-ignored` | PASS, 162 test. |
| `cargo test --locked -p catalog-api --no-default-features --features postgres,lab -- --include-ignored` | PASS, 35 test với PostgreSQL tạm. |
| `cargo test --locked -p catalog-api --all-features -- --include-ignored` | PASS, 184 test với PostgreSQL tạm. |
| `cargo test --locked -p catalog-api --lib` | PASS, 24 test sau khi thêm fixture hai HTTP contract cùng pool. |
| `runtime_bootstrap` và `dual_routing` | PASS với DB/schema tạm. Xác minh CORS, readiness, resolve v3 → v2, prefix v2 bị tắt và CRUD cùng ID trên hai DB. |
| `cargo fmt --all --check`, `bash -n apps/catalog-web/scripts/test-browser.sh`, `git diff --check` | PASS. |
| `make sonar` | Coverage và Clippy pass, Quality Gate pass. Rust sensor báo không parse được `orders/invoice.rs` và `pages/source/mod.rs`. |
| `make test-bdd API_VERSIONS=v1 GROUP=orders` | PASS, 13/13 scenario. Run `08.24.54.350`. |
| `make test-bdd API_VERSIONS=v2 GROUP=orders` | PASS, 13/13 scenario. Run `08.30.11.243`. |
| `CATALOG_BDD_API_VERSION=v2 make test-bdd API_VERSIONS=v1,v2 FEATURE=products` | PASS, 7/7 scenario. Run `08.32.13.605`. |
| `CATALOG_BDD_VARIANT=admin CATALOG_BDD_RELEASE=1 CATALOG_BDD_REQUESTED_API_VERSION=v2 make test-bdd API_VERSIONS=v1 FEATURE=products` | PASS, 7/7 scenario. Web dùng v1 cho nghiệp vụ và link Swagger. Run `08.28.14.234`. |

Các lệnh PostgreSQL dùng cluster tạm và chạy cả test được đánh dấu ignored.
Nguồn nghiệm thu BDD nằm trong `logs/test-catalog-bdd/` theo run.

| Lệnh / kiểm tra bổ sung | Kết quả |
|---|---|
| `CATALOG_BDD_REQUESTED_API_VERSION=v3 CATALOG_BDD_API_VERSION=v2 make test-bdd API_VERSIONS=v1,v2 FEATURE=products` | PASS, 7/7 scenario. Nghiệp vụ và Swagger dùng v2. Run `08.38.15.425`. |
| `make test API_VERSIONS=v1 FEATURE=products` | PASS, BDD 7/7. PostgreSQL ignored của lệnh này đã chạy trong ma trận riêng ở trên. |
| Dừng rồi bật lại PostgreSQL trên cluster tạm | PASS. Khi DB down, v2 → v1 và v3 trả 503. Sau khi DB lên lại, v3 → v2. |
| Cargo test và Clippy cho `seed_demo`, `reset_data` với `sqlite`, `postgres`, `sqlite,postgres` | PASS. Fixture version mới được nhận từ registry và dùng đúng URL/schema của backend. |
