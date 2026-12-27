#![cfg_attr(windows, windows_subsystem = "windows")]

use std::fs::{self, File, TryLockError};
use std::path::PathBuf;

use xhot_notes::ui;

/// 设置和标签状态放这里。开发时可用环境变量换一个，笔记也会跟着放进去，免得动到真实数据。
fn folders() -> Option<ui::Folders> {
    if let Some(dir) = std::env::var_os("XHOT_NOTES_DATA_DIR").map(PathBuf::from) {
        return Some(ui::Folders {
            notes: dir.join("notes"),
            state: dir,
        });
    }
    Some(ui::Folders {
        notes: dirs::document_dir()?.join("XHot Notes"),
        state: dirs::data_dir()?.join("xhot-notes"),
    })
}

fn main() {
    let Some(folders) = folders() else {
        eprintln!("找不到系统的数据目录");
        std::process::exit(1);
    };
    // 同时开两个会互相覆盖数据，锁一直持有到进程结束。
    let state = &folders.state;
    let lock = fs::create_dir_all(state).and_then(|()| File::create(state.join("lock")));
    if let Ok(lock) = &lock
        && let Err(TryLockError::WouldBlock) = lock.try_lock()
    {
        eprintln!("XHot Notes 已经在运行");
        return;
    }
    gpui_platform::application().run(move |cx| ui::open(folders, ui::real_mouse(), cx));
}
