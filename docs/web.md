# Catalog Web - Frontend Guide

Kiến trúc UI, localization, BDD/Slow Motion, accessibility và tối ưu frontend.
Chạy lệnh từ repo root. Hướng dẫn nhanh: [Web README](../apps/catalog-web/README.md).
Thiết lập toàn app ở [API setup](api.md#setup-and-run); SQL/query plans ở
[API optimization](api.md#query-optimization), audit chung ở [dependency audit](api.md#dependency-audit).

[Docs](README.md) · [API](api.md) · [Web](web.md) · [Learning Rust](learning-rust.md)

## Contents

- [Catalog Web](#catalog-web)
- [Localization and Display Formatting](#localization-and-display-formatting)
- [Testing and BDD](#testing-and-bdd)
- [Accessibility](#accessibility)
- [Optimization](#optimization)
- [Orders Invoice Plan](orders/invoice-plan.md)

## Catalog Web

Leptos CSR/WASM gọi REST API, không kết nối trực tiếp DB. Frontend là workspace
riêng. Bản `lab` có Source/Performance; admin bỏ các module/routes/sidebar lab.
API triển khai với admin cũng cần build không `lab` để bỏ learning endpoints.

### Bản đồ source

| Source trong `apps/catalog-web/src/`                                      | Trách nhiệm                                                            |
|---------------------------------------------------------------------------|------------------------------------------------------------------------|
| `app/`                                                                    | Shell, navigation, responsive header/sidebar, routes và document title |
| `pages/crud/`                                                             | List/detail/form dùng chung, dữ liệu, URL builders, presentation       |
| `pages/{categories,products,brands,tags,customers,addresses,warehouses}/` | Page composition/config từng resource                                  |
| `pages/orders/`, `pages/inventory/`                                       | Workflow có state/transaction riêng                                    |
| `pages/source/`, `pages/performance/`                                     | Chức năng học/benchmark của lab                                        |
| `components/`                                                             | Table, form controls, autocomplete, dialog, toast và shared UI         |
| `api.rs`, `request_scope.rs`                                              | REST/error mapping, scoped request tickets, abort/timeout              |
| `models.rs`, `forms.rs`                                                   | Typed read models, input/DTO conversion và validation                  |
| `formatting.rs`, `i18n.rs`, `row_index.rs`                                | Display, translation và row lookup                                     |

`mod.rs` giữ composition, `model.rs` giữ DTO, `data.rs` giữ loading/mapping,
`runner.rs` giữ thao tác có progress; không gom dần mọi logic vào một file utils.
Shared CRUD phục vụ các resource giống nhau, không ép Orders/Inventory vào generic CRUD.

### UI và state

- Trang `/orders/{id}` có nút **Sửa sản phẩm** khi đơn còn nháp: thêm dòng, đổi
  sản phẩm bằng remote lookup AJAX (20 kết quả/trang, tìm kiếm trên server), sửa
  số lượng, xóa dòng rồi **Lưu thay đổi** một lần. Picker mỗi dòng loại sản phẩm
  đã chọn ở các dòng khác; API vẫn từ chối product ID trùng nhau. **Bỏ thay đổi** đóng form mà không ghi dữ liệu.
  Confirm/cancel tạm khóa trong lúc
  form sửa mở; lỗi nhập liệu/API giữ nguyên form và hiển thị tại trường tương ứng.
  Sau khi cập nhật backend, restart API để nạp endpoint PUT mới; frontend dev
  rebuild riêng không cập nhật binary API đang chạy.

- List/detail/create/edit là các route riêng. Filter/page/search nằm trong URL;
  history/back dùng route helpers thay vì ghép đường dẫn ở từng component.
- Product dùng remote Category/Brand/Tag lookup với search/paging/hydrate selected
  IDs; Tags chọn bằng chip, bỏ tag đã chọn khỏi popup, không có lựa chọn None.
- Customer là parent của Address. Đổi customer xóa choices/page cũ của Address.
- Edit form chỉ cho Save khi record và dữ liệu cần thiết đã tải xong. Lỗi 422 giữ
  input và hiện ở field. Product POST thành công nhưng tag PUT lỗi giữ ID/selection;
  Retry cập nhật product cũ, không POST tạo bản ghi thứ hai.
- Tồn kho chưa tải là unknown, không hiển thị như 0. Refresh lỗi giữ snapshot cũ
  kèm trạng thái lỗi. Dashboard dùng một summary request cho mỗi refresh.
- Form Inventory hiển thị tên/SKU, tồn hiện tại, mức tăng/giảm và tồn dự kiến
  theo kho/sản phẩm đang chọn; cảnh báo khi dự kiến âm. Số dư được tải trực tiếp
  theo sản phẩm, tách khỏi phân trang ledger và cập nhật lại sau khi lưu.
- Document title theo route/locale; chỉ thêm `#ID` khi ID là số nguyên dương.
  Route sai vẫn báo lỗi trong trang, không đưa `#invalid` lên tab browser.

### Source Lab workspace

Source chọn file/catalog hoặc chương Rust Book làm nội dung editor. Preview Rust
được tô cú pháp và cập nhật theo bản nháp, có thể ẩn/hiện riêng với editor.
Console luôn cố định phía dưới, gồm Run và Clear trên cùng thanh công cụ, có thể
resize dọc. Chưa có source thì editor/preview vẫn render trạng thái hướng dẫn.

- [x] Editor Rust cho source đã chọn; sửa nội dung trực tiếp không ghi ngược file.
- [x] Preview cú pháp Rust cập nhật tức thì từ nội dung editor, có thể bật/tắt.
- [x] Console luôn hiện ở đáy workspace; Run và Clear đặt cùng thanh điều khiển.
- [x] Chưa chọn hoặc đang tải source vẫn hiển thị vùng preview và console ổn định.
- [x] Giữ lựa chọn chapter, open-source links, resize console và hỗ trợ viewport hẹp.
- [ ] Kiểm tra trạng thái tải, lỗi API, không có chapter lab và đầu ra dài bằng browser BDD.

Nguồn đầu vào là file/catalog hoặc chương Rust Book hiện có. Run chapter tiếp tục
gọi API Lab; Run ví dụ độc lập dùng Rust Playground. Editor giữ bản nháp trong
state của trang, không lưu vào file; bản nháp được gửi đi khi người dùng bấm Run.

### Bất đồng bộ và cache

Mỗi commerce loader có RequestScope/generation; đổi query/route hoặc dispose
hủy GET cũ. Ticket vẫn kiểm tra trước commit nếu fetch không tôn trọng abort.
GET timeout/transport lỗi hiển thị inline và Retry, tránh toast trùng ở trang mới.
Không abort/retry mutation tự động.

Lookup cache có TTL/bound/epoch invalidation sau mutation; lỗi không được cache
như empty thành công. Hydrate chỉ fetch quan hệ cần hiển thị. Table dùng ID keys
và memo/index để record cùng ID vẫn cập nhật khi nội dung đổi.

### Release và hosting

`CATALOG_API_URL` được nhúng lúc build; đổi origin phải build lại, CORS API phải
khớp origin web. Dùng SPA fallback, WASM MIME, revalidation index/locale và cache
hashed assets; config ở [`deploy/nginx.conf`](../apps/catalog-web/deploy/nginx.conf).
Không suy ra production readiness từ việc build release hoặc nginx local PASS.

## Localization and Display Formatting

Nguồn implementation: [`i18n.rs`](../apps/catalog-web/src/i18n.rs),
[`formatting.rs`](../apps/catalog-web/src/formatting.rs) và
[`public/locales/`](../apps/catalog-web/public/locales).

### Locale runtime

UI dùng Fluent `.ftl` với source English và Vietnamese; manifest runtime có
`default` và `locales` (`id`, `native_name`). Locale là language tag dạng chuỗi,
không enum cố định. Selector sinh từ manifest; bundles lazy-load/cache trong app.

`localStorage` key `catalog-locale` độc lập `catalog-theme`. Locale thiếu/hỏng hoặc
fetch lỗi không thay lựa chọn đang dùng bằng catalog lỗi. Missing key fallback
về English. Khi khởi động, lỗi tải manifest dùng danh sách en/vi tích hợp;
lỗi tải bundle en/vi dùng bản dịch nhúng trong WASM, giữ locale đã lưu và hiển thị
cảnh báo. Manifest/ID/resource được validate; translation render như text.
Không dịch API paths, enums trong payload, SKU, mã lỗi hoặc dữ liệu người dùng.

### Thêm ngôn ngữ

1. Copy `public/locales/en.ftl` thành `<language-tag>.ftl`, dịch text và giữ message
   IDs/arguments/Fluent syntax.
2. Thêm entry vào `public/locales/manifest.json`, dùng native name phù hợp.
3. Chạy `make test`; kiểm tra đổi locale/reload, missing keys, theme, text dài
   và accessible names qua browser.
4. Publish locale assets và manifest cùng origin. Với UI đã có message IDs, thêm
   ngôn ngữ không cần sửa Rust hoặc rebuild WASM; UI mới vẫn cần code/message mới.

Index/manifest cần revalidation; cache policy FTL phải phù hợp cách version hóa.
Không để manifest cũ che locale mới hoặc dùng catalog không tương thích với UI.

### DisplayFormat

Tạo formatter bằng locale hiện hành **trong reactive closure** để đổi locale cập
nhật cả khi dữ liệu không reload. Browser dùng Intl với formatter cache.

```rust
let locale = i18n.locale();
let display = crate::formatting::DisplayFormat::new( & locale);
display.integer(1234567);
display.vnd(199000);
display.percent(0.125);
display.date("2026-11-02");
display.datetime("2026-11-02T01:00:00Z");
```

| Giá trị                | Quy tắc                                                          |
|------------------------|------------------------------------------------------------------|
| Integer/quantity       | Group theo locale, giữ precision i64/u64 qua decimal text/BigInt |
| Decimal                | Tối đa 3 số thập phân; NaN/Infinity → `—`                        |
| VND                    | Currency VND, không phần lẻ                                      |
| Percent                | Nhận ratio, tối đa 1 số thập phân                                |
| Date                   | `YYYY-MM-DD`, không đổi ngày theo timezone                       |
| Datetime               | RFC3339 offset/Z, hiển thị Asia/Ho_Chi_Minh, 24h                 |
| Empty/invalid temporal | `—`, không biến thành 0/ngày hiện tại                            |
| JSON cell              | Format số, `_vnd`, `_at`, `_date`; giữ nguyên ID/phone/SKU/text  |

`forms::format_integer` là editor input/parser, không thay bằng formatter display.
API payload/query/raw timestamps và integer state giữ nguyên. Status/boolean dùng
translation của domain. Native tests không giả lập đầy đủ Intl; kiểm chứng date,
rounding/currency, precision và cập nhật reactive bằng browser khi sửa formatter.

## Testing and BDD

Chạy lệnh từ repo root. [README Web](../apps/catalog-web/README.md#gherkincucumber-browser-tests)
giữ hướng dẫn nhanh; tài liệu này mô tả isolation, coverage và cách đọc kết quả.

### Chọn kiểm tra

| Lệnh                              | Phạm vi                                                                    |
|-----------------------------------|----------------------------------------------------------------------------|
| `make fmt`                        | Format Rust và Leptos trên toàn project                                   |
| `make test`                       | Root, API, Web native và toàn bộ browser BDD (headless)                   |
| `make check`                      | Type-check API và frontend WASM                                            |
| `make build`                      | Build API và Web release                                                  |
| `make test-v2-db`                 | PostgreSQL integration/contract ignored tests, cần DB disposable           |
| `make test-bdd`                   | Browser lab, đọc tùy chọn trong `.env`                                     |
| `make test-bdd-headed`            | Headed browser BDD trong Xephyr, giữ focus desktop                        |
| `scripts/test-bdd-xephyr.sh`      | Bọc lệnh headed browser BDD tùy chỉnh trong Xephyr                        |
| `make test-bdd FEATURE=products`  | Một feature, tên không có `.feature`                                       |
| `make test-bdd GROUP=orders`      | Scenario mang tag `@orders`, artifact nằm trong `artifacts/orders/`        |
| `CATALOG_BDD_VARIANT=admin make test-bdd` | Browser admin và API không lab                                    |

Cần Chrome và ChromeDriver cùng major, Trunk, Node dependencies, Python 3, curl.
Headed cần desktop GUI. Unit/WASM check không thay thế nghiệm thu browser.
`GROUP` là tag Gherkin và có thể kết hợp với `FEATURE`. Hiện `@orders` gắn ở
feature level trong `products.feature`, `orders.feature` và `inventory.feature`.

### Runner và log

Runner `apps/catalog-web/scripts/test-browser.sh` mặc định tạo SQLite disposable;
`CATALOG_BDD_API_VERSIONS=v2` hoặc `v1,v2` tạo thêm PostgreSQL schema disposable
trong `CATALOG_V2_TEST_DATABASE_URL` tường minh. Runner build
assets với đúng test API origin, mở API/static server/driver rồi đóng các tiến
trình nó tạo khi kết thúc. Nó không reuse API/DB dev. Mỗi scenario có World,
fixture names và browser session riêng; scenarios chạy serial.

Cấu hình local tại `apps/catalog-web/.env`; terminal/Make ưu tiên hơn dotenv.
Loader chỉ đọc `CATALOG_BDD_*`, driver/browser/backtrace keys, không import app
DATABASE_URL/CORS/API URL vào test services và không thực thi shell từ dotenv.

```dotenv
CATALOG_BDD_LOG_ROOT=logs/test-catalog-bdd
CATALOG_BDD_HEADED=0
CATALOG_BDD_STEP_DELAY_MS=0
# CHROMEDRIVER_BIN=/absolute/path/to/chromedriver
```

Đường dẫn tương đối tính từ repo root, kể cả khi gọi từ IDE. Mặc định output ở
`logs/test-catalog-bdd/YYYY-MM-DD/HH.MM.SS.mmm/`, cùng cấp với `apps/`,
đã Git ignore; runner tự tạo, không cần sudo. Nếu timestamp mili-giây bị trùng,
runner đợi timestamp kế tiếp để mỗi lượt có thư mục riêng. Path trong repo phải
dưới `logs/`; path tuyệt đối ngoài repo vẫn được hỗ trợ. Không nhầm với
`/logs/...` ở filesystem root.

| Output                                             | Nội dung                                                                              |
|----------------------------------------------------|---------------------------------------------------------------------------------------|
| `run.log`                                          | stdout/stderr toàn runner, kể cả setup/build failure                                  |
| `cucumber.log`                                     | Steps/assertions và summary                                                           |
| `exit-code.txt`                                    | 0 thành công; khác 0 là lỗi                                                           |
| `api.log`, `api-logs/`, `web.log`, `webdriver.log` | Services                                                                              |
| `build.log`, `runner-build.json`                   | Build metadata/log khi có                                                             |
| `artifacts/`                                       | Screenshots/HTML/AX JSON, tên theo feature--scenario; group dùng `artifacts/<group>/` |
| `catalog.sqlite`, `dist/`                          | DB và assets disposable của lượt test                                                 |

API mặc định 3303, web 8083, driver 4446. Driver mặc định bận tự chọn cổng trống;
port cấu hình tường minh vẫn strict. API/web đổi qua `.env` khi cần, vì prebuilt
artifact phải khớp API origin. Cargo compile runner trước rồi chạy executable,
không giữ Cargo lock suốt scenarios. Runner từ chối zero-scenario selection.

### Slow Motion

`DELAY` map tới `CATALOG_BDD_STEP_DELAY_MS`, đơn vị ms; mặc định 0. Invalid/negative/
overflow về 0. Cucumber 0.23 chỉ có scenario hooks, nên step registry dùng shared
wrapper giữ expressions/source locations/ambiguity detection. `tokio::time::sleep`
chờ sau mỗi step thực thi, kể cả failure rồi rethrow panic; skipped không chờ.
Zero dùng collection gốc. Không ảnh hưởng runtime app hoặc thêm dependency.
Action delay chưa triển khai. Cucumber dùng custom harness, không nhận `--nocapture`;
không dùng `--name` cùng runner vì đã có tag selection lab/admin.

### Coverage và chẩn đoán

Features ở `apps/catalog-web/tests/features/`, steps/support ở `tests/bdd/`.
Coverage gồm CRUD/422/conflicts/deletes, Product Tags partial-save/Retry, lookup
121+ records/selected labels, Orders lifecycle, Inventory pagination/idempotency,
async stale response/abort/timeout, dashboard, locale/theme/mobile và keyboard.
BDD cố ý mở `/categories/invalid` để test error; đó không phải dữ liệu seed lỗi.
Browser title không được hiện `#invalid`.

PASS cần toàn scenarios/steps xanh **và exit 0**. Targeted PASS không bù thành
full-suite PASS. Headless PASS không chứng minh headed/manual screen reader.
Khi lỗi: xem log đầu tiên, kiểm tra driver version, port và đúng API trong WASM;
không reset DB dev hoặc kill ChromeDriver đang phục vụ phiên khác.

### Kiểm tra nâng cao

Prebuilt acceptance dùng `CATALOG_BDD_PREBUILT_DIST` + release và API port khớp
artifact. `CATALOG_BDD_METRICS=1` đo baseline thay Cucumber. Commands và số đo ở
[optimization](#optimization); Orca/AX ở [accessibility](#accessibility).
PostgreSQL/import tests ở [PostgreSQL guide](api.md#postgresql-and-data-import).

Workflow `.github/workflows/catalog-web-bdd.yml` đã bật push/PR và
`workflow_dispatch` với matrix lab/admin. File workflow hiện diện không chứng minh
hosted CI đã xanh.

Rà soát BDD 12/11: guard API origin chọn `[data-testid="api-base-url"]` thay
`header [title]` (tooltip Swagger nay là trạng thái kết nối). Orders test dùng
quantity input `inputmode="numeric"`, nút Save all/speed dial, single-click để sửa
quantity và mặc định 24 order/trang. Locale startup tests kiểm tra bản dịch en/vi
nhúng và giữ lựa chọn đã lưu khi runtime assets lỗi.

## Accessibility

Các dialog giữ focus trong modal, Escape đóng và trả focus trigger; nền `inert`
khi modal mở. Confirmation mặc định focus Cancel. Autocomplete dùng ArrowUp/Down,
Enter, `aria-activedescendant`; Load more/Retry nằm ngoài listbox, có thể Tab tới
và kích hoạt mà không mất query. Bảng mobile phải còn vùng cuộn và nút thao tác.

```sh
CATALOG_BDD_VARIANT=admin make test-bdd FEATURE=accessibility
bash apps/catalog-web/scripts/test-screen-reader.sh
```

Orca runner cần Orca, Xvfb, D-Bus và Speech Dispatcher có `sd_dummy`; nó dùng
session riêng, lưu transcript/report dưới `/tmp/catalog-orca.*`, dừng tiến trình
do nó mở. Có thể dùng prebuilt dist, nhưng API origin/port phải khớp artifact.

Evidence 06/11: keyboard/Chrome AX desktop 1440px và mobile viewport 390px PASS;
Orca 46.1 + Chrome 156, locale en, Xvfb/AT-SPI riêng: **4 scenarios/10 steps PASS**
về speech generation. Dummy audio không phát âm thanh. Các kết quả này không
chứng minh nghe thủ công hoặc screen reader trên thiết bị mobile thật.

Khi nghiệm thu thủ công:

1. Dialog được đọc đúng role/name/description; Tab/Shift+Tab không ra nền,
   Escape đóng và trả focus đúng trigger.
2. Product Tags dialog đọc được tên và tags, tìm được Close, restore focus kể cả
   sau cuộn bảng trên viewport hẹp.
3. Combobox đọc label/required/invalid/expanded, option active và giá trị sau Enter.
4. Slow/empty/error đọc Loading/No matching records/error; Tab/Enter tới
   Load more/Retry, giữ query, không mắc kẹt bàn phím.
5. Kiểm tra en/vi, sáng/tối; ghi OS/browser/screen reader/version và kết quả.
   Resize Chrome không thay thế TalkBack/VoiceOver trên thiết bị thật.

## Optimization

### Các thay đổi đã có

| Nhóm                | Implementation                                                                  |
|---------------------|---------------------------------------------------------------------------------|
| Inventory/dashboard | Pagination riêng, SQL sum/count cùng snapshot; summary/top kho toàn hệ thống    |
| Orders writes       | Batch insert tối đa 100 items trong transaction                                 |
| Reads               | Scoped GET abort/generation/cleanup; timeout và inline Retry                    |
| SQL indexes         | Orders theo created/status/customer + ID; movements theo warehouse/product/ID   |
| Row rendering       | Typed DTO, ID→position map/memo, cập nhật record cùng ID                        |
| Lookups             | Hydrate IDs một query, paging/count-free, cache TTL/bound/epoch invalidation    |
| Release             | Lab/admin split, Cargo Web profile riêng, hosting checks và measurement scripts |

### Release và giới hạn phép đo

Trong dev, Trunk dùng `data-no-demangle` cho cả lab và admin. Trên cùng input WASM
ngày 27/11, bước `wasm-bindgen` giảm từ 6,18 s xuống 2,52 s và output giảm từ
244 MiB xuống 52 MiB. Tên hàm Rust trong stack trace giữ dạng mangled. Các số
này đo bước đóng gói, còn thời gian Cargo biên dịch phụ thuộc cache và phạm vi
code thay đổi. Dùng `make dev LAB=0` khi chỉ cần màn hình admin.

Cargo Web hiện cấu hình `opt-level="z"`, LTO, codegen-units và strip; API giữ
workspace/profile riêng. Artifact admin 06/11: raw **1.412.142 bytes**, gzip-9 **524.512 bytes**. Không so phần trăm
giảm giữa các source/compiler khác nhau.
Experiment 05/11 cùng source cho opt-level z giảm Brotli 20.6%, gzip 29%; startup
median dao động −16…+27 ms nên chưa chứng minh khởi động nhanh hơn.

Offline gzip/Brotli không phải HTTP transfer thực tế. Browser baseline có quiet
window/instrumentation; JS heap và WASM capacity không phải browser RSS.
Nginx local PASS không thay kiểm chứng HTTPS/CDN sau deploy.

```sh
# Chỉ trỏ profiler tới PostgreSQL disposable
CATALOG_V2_PROFILE_DATABASE_URL=postgresql://USER@127.0.0.1:PORT/catalog_test python3 apps/catalog-api/scripts/profile-orders.py --output /tmp/catalog-orders-explain.json
cargo bench --locked --manifest-path apps/catalog-web/Cargo.toml --bench performance
CARGO_BUILD_JOBS=2 python3 apps/catalog-web/scripts/compare-release-profiles.py
CATALOG_BDD_VARIANT=admin CATALOG_BDD_RELEASE=1 CATALOG_BDD_METRICS=1 bash apps/catalog-web/scripts/test-browser.sh
```

Profile tool tạo target/dist riêng, không sửa Cargo.toml; prebuilt acceptance cần
release và API origin đúng artifact. Cursor pagination/search indexes/cache hoặc
virtualization bổ sung chỉ nên chọn sau khi có workload và phép đo phù hợp.

### Chọn API qua cấu hình frontend

`CATALOG_API_VERSION` trong web `.env` được nhúng lúc build làm version ưu tiên.
Web gọi `/api/versions/resolve` trước khi tải nghiệp vụ và dùng version API trả về.
API chỉ fallback về đúng version liền trước. Nếu không có version phù hợp, web
hiển thị màn hình thử kết nối lại. v1 và v2 hiện dùng hai kho dữ liệu riêng.
BDD fixtures và interceptor dùng version của frontend test build. Chạy server dual
với frontend v2 bằng `CATALOG_BDD_API_VERSION=v2 make test-bdd API_VERSIONS=v1,v2 FEATURE=products`.
Không truyền CATALOG_BDD_API_VERSION thì dual runner chọn frontend v1; v2-only chọn v2.
Để kiểm tra fallback, đặt `CATALOG_BDD_REQUESTED_API_VERSION` thành version ưu tiên
được nhúng vào web build. Fixtures và assertions vẫn dùng version hiệu lực dự kiến
từ `CATALOG_BDD_API_VERSION`.

```bash
CATALOG_BDD_REQUESTED_API_VERSION=v2 make test-bdd API_VERSIONS=v1 FEATURE=products
```
Xem lệnh theo version trong [README](../README.md#cucumber-theo-api-version).

Browser metrics/render profiler hiện dùng fixture SQL SQLite; `CATALOG_BDD_METRICS=1` chỉ hỗ trợ v1, runner từ chối
v2/dual trước khi khởi động service.
