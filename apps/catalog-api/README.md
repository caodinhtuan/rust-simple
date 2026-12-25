# Catalog API

Axum + SQLx: Catalog, Customer/Address, Warehouse/Inventory và Order lifecycle.
Mặc định compile cả **v1/SQLite** và **v2/PostgreSQL**; runtime chọn version bật. Chạy các lệnh dưới đây
**từ repository root**; cần Rust stable và PostgreSQL nếu dùng v2.

## Cấu hình và chạy

```sh
test -f apps/catalog-api/.env || cp apps/catalog-api/.env.example apps/catalog-api/.env
```

Sửa `apps/catalog-api/.env`:

```dotenv
BIND_ADDR=127.0.0.1:3000
API_ENABLED_VERSIONS=v1,v2
DATABASE_URL_V1=sqlite://data/catalog.db
DATABASE_URL_V2=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog
DATABASE_SCHEMA_V2=public
CORS_ALLOWED_ORIGIN=http://127.0.0.1:8080,http://localhost:8080
LOG_DIR=logs/api
RUST_LOG=info
```

```sh
make api          # SQLite + PostgreSQL debug + lab
make api API_VERSIONS=v1 # Chỉ khởi động v1
make build        # Build API và Web release
```

Biến môi trường ưu tiên hơn `.env`; SQLite path tương đối tính từ repo root.
`API_ENABLED_VERSIONS=v1`, `v2` hoặc `v1,v2` chọn các version được khởi tạo
từ danh sách đã biên dịch. Cargo features `sqlite` và `postgres` chọn engine
được biên dịch. Feature `lab` bật các trang học. Server kết nối và migrate từng pool trước khi mở cổng.
Nếu backend timeout hoặc gặp lỗi I/O khi kết nối, server ghi log và bỏ qua router
của backend đó. Khởi động lại API sau khi backend này hồi phục để đăng ký router.
Lỗi cấu hình hoặc migration vẫn làm startup thất bại. PostgreSQL DB/schema cần
tồn tại trước.
`DATABASE_URL` cũ chỉ fallback khi bật một version; dual yêu cầu hai URL riêng.
Log tại `logs/api/YYYY-MM-DD/log-api` tính từ gốc repo. `LOG_DIR` tương đối tính từ gốc repo, còn đường dẫn tuyệt đối được dùng trực tiếp. Ctrl-C đóng mọi pool.

## Chọn version và fallback

`GET /api/versions/resolve?requested=v3` thử backend v3 trước, sau đó chỉ thử v2
nếu v3 chưa sẵn sàng. API kiểm tra kết nối DB của các router đã khởi tạo.
Nếu v2 sẵn sàng, response là `{"requested":"v3","effective":"v2","prefix":"/api/v2"}`.
Nếu cả hai chưa sẵn sàng, API trả `503` kể cả khi v1 đang chạy. Version sai định
dạng trả `400`. Cấu hình fallback được tính từ số version, không cần thêm biến môi trường.

Client dùng prefix đã resolve trước khi đọc hoặc ghi nghiệp vụ. Các endpoint
`/api/vN/...` và Swagger tiếp tục phục vụ đúng version trong URL.
v2 có thể fallback sang v1 nếu cả hai được cấu hình phù hợp, nhưng SQLite
và PostgreSQL hiện lưu dữ liệu riêng. Cùng ID có thể trỏ tới hai bản ghi khác nhau.

## Endpoints

- Liveness: `GET /ping` trả `204 No Content` cho Web polling; `GET /health` trả JSON. Capabilities: `GET /api/versions`.
- Readiness: `/api/v1/health`, `/api/v2/health`; Swagger `/docs/v1/`, `/docs/v2/`; OpenAPI `/api-docs/v1/openapi.json`, `/api-docs/v2/openapi.json`.
- CRUD dưới `/api/v1/` (SQLite), `/api/v2/` (PostgreSQL): `categories`, `products`, `brands`, `tags`, `customers`,
  `warehouses`; địa chỉ dưới `customers/{id}/addresses`.
- Product tags: `GET/PUT products/{id}/tags`; inventory dưới `warehouses/{id}/...`.
- Orders: create/list/detail, `POST orders/{id}/confirm` và `/cancel`.
- Lookups: `/api/v1/lookups/{resource}`; dashboard: `/api/v1/dashboard/summary`.

Swagger mô tả payload/filter và lỗi. Danh sách mặc định `page=1&per_page=20`,
`per_page` tối đa 100. Feature `lab` mở thêm `/api/v1/learning/chapters`.
`POST /api/v1/learning/chapters/{number}/run` chạy chapter dựng sẵn, không cần
request body. `POST /api/v1/learning/chapters/{number}/run-edited` nhận JSON
`{"source":"..."}` để biên dịch và chạy code từ editor trong Bubblewrap; cần
`bwrap` và Linux user/network namespaces. Cả hai endpoint cũng có dưới `/api/v2/`.

```sh
curl --fail http://127.0.0.1:3000/health
curl --fail 'http://127.0.0.1:3000/api/v1/products?page=1&per_page=20'
```

## Test và dữ liệu

```sh
make test         # Root, API SQLite/PostgreSQL và Web native tests
make check        # Type-check API và frontend WASM
make fmt          # Format Rust và Leptos toàn project

# Chỉ dùng PostgreSQL test riêng; user cần quyền CREATE SCHEMA
CATALOG_V2_TEST_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_test make test-v2-db

make db-seed      # PostgreSQL demo, idempotent
make db-reset     # Chỉ preview; dừng API và dùng CONFIRM=yes để thực sự xóa data
# SQLite: make db-seed-v1 / make db-reset-v1
```

Reset giữ schema/migration, xóa dữ liệu Catalog và reset ID; xem
[phạm vi reset](../../docs/api.md#database-reset-and-demo-seed). Công cụ import snapshot SQLite →
PostgreSQL ở [`tools/catalog-import`](../../tools/catalog-import); hướng dẫn trong
[PostgreSQL migration](../../docs/api.md#postgresql-and-data-import).

Source chia `src/shared/`, `src/v1/`, `src/v2/`; migrations theo backend.
Chưa có auth/RBAC và nghiệm thu vận hành production.
[Docs](../../docs/README.md) · [Database](../../docs/api.md#database-and-business-rules) ·
[Implementation guides](../../docs/learning-rust.md#rust-and-tdd-learning) ·
[Hướng dẫn toàn project](../../README.md)

### CLI dual

```sh
cargo run --locked -p catalog-api --bin seed_demo -- --version v1
cargo run --locked -p catalog-api --bin seed_demo -- --version v2
cargo run --locked -p catalog-api --bin reset_data -- --version v2        # Preview
cargo run --locked -p catalog-api --bin reset_data -- --version v2 --yes  # Xóa đúng target
```

Dual CLI thiếu `--version` sẽ dừng trước khi connect; seed/reset không tự chạy cả hai DB.
Không còn alias PostgreSQL dưới `/api/v1`. Client PostgreSQL cũ phải chuyển `/api/v2`.
