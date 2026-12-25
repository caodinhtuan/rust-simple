# Rust Simple - Documentation

Cập nhật **2026-11-12**. Tài liệu chia thành ba nhóm; lệnh chạy nhanh nằm trong
[README project](../README.md) và README của từng app.

## Overview

Project gồm CLI/thư viện học Rust, API Axum/SQLx và Web Leptos CSR/WASM.
API mặc định **v2/PostgreSQL**, **v1/SQLite** chọn riêng; frontend là workspace riêng.
Bản `lab` có learning/Source/Performance, bản admin phục vụ nghiệp vụ.

| Tài liệu                          | Nội dung                                                                                                                                      |
|-----------------------------------|-----------------------------------------------------------------------------------------------------------------------------------------------|
| [API](api.md)                     | Setup, backend architecture, database/business rules, PostgreSQL import, reset/seed, SQL optimization, dependency audit và trạng thái project |
| [Web](web.md)                     | UI/state, localization/display, browser BDD/Slow Motion/logs, accessibility, release/render optimization                                      |
| [Learning Rust](learning-rust.md) | Đọc source, ownership/async, TDD roadmap và performance thư viện học Rust                                                                     |

## Quick links

- [Cài đặt/chạy toàn app](../README.md) · [Chạy API](../apps/catalog-api/README.md) · [Chạy Web](../apps/catalog-web/README.md).
- [BDD và log](web.md#testing-and-bdd) · [Reset database](api.md#database-reset-and-demo-seed).
- [Trạng thái, evidence và backlog](api.md#project-status-and-production-backlog).
- [Kế hoạch invoice Orders](orders/invoice-plan.md) - đề xuất, chưa triển khai.
- [Kế hoạch refactor registry API version](api/version-registry-refactor-plan.md) - tách Cargo feature theo database và giữ fallback một bậc.
- [Kế hoạch chọn API v1/v2 và định tuyến backend](api/version-routing-plan.md) - kế hoạch lịch sử cho dual backend và Cucumber theo version.

Các lệnh trong docs chạy từ **repository root**, trừ khi ghi rõ khác.
Source/migrations/OpenAPI quyết định behavior thực tế; test/benchmark có ngày là
snapshot lịch sử, không phải kết quả chạy lại patch hiện tại.
