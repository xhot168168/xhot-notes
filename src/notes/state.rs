//! 哪些标签开着、哪些名字是手动取的。丢了也不影响笔记本身。

use std::collections::BTreeMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::Path;

use serde::{Deserialize, Serialize};

const FILE: &str = "notes.json";

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// 都用文件名指代，内存里的编号不跨越重启。
    pub tabs: Vec<String>,
    pub active: Option<String>,
    pub notes: BTreeMap<String, Record>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// 手动取的名字，不跟着内容变。
    pub pinned: bool,
    /// 没运行时文件被改了名，靠它认出来。
    pub key: u64,
}

/// 每个笔记文件夹各记一份，换走再换回来时原来的标签还在。
type Folders = BTreeMap<String, State>;

impl State {
    /// 文件夹 `notes` 的状态，记在 `dir` 里。
    pub fn load(dir: &Path, notes: &Path) -> Self {
        Self::load_all(dir)
            .remove(&*notes.to_string_lossy())
            .unwrap_or_default()
    }

    /// 读不懂就改名留底，从头开始。
    fn load_all(dir: &Path) -> Folders {
        let path = dir.join(FILE);
        let read = match fs::read(&path) {
            Err(error) if error.kind() == ErrorKind::NotFound => return Folders::new(),
            read => read,
        };
        let parsed = read.and_then(|bytes| Ok(serde_json::from_slice(&bytes)?));
        parsed.unwrap_or_else(|error| {
            eprintln!("标签状态读不懂，改用默认值：{error}");
            // 留底不互相覆盖。
            let backup = (1..)
                .map(|n| dir.join(format!("notes.broken-{n}.json")))
                .find(|backup| !backup.exists());
            if let Some(backup) = backup {
                let _ = fs::rename(&path, backup);
            }
            Folders::new()
        })
    }

    pub fn save(&self, dir: &Path, notes: &Path) -> io::Result<()> {
        fs::create_dir_all(dir)?;
        let mut all = Self::load_all(dir);
        all.insert(notes.to_string_lossy().into_owned(), self.clone());
        let temporary = dir.join("notes.json.tmp");
        // 不等落盘：每次切标签都会写，断电时最坏只是丢标签顺序。
        fs::write(&temporary, serde_json::to_vec_pretty(&all)?)?;
        fs::rename(temporary, dir.join(FILE))
    }
}
