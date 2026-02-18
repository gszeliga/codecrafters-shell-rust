use std::{
    env,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Read, Write},
    path::Path,
};

use rustyline::history::{FileHistory, History as RlHistory};

pub struct History<'a> {
    fh: &'a mut FileHistory,
}

impl<'a> History<'a> {
    pub fn wrap(fh: &'a mut FileHistory) -> History<'a> {
        History { fh }
    }

    fn read_fd() -> io::Result<File> {
        if let Some(mut history_path) = env::home_dir() {
            history_path.push(".my_history");
            File::open(history_path.as_path())
        } else {
            io::Result::Err(io::Error::other("history error"))
        }
    }

    fn write_fd(path: &Path) -> io::Result<File> {
        match OpenOptions::new().create_new(true).write(true).open(path) {
            Ok(file) => Ok(file),
            Err(_) => OpenOptions::new().append(true).open(path),
        }
    }

    pub fn load(&mut self, path: &String) {
        let _ = self.fh.load(Path::new(path));
    }

    pub fn flush_to_disk(&mut self) {
        // if HISTFILE is present, then we flush mem history to disk
        if let Ok(file) = env::var("HISTFILE") {
            self.append(&file);
        }
    }

    pub fn append(&mut self, path: &String) {
        // rustyline writes a version as first line. That screws everything up
        self.write(path);
        let _ = self.fh.clear(); // flush mem history once done writting
    }

    pub fn write(&mut self, path: &String) {
        // rustyline writes a version as first line. That screws everything up. That's why we need to do our own thing
        if let Ok(mut history_file) = Self::write_fd(Path::new(path)) {
            for h in self.fh.iter() {
                let _ = writeln!(history_file, "{}", h);
            }
        }
    }

    pub fn list(&self, limit: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut take_last_n = 0;
        let entries: Vec<&String> = self.fh.iter().collect();

        // take last N
        if limit > 0 {
            take_last_n = entries.len() - limit;
        }

        let mut idx = take_last_n + 1;

        for line in entries[take_last_n..].iter() {
            lines.push(format!("{:>5}  {}", idx, line));
            idx += 1;
        }

        lines

        // let mut lines: Vec<String> = Vec::new();
        // if let Ok(history_file) = Self::read_fd() {
        //     let entries: Vec<String> = BufReader::new(history_file)
        //         .lines()
        //         .map_while(Result::ok)
        //         .collect();

        //     let mut take_from = 0;
        //     if limit > 0 {
        //         take_from = entries.len() - limit;
        //     }

        //     for (idx, line) in entries.iter().enumerate() {
        //         if idx >= take_from {
        //             let l = format!("{:>5}  {}", idx + 1, line);
        //             lines.push(l);
        //         }
        //     }
        // }

        // lines
    }
}
