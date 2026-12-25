//! Date-folder file writer used by the API tracing subscriber.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
};
use time::OffsetDateTime;

pub struct DailyDirectoryWriter {
    root: PathBuf,
    file_name: String,
    day: String,
    file: File,
}

impl DailyDirectoryWriter {
    pub fn new(
        root: impl Into<PathBuf>,
        file_name: impl Into<String>,
    ) -> io::Result<Self> {
        let root = root.into();
        let file_name = file_name.into();
        let day = current_day();
        let file = open_daily_file(&root, &day, &file_name)?;
        Ok(Self { root, file_name, day, file })
    }

    fn rotate_if_needed(&mut self) -> io::Result<()> {
        let day = current_day();
        if day != self.day {
            self.file = open_daily_file(&self.root, &day, &self.file_name)?;
            self.day = day;
        }
        Ok(())
    }
}

impl Write for DailyDirectoryWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        self.rotate_if_needed()?;
        self.file.write(buffer)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

fn open_daily_file(
    root: &Path,
    day: &str,
    file_name: &str,
) -> io::Result<File> {
    let directory = root.join(day);
    fs::create_dir_all(&directory)?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .open(directory.join(file_name))
}

fn current_day() -> String {
    let now = OffsetDateTime::now_utc();
    format!(
        "{:04}-{:02}-{:02}",
        now.year(),
        u8::from(now.month()),
        now.day()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_to_application_file_inside_utc_date_folder() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let day = current_day();
        let path = directory.path().join(&day).join("log-api");
        let mut writer = DailyDirectoryWriter::new(directory.path(), "log-api")
            .expect("create daily writer");

        writer.write_all(b"API log line\n").expect("write log line");
        writer.flush().expect("flush log file");

        assert_eq!(
            fs::read_to_string(path).expect("read log file"),
            "API log line\n"
        );
    }
}
