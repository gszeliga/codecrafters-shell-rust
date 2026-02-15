use std::{
    collections::{btree_map::Entry, vec_deque::Iter},
    env,
    fs::{File, OpenOptions},
    io::{self, BufRead, BufReader, Read},
    path::Path,
};

use rustyline::history::{FileHistory, History as RlHistory};

pub struct History<'a> {
    fh: &'a mut FileHistory,
}

impl<'a> History<'a> {
    pub fn wrap(v: &'a mut FileHistory) -> History {
        History {
            fh: v, // FIXME make it lazy
        }
    }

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

    // pub fn push(&mut self, cmd: String) {
    //     self.entries.push(cmd);

    //     // if let Ok(mut history_file) = Self::write_fd() {
    //     //     writeln!(history_file, "{}", cmd).unwrap();
    //     // }
    // }

    pub fn load(&mut self, path: &String) {
        let _ = self.fh.load(Path::new(path));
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
