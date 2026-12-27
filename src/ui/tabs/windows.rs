//! Windows 上把文件拖给别的程序。

use std::path::Path;

use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{DROPEFFECT_COPY, IDropSource};
use windows::Win32::UI::Shell::{
    BHID_DataObject, IShellItem, SHCreateItemFromParsingName, SHDoDragDrop,
};
use windows::core::{HSTRING, Result};

/// 从现在按着的左键开始拖，松开或按 Esc 后才返回。只许复制，原文件不动。
///
/// 其间会处理窗口消息，绝不能在 GPUI 的更新里调用。
pub fn drag_file(path: &Path) -> Result<()> {
    // SAFETY: 在主线程调用，GPUI 启动时已经初始化过 OLE。
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path), None)?;
        // 和资源管理器给出的一样，各种程序都认得。
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        // 不给拖放源，系统用自带的，图标和光标也由它画。
        SHDoDragDrop(None, &data, None::<&IDropSource>, DROPEFFECT_COPY)?;
    }
    Ok(())
}
