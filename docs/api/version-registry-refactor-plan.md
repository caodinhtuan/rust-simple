# Refactor đăng ký API version và tách Cargo feature khỏi HTTP contract

**Trạng thái** · Registry đã tạo router theo descriptor và dùng một bộ pool theo backend.
Các HTTP contract hiện hành vẫn là v1 và v2. Xem log nghiệm thu trong
`version-routing-plan.md`.

## Hành vi cần giữ

- `API_ENABLED_VERSIONS` quyết định những HTTP router được khởi tạo từ registry
  đã biên dịch. Đổi key này cần restart API. Version chưa đăng ký hoặc thiếu
  backend ở binary hiện tại làm startup báo lỗi cấu hình.
- Web chọn version ưu tiên qua `CATALOG_API_VERSION` trong `apps/catalog-web/.env`
  lúc build. Sau khi đổi giá trị cần build lại web. Khi chạy, web lấy version
  thực tế qua `GET /api/versions/resolve?requested=vN`. Fallback và phục hồi qua
  bước resolve hiện có không yêu cầu build lại.
- Resolver thử vN rồi thử **duy nhất v(N−1)**. Nếu cả hai không sẵn sàng, trả
  `503`, kể cả khi một version thấp hơn đang chạy. v1 không có đích fallback.
  Giữ `400` với version sai định dạng và `Cache-Control: no-store`.
- Giữ contract của `/api/versions`, URL nghiệp vụ, Swagger và OpenAPI hiện tại.
  Request vào `/api/vN/...` đi đúng router đó. Các lệnh ghi không được gửi lại qua
  version khác sau timeout hoặc lỗi. Khi resolve lại ra version khác, web giữ
  hành vi làm mới từ trang chủ để bỏ state của phiên cũ.
- v1 dùng SQLite, v2 dùng PostgreSQL. Hai kho độc lập, nên v2 → v1 có thể thấy
  dữ liệu khác. Fallback là lựa chọn HTTP contract và backend đang sẵn sàng,
  không đảm bảo phục hồi dữ liệu giữa hai kho.

## Cấu trúc đích

| Vị trí                                     | Trách nhiệm                                                                                                                                                            |
|--------------------------------------------|------------------------------------------------------------------------------------------------------------------------------------------------------------------------|
| `apps/catalog-api/Cargo.toml`              | Cargo features `sqlite`, `postgres`, `lab`. Default tiếp tục biên dịch cả hai engine và lab.                                                                           |
| `apps/catalog-api/src/runtime/registry.rs` | Một danh sách descriptor với số version, metadata công bố, backend cần dùng và hàm tạo router. Validate `API_ENABLED_VERSIONS` và tra version theo số từ registry.     |
| `apps/catalog-api/src/runtime/backends.rs` | Khởi tạo, migrate, probe và đóng pool một lần cho mỗi backend được dùng. Giữ các pool SQLx có kiểu và tái sử dụng logic connect/migrate hiện có.                       |
| `apps/catalog-api/src/runtime.rs`          | Composition root. Lọc descriptor theo config, khởi tạo backend cần dùng và mount router có backend đã sẵn sàng. Capabilities và resolver dùng cùng danh sách đã mount. |
| `apps/catalog-api/src/v1`, `src/v2`        | Giữ handler, DTO và OpenAPI theo HTTP contract. v3+ có thể dùng service, repository và pool PostgreSQL hiện có khi cùng nguồn dữ liệu.                                 |

Descriptor cần một `BackendKind` như `Sqlite` hoặc `Postgres` và một hàm tạo router
nhận pool đã khởi tạo cùng cấu hình CORS. Backend runtime giữ pool theo engine.
Khi thêm v3 dùng PostgreSQL, khai báo descriptor v3 và wiring contract trong
module v3. Registry dùng lại pool, migration và readiness của PostgreSQL.
Logic fallback không cần nhánh riêng cho v3 hay v4. Chỉ dùng chung pool khi các
contract thực sự dùng chung database/schema và có migration tương thích.

## Các bước

### 1. Khóa hành vi hiện tại bằng test

**Evidence 2026-11-27:** Có unit test resolver cho immediate predecessor, v4 → v3
giả lập, v10 → v9, invalid request; integration bootstrap dual SQLite/PostgreSQL
được chạy với PostgreSQL tạm trong ma trận nghiệm thu. Xem số test và log trong
`version-routing-plan.md`.

