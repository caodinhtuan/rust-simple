# Rust Simple

Catalog API (Axum + SQLx) và web admin (Leptos/WASM). Một API server phục vụ **v1/SQLite** tại `/api/v1` và
**v2/PostgreSQL** tại `/api/v2`; web chọn version qua cấu hình lúc build.
Frontend là Cargo workspace riêng.

Tài liệu thiết kế và trạng thái tối ưu nằm tại [docs/README.md](docs/README.md).

## Học Rust

Mở trang Source trong chế độ lab hoặc chạy các sample từ CLI. Tham khảo lộ trình
nhập môn [Tour of Rust (tiếng Việt)](https://tourofrust.com/00_vi.html); chương
22 trong Learn Study thực hành kết hợp smart pointers theo
[bài 103](https://tourofrust.com/103_vi.html).

## Cài đặt lần đầu

Cần Rust stable, Node.js, pnpm và PostgreSQL đang chạy với database đã tạo.
Chạy các lệnh từ repository root:

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk --version 0.22.1
pnpm --dir apps/catalog-web install --frozen-lockfile
test -f apps/catalog-api/.env || cp apps/catalog-api/.env.example apps/catalog-api/.env
test -f apps/catalog-web/.env || cp apps/catalog-web/.env.example apps/catalog-web/.env
```

Sửa `apps/catalog-api/.env` cho hai backend:

```dotenv
BIND_ADDR=127.0.0.1:3000
API_ENABLED_VERSIONS=v1,v2
DATABASE_URL_V1=sqlite://data/catalog.db
DATABASE_URL_V2=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog
DATABASE_SCHEMA_V2=public
CORS_ALLOWED_ORIGIN=http://127.0.0.1:8080,http://localhost:8080
```

Đặt `CATALOG_API_URL=http://127.0.0.1:3000` trong `apps/catalog-web/.env`.
API tự chạy migration khi khởi động. URL frontend được nhúng lúc build;
đổi URL cần build lại.

Web đọc version ưu tiên từ `CATALOG_API_VERSION` trong `apps/catalog-web/.env`
lúc build. Đổi giá trị này cần build lại. Khi mở web, API chọn version đang phục vụ
từ `API_ENABLED_VERSIONS`. Nếu version yêu cầu chưa sẵn sàng, API chỉ thử đúng
version liền trước, ví dụ v3 xuống v2. Nếu v2 cũng chưa sẵn sàng, API trả `503`.
v1 dùng SQLite và v2 dùng PostgreSQL với dữ liệu độc lập.
Xem [cách khởi chạy và kiểm tra fallback](apps/catalog-api/README.md).

`CORS_ALLOWED_ORIGIN` nhận danh sách origin cách nhau bằng dấu phẩy; phải khớp
địa chỉ mở web, bao gồm hostname và port. Khởi động lại API sau khi đổi cấu hình.
Ví dụ API chạy cổng `4000` thì web phải build với
`CATALOG_API_URL=http://127.0.0.1:4000`; Swagger nằm tại `http://127.0.0.1:4000/docs/`.

## Chạy local

```sh
make dev                   # API v1 + v2, web lab + CSS/Source watch
make dev API_VERSIONS=v1    # Chỉ SQLite
make dev API_VERSIONS=v2    # Chỉ PostgreSQL
make dev LAB=0             # Chỉ admin, tắt Rust Book/Source/Performance
make dev API=0             # Chỉ web, dùng API đã chạy sẵn
make dev WEB_PORT=8081     # Đổi port web; cập nhật CORS API tương ứng
make stop                  # Dừng phiên make dev ở port mặc định
make stop WEB_PORT=8081    # Dừng phiên chạy ở port tùy chỉnh
```

Mặc định mở `http://127.0.0.1:8080`, API dùng `.env` ở `apps/catalog-api/`.

Log local nằm ở thư mục `logs/` tại gốc repo. API ghi theo ngày vào
`logs/api/YYYY-MM-DD/log-api`. Tailwind và Trunk khi chạy dev in ra terminal
và ghi thêm vào `logs/web/dev.log`.
Log kiểm tra hosting, Xephyr,
screen reader và so sánh release profile có thư mục riêng dưới `logs/web/`. BDD lưu theo lần chạy trong
`logs/test-catalog-bdd/` và Sonar lưu báo cáo trong `logs/sonar/`.
Ctrl+C hoặc `make stop` dừng các tiến trình do phiên dev tạo. Với port tùy chỉnh,
dùng cùng `WEB_PORT` cho `make stop`. Web tự reload khi sửa Rust/CSS/JS nguồn;
không cần terminal CSS riêng hoặc build release mỗi lần sửa.
API chạy debug; khởi động lại `make dev` sau khi sửa backend.
Bundle dev nằm ở `apps/catalog-web/dist-dev/` (mặc định) hoặc `dist-dev-admin/`
(khi `LAB=0`), tách khỏi release. Lần đầu đổi profile cần tạo lại dependency
cache; các lần sau dùng incremental build.

Các lệnh chính: `make dev`, `make check`, `make test`, `make fmt`, `make build`.
Lệnh chuyên biệt cho API, database, BDD và Sonar nằm trong
[scripts/make/extra.mk](scripts/make/extra.mk); xem `make help` để liệt kê lệnh
hằng ngày.

Nếu chỉ chạy API SQLite, dùng `make api API_VERSIONS=v1`
và `make dev API=0` ở terminal khác. `make dev` bật learning routes
cho API và các trang học ở web; `LAB=0` tắt cả hai. Source tự cập nhật khi sửa
ví dụ Rust trong `src/`, không cần mở watcher riêng.

## Reset dữ liệu database

Dừng API trước khi reset. Lệnh dùng `DATABASE_URL` trong `apps/catalog-api/.env`;
biến truyền từ terminal có ưu tiên cao hơn.

```sh
make db-reset                  # PostgreSQL: xem DB/schema và số dòng, chưa xóa
make db-reset CONFIRM=yes      # Xóa toàn bộ dữ liệu Catalog và reset ID
make db-seed                   # Tùy chọn: tạo lại dữ liệu demo sau reset

# SQLite v1:
make db-reset-v1
make db-reset-v1 CONFIRM=yes
make db-seed-v1
```

Reset gồm cả đơn hàng, tồn kho, lịch sử điều chỉnh và metadata seed/idempotency.
Schema và lịch sử migration được giữ nguyên. Không có lệnh xóa DB/schema trong
flow này. Xem [phạm vi reset và kiểm chứng](docs/api.md#database-reset-and-demo-seed).

## Build release

```sh
make build       # Build API và Web release

# Ghi đè API URL khi build cho môi trường triển khai
CATALOG_API_URL=https://api.example.com make build
```

Serve `apps/catalog-web/dist/` bằng static server có SPA fallback về `index.html`.
Build release chưa đồng nghĩa ứng dụng đã sẵn sàng production.

## Kiểm tra

### SonarQube và kiểm tra trước khi push

Cài `sonar-scanner`, Rust Clippy, `cargo-llvm-cov`, Node.js/npm, PostgreSQL server tools
(`initdb`/`pg_ctl`) và target WASM. Cài coverage tools bằng
`cargo install --locked cargo-llvm-cov`,
`rustup component add llvm-tools-preview`,
`python3 -m venv .venv`, `.venv/bin/python -m pip install -r apps/catalog-web/requirements-sonar.txt` và
`npm ci --prefix apps/catalog-web`. Coverage tự tạo một PostgreSQL cluster
tạm để chạy các integration tests; cluster bị dừng và xóa sau khi chạy.
Nếu muốn dùng DB test riêng đã tạo sẵn, đặt `SONAR_COVERAGE_DATABASE_URL` trong
environment hoặc `.env` ở root; URL này phải trỏ tới database disposable.
Tạo project `rust-simple` trên SonarQube local; server cần có Rust analyzer tương thích.
Sửa `sonar.projectKey` trong `sonar-project.properties` nếu dùng key khác.
Community Build từ 26.11 cần cài Rust analyzer thủ công.

```sh
test -f .env || cp .env.example .env
# Sửa SONAR_HOST_URL và SONAR_TOKEN trong .env ở root.
make hooks-install # Chạy một lần cho mỗi checkout
python3 scripts/sonar.py coverage # Chạy coverage suites và tạo reports
make sonar         # Coverage + Clippy API v1/v2 + frontend WASM, scan và chờ Quality Gate
make pre-push      # make check + make test + make sonar
```

Script đọc hai biến Sonar từ `.env` mà không thực thi nội dung file; biến terminal
có ưu tiên cao hơn. Token không được đưa vào tham số dòng lệnh.
LCOV và Clippy reports nằm trong `logs/sonar/`; scanner cache `.scannerwork/` được Git ignore.

Sau khi cài hook, `git push` tự chạy toàn bộ `make pre-push`. Thiếu token/scanner,
check/test lỗi, server không truy cập được hoặc Quality Gate không đạt sẽ chặn push.
Script kiểm tra server có đăng ký ngôn ngữ Rust trước khi chạy; một scan không
có Rust analyzer không được xem là thành công.
Commit hoặc stash thay đổi trước khi push; hook yêu cầu ref được push trỏ tới HEAD
đang checkout để kết quả khớp code được gửi. Push chỉ xóa remote ref bỏ qua kiểm tra.
Hook local có thể bị bỏ qua bằng Git, vì vậy nếu cần bắt buộc cho cả nhóm, bổ sung
CI và branch protection trên remote.

`python3 scripts/sonar.py coverage` chạy Rust unit/API và PostgreSQL integration tests trên DB tạm,
Python tests cho các BDD scripts, và JavaScript tests cho build scripts. Browser BDD
vẫn chạy riêng. Reports nằm trong `logs/sonar/`: Rust `coverage-workspace.lcov` và
`coverage-web.lcov`, Python `coverage-scripts-python.xml`, JavaScript
`coverage-scripts-js.lcov`; `make sonar` tự tạo reports mới trước khi scan.

Tham khảo: [Rust analyzer](https://docs.sonarsource.com/sonarqube-server/analyzing-source-code/languages/rust).

Server local `10.4.1.88267` tại cổng `9002` dùng
[Community Rust plugin 0.2.4](https://github.com/C4tWithShell/community-rust/releases/tag/v0.2.4)
(bảng tương thích liệt kê SonarQube 10.4–10.6): tải
`community-rust-plugin-0.2.4.jar` (không phải bản `sources.jar`), đặt vào thư mục
`extensions/plugins` của SonarQube rồi restart server. Nếu chạy Docker, file phải
nằm trong thư mục/volume plugin bên trong container. Kiểm tra có Rust trong
Administration > Configuration > Languages rồi chạy lại `make sonar`.
Repo đã khai báo cả `community.rust.clippy.reportPaths` cho plugin này và
`sonar.rust.clippyReport.reportPaths` cho analyzer chính thức. Chỉ cài một Rust
analyzer tương thích trên mỗi server; hai thuộc tính phục vụ hai lựa chọn server.
Kiểm chứng ngày 2026-11-10: model API, validation, truy vấn sản phẩm, nối trang
CRUD và mapping importer đã được gom dùng chung. Duplication giảm từ 712 dòng (3,0%) xuống 0 dòng/0 block (0,0%); không
có issue mở và Quality Gate đạt.
Các `let-chain` khiến plugin cũ từ chối file đã được đổi sang cú pháp tương thích;
scan không còn parse error. Không thêm exclusion để che duplication.
`make check`, `make test`, PostgreSQL integration và importer tests đã được chạy
với database tạm riêng. Bộ browser BDD sau refactor đạt 61/61 scenario.
Log kiểm chứng nằm trong `logs/sonar/` và `logs/test-catalog-bdd/`; coverage chưa được đo.

### Lệnh kiểm tra khác

```sh
make check       # Type-check API + WASM
make test        # Root + API SQLite/PostgreSQL + frontend unit tests
make fmt         # Format Rust và Leptos toàn project
make build       # Build API + Web release

# Chỉ dùng database test riêng, có thể xóa bỏ
CATALOG_V2_TEST_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_test make test-v2-db
```

Features `v1` và `v2` có thể bật cùng lúc. `make test` kiểm tra single-engine và dual; PostgreSQL integration chạy riêng
với DB disposable.
Browser tests dùng API và WebDriver riêng do runner quản lý:
xem [hướng dẫn frontend](apps/catalog-web/README.md#gherkincucumber-browser-tests).

Đã có ChromeDriver local: chạy `make test-bdd`.
Runner tự mở API, web và driver trên DB disposable; không cần tự chạy services.
Chạy riêng Product: `make test-bdd FEATURE=products`.

Mở Chrome để xem Cucumber thao tác (chạy từ terminal desktop local):

```sh
bash apps/catalog-web/scripts/test-bdd-xephyr.sh -- make test-bdd DELAY=5000

# Chỉ chạy Product/tag/autocomplete:
bash apps/catalog-web/scripts/test-bdd-xephyr.sh -- make test-bdd FEATURE=products DELAY=5000

# Chrome mở trong Xephyr trên Linux X11 và trả focus về app desktop:
bash apps/catalog-web/scripts/test-bdd-xephyr.sh -- make test-bdd FEATURE=products DELAY=1000
```

Chạy headed mode cần Xephyr và tiện ích X11; xem hướng dẫn trong [README frontend](apps/catalog-web/README.md).

Cấu hình log ở [`.env.example`](apps/catalog-web/.env.example), áp dụng qua
`apps/catalog-web/.env`; mặc định toàn bộ
output nằm tại `logs/test-catalog-bdd/YYYY-MM-DD/HH.MM.SS.mmm/` ở repo root, cùng cấp với `apps/`
và đã Git ignore. Đường dẫn tương đối tính từ repo root; có thể đổi bằng
`CATALOG_BDD_LOG_ROOT` trong `.env` hoặc terminal.

```sh
make help        # Danh sách lệnh
cargo clean      # Xóa Cargo build outputs
```

### Cucumber theo API version

```sh
make test-bdd API_VERSIONS=v1 FEATURE=products
CATALOG_V2_TEST_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_test make test-bdd API_VERSIONS=v2 FEATURE=products
CATALOG_V2_TEST_DATABASE_URL=postgresql://USER:PASSWORD@127.0.0.1:5432/catalog_test CATALOG_BDD_API_VERSION=v2 make test-bdd API_VERSIONS=v1,v2 FEATURE=products
```

DB PostgreSQL test phải tạo trước, user cần quyền CREATE SCHEMA. Runner tạo schema
riêng từng run, migrate và prepare fixtures trong Given, rồi dừng API/drop schema
khi kết thúc. Không đọc DB URL của app. SQLite/log/artifacts được giữ trong thư mục
run. Không truyền API_VERSIONS thì BDD mặc định v1 (hoặc CATALOG_BDD_API_VERSIONS trong web .env).
