# Local SQLx SQLite compatibility patch

This is the crates.io `sqlx-sqlite` 0.9.0 source, with one manifest-only
change: widen `libsqlite3-sys` from `<0.38.0` to `<0.40.0`. This allows Cargo
to select `libsqlite3-sys` 0.39.1, which contains the SQLite security fix.

The widened range matches the current upstream SQLx manifest. Remove this local
patch after a released SQLx version includes that range.

Upstream: <https://github.com/transact-rs/sqlx>
Crates.io release source commit: `003b698e99e024f3621b8043a2426fde5b741171`