- [x] Mở rộng test ở `apps/catalog-api/src/runtime.rs` và
  `apps/catalog-api/tests/runtime_bootstrap.rs` cho version có mặt, version
  bị tắt, backend chưa sẵn sàng và yêu cầu sai định dạng.
- [x] Giữ các ca `v4 → v3`, `v3 → v2` và `v10 → v9` bằng registry fixture
  nếu chưa có router thật. Kiểm tra v4 trả `503` khi v3 thiếu dù v2 sẵn sàng,
  v3 trả `503` khi chỉ v1 sẵn sàng, và URL tường minh của version bị tắt vẫn `404`.
- [x] Xác minh wiring hiện tại bằng `make check` và runtime bootstrap trên PostgreSQL tạm.

### 2. Tách việc chọn router khỏi vòng đời database

- [x] Descriptor giữ metadata, backend và constructor router. Registry validate ID/prefix duy nhất.
  Unit test bao phủ contract trùng ID/prefix và enable list có version nhập lặp.
- [x] Khởi tạo mỗi backend đúng một lần khi có version bật cần nó. Giữ
  `DATABASE_URL_V1`, `DATABASE_URL_V2`, `DATABASE_SCHEMA_V2` và legacy
  `DATABASE_URL` khi chỉ bật một version. Nếu sau này v3 dùng chung PostgreSQL
  với v2, pool đó tiếp tục dùng cấu hình PostgreSQL hiện tại, kể cả v3-only.
- [x] Giữ cách phân loại lỗi startup. Lỗi cấu hình hoặc migration làm startup
  thất bại. Kết nối timeout/I/O làm version dùng pool đó không được mount.
  Router đã mount nhưng DB bị gián đoạn được kiểm tra lại lúc resolve. Router
  bị bỏ qua ngay từ startup cần restart sau khi DB hồi phục.
- [x] Unit test deduplicate backend, lọc descriptor theo version bật và phục vụ hai contract
  qua cùng SQLite pool đã migrate. Đóng runtime đóng pool cả hai contract dùng chung.

### 3. Đổi Cargo feature và đồng bộ công cụ vận hành

- [x] Đổi Cargo feature và điều kiện biên dịch từ `v1`/`v2` sang
  `sqlite`/`postgres`. Giữ `lab` độc lập và cập nhật `required-features`
  của benchmark và integration test. Bỏ tên Cargo feature cũ để `v1`, `v2`
  chỉ còn là tên HTTP version.
- [x] Cập nhật Make, dev script, BDD runner, Sonar, seed/reset và các lệnh
  trong tài liệu. BDD giữ HTTP version và Cargo features là hai giá trị
  riêng. Các lệnh vận hành như `make api-v1` và `make test-v2` vẫn giữ tên.
- [x] Kiểm chứng tên mới bằng `make check`, `make check LAB=0`,
  ba cấu hình Cargo test, và Clippy do `make sonar` chạy.
- [x] Seed/reset lấy một version từ registry đã compile và dispatch theo backend.
  Version mới dùng chung backend tiếp tục dùng cùng URL/schema. Importer giữ SQLite
  source và PostgreSQL target tường minh.

### 4. Kiểm chứng từ web đến API trước khi rollout

- [x] Chromium chạy admin release ưu tiên v2 với API chỉ bật v1. Nghiệp vụ và Swagger dùng v1.
- [x] Chromium chạy v3 → v2 với cả hai backend. Tắt PostgreSQL tạm làm v3 trả `503`.
  Các ca lỗi partial write của Products giữ đúng record và dùng retry do người dùng kích hoạt.
- [x] Chạy `make check`, `make test` với Products, BDD nhóm Orders cho v1/v2, format check và
  `make sonar`. Chi tiết các cấu hình và giới hạn test ở `version-routing-plan.md`.
- [ ] Rollout API trước nếu đang cập nhật cả web. Theo dõi requested/effective
  trong log resolver và readiness từng backend. Khi rollout version HTTP mới
  dùng chung database, chỉ bật khi schema dùng được với cả hai version trong
  thời gian rollback. Có thể tắt version mới qua `API_ENABLED_VERSIONS` rồi
  restart API nếu version liền trước vẫn được bật và tương thích.

## Tiêu chí hoàn tất

Không cần Cargo feature tên v3, v4 hay v5. Thêm version mới bằng contract,
descriptor và test. Một binary PostgreSQL có thể phục vụ đồng thời các
version đã đăng ký theo `API_ENABLED_VERSIONS`. Quy tắc fallback vẫn giữ đúng
một bậc, trong code API. Kế hoạch này không đưa router v3 giả vào production.
