# Catalog Web

Leptos CSR/WASM + Tailwind, gọi Catalog API qua REST. Hỗ trợ theme sáng/tối,
locale en/vi; bản **lab** có Source/Performance, bản **admin** chỉ có nghiệp vụ.
Frontend là Cargo workspace riêng. **Chạy các lệnh dưới từ repository root.**

## Cài đặt và chạy local

Cần Rust stable, Node.js/pnpm và [Catalog API](../catalog-api/README.md) đã cấu hình.

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk --version 0.22.1
pnpm --dir apps/catalog-web install --frozen-lockfile
test -f apps/catalog-web/.env || cp apps/catalog-web/.env.example apps/catalog-web/.env

make dev       # API PostgreSQL debug + web + Tailwind watch, http://127.0.0.1:8080
```

Trong `apps/catalog-web/.env`:

```dotenv
CATALOG_API_URL=http://127.0.0.1:3000
CATALOG_API_VERSION=v1
```

Web đọc `CATALOG_API_VERSION` từ `.env` và nhúng làm version ưu tiên lúc build.
Biến môi trường shell/Make được ưu tiên hơn `.env`. Đổi version ưu tiên cần build lại.
Trước khi tải nghiệp vụ, web gọi `/api/versions/resolve`. API chọn version ưu tiên
hoặc đúng version liền trước nếu sẵn sàng. Request nghiệp vụ và Swagger dùng
version thực tế. Khi kết nối lại mà version thực tế thay đổi, web mở lại từ trang chủ.

Origin và version mặc định được nhúng lúc build: thay `.env` sẽ làm dev server build/reload;
bản release cần build lại. API phải cho phép origin web
qua `CORS_ALLOWED_ORIGIN`. Các lệnh Make hỗ trợ Node qua NVM.

### Vòng lặp development

```sh
make dev                   # API debug + web lab + CSS/Source watchers
make dev LAB=0             # Chỉ admin, tắt các trang học/Source/Performance
make dev API=0             # Chỉ chạy web khi API đã chạy sẵn
make check                 # Kiểm tra kiểu API/WASM, không đóng gói release
```

Ctrl+C hoặc `make stop` dừng tất cả tiến trình do lệnh tạo. Nếu đổi port, dùng
cùng `WEB_PORT` cho `make stop`. Không cần mở thêm CSS watcher.
File dev nằm ở `dist-dev/` hoặc `dist-dev-admin/` khi `LAB=0`; release vẫn ở
`dist/` và `dist-admin/`. API chạy debug, cần khởi động lại khi sửa backend.
Ví dụ/Rust Book trong `src/` tự cập nhật ở Source page qua watcher tích hợp;
không cần chạy thêm `source:watch`.

Sửa CSS chạy lại Tailwind và pipeline reload; Cargo dùng lại Rust đã biên dịch.
Sửa Rust, kể cả `inline_js`, cần biên dịch lại phần thay đổi. JS do wasm-bindgen
sinh trong dist không phải file nguồn để chỉnh sửa. Script trong `scripts/`
được bỏ qua; sửa script cần khởi động lại `make dev`.
Profile dev bỏ debug symbols, giữ incremental để giảm công việc đóng gói.
Lần đầu sau khi đổi profile sẽ tạo lại cache. Chỉ dùng `make build` khi cần
bundle release. Lệnh chuyên sâu và tương thích nằm ở `scripts/make/extra.mk`.

Icon REST API trên header và chấm trạng thái ở sidebar dùng chung kiểm tra
`GET /health`: vàng lúc kiểm tra ban đầu, xanh khi nhận `status: "ok"`, đỏ khi
lỗi hoặc quá 5 giây. Tự kiểm tra lại mỗi 5 giây, không cache hay hiện toast lỗi.

## Gherkin/Cucumber browser tests

Cần Chrome, ChromeDriver cùng major version, Trunk, Python 3 và curl.
Runner tự tạo DB SQLite riêng, build web, mở/dừng API, web server và driver;
không cần tự mở services hoặc reset DB dev.
`make test` chạy toàn bộ browser scenarios ở chế độ headless sau các Rust/API/Web
tests; dùng `make test-bdd` để chỉ chạy BDD.
Khi bật API v2/dual, runner chỉ đọc `CATALOG_V2_TEST_DATABASE_URL` từ
`apps/catalog-api/.env`; PostgreSQL phải đang chạy và user cần quyền tạo schema.
Các `DATABASE_URL_V1/V2` thường không được nạp vào BDD.

Trên Windows, gọi cùng hai Make target trong Git Bash. Runner kiểm tra bộ công cụ
native trước; nếu thiếu, runner thử default WSL distro và dùng cùng checkout khi
WSL đã cài đủ Rust (kèm target `wasm32-unknown-unknown`), Node/npm, Trunk,
Python 3, Chrome/ChromeDriver và `psql` (khi chạy API v2). WSL headed cần WSLg
hoặc X11. Runner không cài WSL hay package tự động. Nếu native và WSL đều chưa
sẵn sàng, lỗi sẽ liệt kê phần còn thiếu.
Chrome và ChromeDriver native phải có trong PATH hoặc đặt `CHROME_BINARY` và
`CHROMEDRIVER_BIN` trong `.env`; với WSL fallback có thể đặt
`CATALOG_BDD_WSL_CHROME_BINARY` và `CATALOG_BDD_WSL_CHROMEDRIVER_BIN`. Khi
đặt đường dẫn native trong Git Bash, dùng dạng `/c/Program Files/...` và quote
giá trị có khoảng trắng.

```sh
make test-bdd                              # Toàn bộ lab; mặc định headless
make test-bdd-headed                       # Toàn bộ lab; mở Chrome (Linux dùng Xephyr)
make test-bdd-headed FEATURE=products       # Chỉ Products; mở Chrome (Linux dùng Xephyr)
make test-bdd GROUP=orders                  # Nhóm products + orders + inventory qua @orders
CATALOG_BDD_VARIANT=admin make test-bdd
CATALOG_BDD_VARIANT=admin make test-bdd FEATURE=categories
```

`FEATURE` là tên file trong `tests/features/`, bỏ đuôi `.feature`.
`GROUP` là tag Gherkin; `GROUP=orders` chạy các scenario được gắn `@orders`
trong các file `.feature`, đồng thời lưu artifacts vào `artifacts/orders/`.
Có thể kết hợp `GROUP` với `FEATURE` để chỉ chạy tag đó trong một file.
`DELAY` tính bằng mili giây: `0` tắt, `1000` = 1 giây; giá trị sai/âm/overflow
về `0`. Delay áp dụng sau step đã thực thi, kể cả step lỗi; step skip không chờ.
Headed mode cần phiên desktop có GUI. Cucumber in output trực tiếp,
không dùng `--nocapture` hoặc `--name` với runner.

### Chạy headed mà không mất focus trên Linux X11

`make test-bdd-headed` build API, frontend và Cucumber runner trước. Khi web sẵn
sàng, target mở Xephyr rồi trả keyboard focus về cửa sổ đang dùng. Chrome
và các cửa sổ WebDriver chạy trong màn hình lồng, vẫn nhìn thấy bên trong
Xephyr nhưng không thể kích hoạt app trên desktop chính. Target tự đóng Xephyr
khi Cucumber kết thúc và vẫn dùng services cùng DB disposable do runner quản lý.

Script `test-bdd-xephyr.sh` cũng có thể bọc một lệnh headed tùy chỉnh:

```sh
bash scripts/test-bdd-xephyr.sh -- env CATALOG_BDD_HEADED=1 make test-bdd FEATURE=products
```

Cần cài `Xephyr`, `xauth`, `xdotool`, `xdpyinfo`, `mcookie` và `timeout`. Chạy
target từ terminal desktop X11; native Wayland chưa hỗ trợ tự trả focus. Mặc
định target tự chọn display trống đầu tiên trong dải `:90`–`:109` và dùng màn
hình `1440x1000`; có thể chọn display cụ thể bằng
`CATALOG_BDD_XEPHYR_DISPLAY=:110` hoặc
`CATALOG_BDD_XEPHYR_SCREEN=1280x900` nếu cần.

### Lưu tùy chọn cho các lần sau

Sửa **`apps/catalog-web/.env`** một lần, ví dụ:

```dotenv
CATALOG_BDD_HEADED=1
CATALOG_BDD_STEP_DELAY_MS=5000
# Chỉ thêm nếu cần chọn driver/browser ngoài PATH:
# CHROMEDRIVER_BIN=/absolute/path/to/chromedriver
# CHROME_BINARY=/usr/bin/google-chrome
```

Sau đó chỉ cần `make test-bdd`. Terminal/Make ưu tiên hơn `.env`;
`make test-bdd DELAY=0` tạm tắt delay. Xem các giá trị mẫu trong
[.env.example](.env.example).

### Log và xử lý lỗi

Đặt đường dẫn log trong `apps/catalog-web/.env`:

```dotenv
CATALOG_BDD_LOG_ROOT=logs/test-catalog-bdd
```

Runner tự tạo `logs/test-catalog-bdd/` ở **repo root**, cùng cấp với `apps/`;
không cần sudo. Đường dẫn tương đối luôn tính từ repo root, kể cả khi chạy từ IDE.
Log trong project phải nằm dưới `logs/` (đã Git ignore); vẫn có thể dùng đường dẫn
tuyệt đối ngoài project nếu cần.
Mỗi lượt in `logs/test-catalog-bdd/YYYY-MM-DD/HH.MM.SS.mmm/`, chứa
`run.log`, `cucumber.log`, `exit-code.txt`, service logs và `artifacts/`
(screenshot/HTML, tên theo feature và scenario đang chạy).
PASS cần toàn bộ scenarios xanh **và exit 0**.

| Lỗi | Cách xử lý |
|---|---|
| Port API/web đang bận | Mặc định 3303/8083; đặt `CATALOG_BDD_API_PORT` / `CATALOG_BDD_WEB_PORT` trong `.env` |
| Port ChromeDriver đang bận | Mặc định 4446 tự chuyển sang cổng trống; nếu đã đặt `CATALOG_BDD_DRIVER_PORT`, đổi hoặc bỏ giá trị cố định |
| `session not created` / driver Snap | Kiểm tra phiên bản Chrome/driver; đặt `CHROMEDRIVER_BIN` đúng executable |
| `Blocking waiting for file lock` | Cargo đang chờ build khác hoàn tất |

Workflow đã bật push/PR và `workflow_dispatch` cho cả lab/admin;
chưa xác minh kết quả chạy trên GitHub trong đợt rà soát này.

## Build và kiểm tra code

```sh
make test         # Root + API + Web native tests
make check        # Type-check API + frontend WASM
make fmt          # Format Rust và Leptos toàn project
make build        # Build API + Web lab release
```

Có thể ghi đè `CATALOG_API_URL` và `CATALOG_API_VERSION` khi build cho môi trường triển khai.
Static hosting cần SPA fallback, WASM MIME và cache policy; xem
[deploy/nginx.conf](deploy/nginx.conf). Kiểm tra hosting local (cần nginx):

```sh
python3 apps/catalog-web/scripts/check-hosting.py apps/catalog-web/dist-admin
```

## Source và tài liệu

`src/app/`: shell/router; `src/pages/`: các trang; `src/components/`: UI dùng chung;
`src/api.rs`: REST; `src/i18n.rs`: locale; `tests/bdd/`: browser steps.

[Docs](../../docs/README.md) · [Localization](../../docs/web.md#localization-and-display-formatting) ·
[Accessibility/Orca](../../docs/web.md#accessibility) ·
[Optimization](../../docs/web.md#optimization) ·
[Testing/Slow Motion](../../docs/web.md#testing-and-bdd)

## Phiếu đơn hàng

Ở danh sách Orders hoặc trang chi tiết, chọn **Xem phiếu đơn hàng** để mở modal.
Liên kết **Mở toàn trang** dẫn tới `/orders/{id}/invoice`, có thể tải
lại trực tiếp. Chọn **In** hoặc **Lưu PDF** để mở hộp thoại in A4. Khi lưu file,
chọn **Save as PDF** làm đích in.

Cấu hình thông tin công khai của bên bán trong `apps/catalog-web/.env` hoặc
truyền biến môi trường khi build. Mỗi giá trị nằm trên một dòng.

```dotenv
CATALOG_INVOICE_SELLER_NAME="Tên cửa hàng"
CATALOG_INVOICE_SELLER_LOGO="/favicon.svg"
CATALOG_INVOICE_SELLER_ADDRESS="Địa chỉ cửa hàng"
CATALOG_INVOICE_SELLER_CONTACT="Email hoặc số điện thoại"
```

Nếu bỏ trống, phiếu dùng tên và logo ứng dụng, đồng thời ẩn các dòng địa chỉ và liên hệ.
Khi dùng logo riêng, phục vụ file ảnh trên cùng origin với frontend.
Chạy `make test-bdd FEATURE=invoice` để kiểm tra modal, route và tạo hiện vật PDF
bằng Chromium headless. Có thể cài `pdftotext` (Poppler) để test kiểm tra thêm
văn bản và header lặp trong file PDF.
