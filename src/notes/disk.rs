//! 读写单个笔记文件。原则：先写好临时文件再替换；绝不覆盖没读过的内容；不跟随符号链接。

use std::fs::{self, File, Metadata, OpenOptions};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const EXTENSION: &str = ".md";
/// 名字固定，强制退出留下的那一个下次会被覆盖，不会越攒越多。
const TEMPORARY: &str = ".xhot-notes.tmp";
/// 再大的不会是手写的笔记，读进来只会卡住界面。
const LARGEST: u64 = 16 * 1024 * 1024;

/// 不读内容就能看出文件变没变。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp {
    pub modified: SystemTime,
    len: u64,
    /// 元数据改动时间，能发现「改了内容又把修改时间改回去」。Windows 上没有，恒为 0。
    changed: (i64, i64),
    /// 改名后不变的编号：Unix 是 inode；Windows 不打开文件拿不到编号，用创建时间代替。
    pub key: u64,
}

impl Stamp {
    fn of(meta: &Metadata) -> io::Result<Self> {
        #[cfg(unix)]
        let (key, changed) = {
            use std::os::unix::fs::MetadataExt as _;
            (meta.ino(), (meta.ctime(), meta.ctime_nsec()))
        };
        #[cfg(windows)]
        let (key, changed) = {
            use std::os::windows::fs::MetadataExt as _;
            (meta.creation_time(), (0, 0))
        };
        Ok(Self {
            modified: meta.modified()?,
            len: meta.len(),
            changed,
            key,
        })
    }

    fn same_content(&self, other: &Self) -> bool {
        self.modified == other.modified && self.len == other.len
    }

    /// 换了名字的是不是同一个文件。创建时间可能撞上，所以 Windows 上还要看内容有没有动。
    pub fn is_same_file(&self, other: &Self) -> bool {
        self.key == other.key && (cfg!(unix) || self.same_content(other))
    }

    /// 我们自己挪动过文件以后的新样子。这期间内容被别人动过就保留旧的，让下次检查去发现。
    pub fn moved_to(self, path: &Path) -> Self {
        let now = fs::symlink_metadata(path).and_then(|meta| Self::of(&meta));
        now.ok()
            .filter(|now| now.same_content(&self))
            .unwrap_or(self)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Newline {
    #[default]
    Lf,
    CrLf,
    Cr,
}

/// 文件原来的写法，存回去时照旧。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Format {
    newline: Newline,
    bom: bool,
}

impl Format {
    fn encode(self, text: &str) -> Vec<u8> {
        let body = match self.newline {
            Newline::Lf => text.to_owned(),
            Newline::CrLf => text.replace('\n', "\r\n"),
            Newline::Cr => text.replace('\n', "\r"),
        };
        let bom = if self.bom { "\u{feff}" } else { "" };
        format!("{bom}{body}").into_bytes()
    }

    fn decode(text: &str) -> (String, Self) {
        let bom = text.starts_with('\u{feff}');
        let text = text.strip_prefix('\u{feff}').unwrap_or(text);
        let pairs = text.matches("\r\n").count();
        let lines = text.matches('\n').count();
        let newline = if lines == 0 && text.contains('\r') {
            Newline::Cr
        } else if pairs * 2 > lines {
            Newline::CrLf
        } else {
            Newline::Lf
        };
        (unify(text), Self { newline, bom })
    }
}

/// 内存里一律用 `\n`。
pub fn unify(text: &str) -> String {
    if text.contains('\r') {
        text.replace("\r\n", "\n").replace('\r', "\n")
    } else {
        text.to_owned()
    }
}

pub fn digest(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

#[derive(Debug)]
pub struct Loaded {
    pub text: String,
    pub format: Format,
    pub stamp: Stamp,
}

#[derive(Debug)]
pub enum Found {
    Text(Loaded),
    /// 有东西，但不是我们读得懂的笔记：不是 UTF-8、太大、符号链接、文件夹等。
    Foreign,
    Missing,
}

pub fn read(path: &Path) -> io::Result<Found> {
    checkpoint(Step::Read)?;
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(Found::Missing),
        Err(error) => return Err(error),
    };
    if !meta.is_file() || meta.len() > LARGEST {
        return Ok(Found::Foreign);
    }
    // 先记样子再读：读的途中被改了，下次检查会看出不一样。
    let stamp = Stamp::of(&meta)?;
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    File::open(path)?.read_to_end(&mut bytes)?;
    Ok(match String::from_utf8(bytes) {
        Ok(text) => {
            let (text, format) = Format::decode(&text);
            Found::Text(Loaded {
                text,
                format,
                stamp,
            })
        }
        Err(_) => Found::Foreign,
    })
}

/// 目录这一层的 `.md` 文件。中途出错就整个算失败，免得把没列到的当成被删了。
pub fn scan(dir: &Path) -> io::Result<Vec<(String, Stamp)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        // 点开头的包括 macOS 在移动硬盘上留的 `._笔记.md`，不是笔记。
        if name.starts_with('.') || stem(&name).is_none() {
            continue;
        }
        match entry.metadata() {
            Ok(meta) if meta.is_file() => found.push((name, Stamp::of(&meta)?)),
            Ok(_) => {}
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
    }
    Ok(found)
}

/// 去掉 `.md`；不是 `.md` 文件返回 `None`。
pub fn stem(file: &str) -> Option<&str> {
    let at = file.len().checked_sub(EXTENSION.len())?;
    let (stem, extension) = file.split_at_checked(at)?;
    extension
        .eq_ignore_ascii_case(EXTENSION)
        .then_some(stem)
        .filter(|stem| !stem.is_empty())
}

