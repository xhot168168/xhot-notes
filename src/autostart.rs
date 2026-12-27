//! 开机启动。开没开以系统里登记的为准，不另存一份，免得用户在系统设置里关掉后对不上。

use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Off,
    On,
    /// 登记了，但用户在系统设置里没有允许。
    Blocked,
    /// 不是安装好的程序，登记了也会指向随时会变的文件。
    Unavailable,
}

pub fn status() -> Status {
    if installed().is_none() {
        return Status::Unavailable;
    }
    system::status()
}

/// 失败时返回给人看的原因。
pub fn set(on: bool) -> Result<(), String> {
    let Some(program) = installed() else {
        return Err("not installed".into());
    };
    system::set(on, &program)
}

/// 程序的位置；直接从编译目录里运行的不算安装好的。
fn installed() -> Option<PathBuf> {
    let program = std::env::current_exe().ok()?;
    (!is_build_output(&program) && system::is_packaged()).then_some(program)
}

/// Cargo 会在编译目录里放这个标记。
fn is_build_output(program: &Path) -> bool {
    program
        .ancestors()
        .any(|dir| dir.join("CACHEDIR.TAG").exists())
}

#[cfg(target_os = "macos")]
mod system {
    use std::path::Path;

    use objc2::runtime::AnyClass;
    use objc2_foundation::NSBundle;
    use objc2_service_management::{SMAppService, SMAppServiceStatus};

    use super::Status;

    /// 这个接口要 macOS 13，更早的系统上没有。
    pub fn is_packaged() -> bool {
        NSBundle::mainBundle().bundleIdentifier().is_some()
            && AnyClass::get(c"SMAppService").is_some()
    }

    pub fn status() -> Status {
        // SAFETY: `is_packaged` 已确认系统有这个类。
        match unsafe { SMAppService::mainAppService().status() } {
            SMAppServiceStatus::Enabled => Status::On,
            SMAppServiceStatus::RequiresApproval => Status::Blocked,
            _ => Status::Off,
        }
    }

    pub fn set(on: bool, _: &Path) -> Result<(), String> {
        // SAFETY: 同上。
        let done = unsafe {
            let service = SMAppService::mainAppService();
            if on {
                service.registerAndReturnError()
            } else {
                service.unregisterAndReturnError()
            }
        };
        done.map_err(|error| error.localizedDescription().to_string())
    }
}

#[cfg(windows)]
mod system {
    use std::io;
    use std::os::windows::ffi::OsStrExt as _;
    use std::path::Path;
    use std::ptr::null_mut;

    use windows_sys::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_SUCCESS};
    use windows_sys::Win32::System::Registry::{
        HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
    };
    use windows_sys::w;

    use super::Status;

    const KEY: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
    const NAME: *const u16 = w!("XHot Notes");

    pub fn is_packaged() -> bool {
        true
    }

    pub fn status() -> Status {
        // SAFETY: 只问有没有这一项，不取内容。
        let found = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                KEY,
                NAME,
                RRF_RT_REG_SZ,
                null_mut(),
                null_mut(),
                null_mut(),
            )
        };
        if found == ERROR_SUCCESS {
            Status::On
        } else {
            Status::Off
        }
    }

    pub fn set(on: bool, program: &Path) -> Result<(), String> {
        let code = if on {
            // 路径里可能有空格，要带引号。
            let quote = u16::from(b'"');
            let mut command = vec![quote];
            command.extend(program.as_os_str().encode_wide());
            command.extend([quote, 0]);
            let size = (command.len() * 2) as u32;
            // SAFETY: 字符串以零结尾，长度按字节算。
            unsafe {
                RegSetKeyValueW(
                    HKEY_CURRENT_USER,
                    KEY,
                    NAME,
                    REG_SZ,
                    command.as_ptr().cast(),
                    size,
                )
            }
        } else {
            // SAFETY: 只删除自己写下的那一项。
            match unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, KEY, NAME) } {
                ERROR_FILE_NOT_FOUND => ERROR_SUCCESS,
                code => code,
            }
        };
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(io::Error::from_raw_os_error(code as i32).to_string())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_run_from_cargo_are_never_registered() {
        assert_eq!(status(), Status::Unavailable);
        assert!(set(true).is_err());
    }
}
