//! 暂存架：记着拖进来的文件在哪，不复制也不移动。存在数据目录的 `shelf.json`。

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::settings::write_safely;

/// 最多放多少个。再多一条横排也找不到了。
pub const LIMIT: usize = 50;
const FILE: &str = "shelf.json";

#[derive(Debug, Default)]
pub struct Shelf {
    /// 先放的在前。
    files: Vec<PathBuf>,
}

/// 放进来之后的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Added {
    pub new: usize,
    /// 放满了，没放进来的。
    pub refused: usize,
}

impl Shelf {
    /// 文件不存在时是空的；读不懂的改名留底。
    pub fn load(dir: &Path) -> Self {
        let path = dir.join(FILE);
        let Ok(text) = fs::read_to_string(&path) else {
            return Self::default();
        };
        let files = serde_json::from_str(&text).unwrap_or_else(|error| {
            eprintln!("暂存的文件读不懂，从空的开始：{error}");
            let _ = fs::rename(&path, dir.join("shelf.broken.json"));
            Vec::new()
        });
        Self { files }
    }

    pub fn save(&self, dir: &Path) -> io::Result<()> {
        write_safely(dir, FILE, &serde_json::to_vec_pretty(&self.files)?)
    }

    pub fn files(&self) -> &[PathBuf] {
        &self.files
    }

    /// 已经在架上的不重复放。
    pub fn add(&mut self, files: &[PathBuf]) -> Added {
        let mut added = Added::default();
        for file in files {
            // 名字不是合法文字的存不下来。
            if self.files.contains(file) || file.to_str().is_none() {
                continue;
            }
            if self.files.len() < LIMIT {
                self.files.push(file.clone());
                added.new += 1;
            } else {
                added.refused += 1;
            }
        }
        added
    }

    pub fn remove(&mut self, file: &Path) {
        self.files.retain(|held| held != file);
    }

    pub fn clear(&mut self) {
        self.files.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_file_once_in_order_and_survives_a_restart() {
        let dir = std::env::temp_dir().join(format!("xhot-notes-shelf-{}", std::process::id()));
        let mut shelf = Shelf::load(&dir);
        assert!(shelf.files().is_empty());
        let [a, b] = ["/甲.png", "/乙 1.pdf"].map(PathBuf::from);
        assert_eq!(shelf.add(&[a.clone(), b.clone(), a.clone()]).new, 2);
        assert_eq!(shelf.add(std::slice::from_ref(&b)).new, 0);
        shelf.save(&dir).unwrap();
        assert_eq!(Shelf::load(&dir).files(), [a.clone(), b.clone()]);
        shelf.remove(&a);
        assert_eq!(shelf.files(), [b]);

        fs::write(dir.join(FILE), "{").unwrap();
        assert!(Shelf::load(&dir).files().is_empty());
        assert!(dir.join("shelf.broken.json").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_full_shelf_says_how_many_it_refused() {
        let files: Vec<PathBuf> = (0..LIMIT + 3).map(|n| format!("/{n}").into()).collect();
        let mut shelf = Shelf::default();
        let expected = Added {
            new: LIMIT,
            refused: 3,
        };
        assert_eq!(shelf.add(&files), expected);
        assert_eq!(shelf.files().len(), LIMIT);
    }
}
