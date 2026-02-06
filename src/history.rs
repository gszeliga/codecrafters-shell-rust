use std::{
    env,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Write},
};

pub struct History {}

impl History {
    fn read_fd() -> io::Result<File> {
        if let Some(mut history_path) = env::home_dir() {
            history_path.push(".my_history");
            File::open(history_path.as_path())
        } else {
            io::Result::Err(io::Error::other("history error"))
        }
    }

    fn write_fd() -> io::Result<File> {
        if let Some(mut history_path) = env::home_dir() {
            history_path.push(".my_history");

            match OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(history_path.as_path())
            {
                Ok(file) => Ok(file),
                Err(_) => OpenOptions::new().append(true).open(history_path.as_path()),
            }
        } else {
            io::Result::Err(io::Error::other("history error"))
        }
    }

    pub fn push(cmd: String) {
        if let Ok(mut history_file) = Self::write_fd() {
            writeln!(history_file, "{}", cmd).unwrap();
        }
    }

    pub fn list() -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        if let Ok(history_file) = Self::read_fd() {
            for line in BufReader::new(history_file).lines().map_while(Result::ok) {
                lines.push(line);
            }
        }

        lines
    }
}