/// 清掉上次强制退出时没写完的临时文件。
pub fn clean(dir: &Path) {
    let _ = fs::remove_file(dir.join(TEMPORARY));
}

/// 把内容完整写进临时文件。`like` 是将被它替换的文件，权限和访达标签照抄。
pub fn stage(dir: &Path, text: &str, format: Format, like: Option<&Path>) -> io::Result<PathBuf> {
    let path = dir.join(TEMPORARY);
    clean(dir);
    let written = (|| {
        let bytes = format.encode(text);
        // 只新建：万一有人在这里放了符号链接，也不会顺着写出去。
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        let half = bytes.len() / 2;
        file.write_all(&bytes[..half])?;
        checkpoint(Step::Write)?;
        file.write_all(&bytes[half..])?;
        if let Some(like) = like {
            imitate(like, &path)?;
        }
        // 不等落盘就替换，断电后可能得到一个空文件。
        file.sync_all()
    })();
    if let Err(error) = written {
        clean(dir);
        return Err(error);
    }
    Ok(path)
}

fn imitate(from: &Path, to: &Path) -> io::Result<()> {
    fs::set_permissions(to, fs::metadata(from)?.permissions())?;
    #[cfg(target_os = "macos")]
    {
        let (from, to) = (c_path(from)?, c_path(to)?);
        // SAFETY：两个路径都是有效的 C 字符串，状态参数允许为空。
        // 抄不了标签不值得让保存失败，所以不看结果。
        unsafe {
            libc::copyfile(
                from.as_ptr(),
                to.as_ptr(),
                std::ptr::null_mut(),
                libc::COPYFILE_XATTR | libc::COPYFILE_ACL,
            );
        }
    }
    Ok(())
}

/// 替换已有的文件。`seen` 是刚读到的样子；写临时文件这段时间里又被别人改了就返回 `None`，不动它。
pub fn replace(
    dir: &Path,
    file: &str,
    text: &str,
    format: Format,
    seen: Stamp,
) -> io::Result<Option<Stamp>> {
    let target = dir.join(file);
    // 替换只需要目录的权限，会绕过文件自己的只读，所以先问一句。
    writable(&target)?;
    let staged = stage(dir, text, format, Some(&target))?;
    let moved = (|| {
        let ours = stamp(&staged)?;
        checkpoint(Step::Replace)?;
        if stamp(&target).ok() != Some(seen) {
            return Ok(None);
        }
        fs::rename(&staged, &target)?;
        Ok(Some(ours.moved_to(&target)))
    })();
    if !matches!(moved, Ok(Some(_))) {
        clean(dir);
    }
    moved
}

pub fn remove(path: &Path) -> io::Result<()> {
    checkpoint(Step::Remove)?;
    writable(path)?;
    fs::remove_file(path)
}

pub fn stamp(path: &Path) -> io::Result<Stamp> {
    Stamp::of(&fs::symlink_metadata(path)?)
}

/// 两个名字指的是不是同一个文件。
pub fn is_same(a: &Path, b: &Path) -> bool {
    matches!((stamp(a), stamp(b)), (Ok(a), Ok(b)) if a == b)
}

fn writable(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path)?.permissions().readonly() {
        return Err(io::Error::new(ErrorKind::PermissionDenied, "文件是只读的"));
    }
    Ok(())
}

/// 改名，目标已存在时返回 `AlreadyExists` 而不是覆盖。
pub fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    checkpoint(Step::Rename)?;
    match rename_exclusive(from, to) {
        Err(error) if error.kind() != ErrorKind::AlreadyExists => {}
        done => return done,
    }
    // 有的文件系统（exFAT、网络盘）不支持一步完成，只能先看再改。
    if fs::symlink_metadata(to).is_ok() {
        return Err(ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}

#[cfg(target_os = "macos")]
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    let (from, to) = (c_path(from)?, c_path(to)?);
    // SAFETY：两个路径都是有效的 C 字符串。
    match unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_EXCL) } {
        0 => Ok(()),
        _ => Err(io::Error::last_os_error()),
    }
}

#[cfg(target_os = "macos")]
fn c_path(path: &Path) -> io::Result<std::ffi::CString> {
    use std::os::unix::ffi::OsStrExt as _;
    Ok(std::ffi::CString::new(path.as_os_str().as_bytes())?)
}

#[cfg(windows)]
fn rename_exclusive(from: &Path, to: &Path) -> io::Result<()> {
    use std::os::windows::ffi::OsStrExt as _;
    use windows_sys::Win32::Storage::FileSystem::MoveFileExW;
    let wide = |path: &Path| -> Vec<u16> { path.as_os_str().encode_wide().chain([0]).collect() };
    let (from, to) = (wide(from), wide(to));
    // SAFETY：两个路径都以 0 结尾。不带「允许覆盖」的标志。
    match unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } {
        0 => Err(io::Error::last_os_error()),
        _ => Ok(()),
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
fn rename_exclusive(_: &Path, _: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}

/// 可能出岔子的几步，测试在这里模拟磁盘满、文件被占用、别人刚好插一脚。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Read,
    Write,
    Replace,
    Rename,
    Remove,
}

#[cfg(test)]
pub type Hook = Box<dyn FnMut(Step) -> io::Result<()>>;

#[cfg(test)]
thread_local! {
    pub static HOOK: std::cell::RefCell<Option<Hook>> = const { std::cell::RefCell::new(None) };
}

fn checkpoint(_step: Step) -> io::Result<()> {
    #[cfg(test)]
    if let Some(hook) = HOOK.with_borrow_mut(Option::take) {
        let mut hook = hook;
        let result = hook(_step);
        HOOK.set(Some(hook));
        return result;
    }
    Ok(())
}
