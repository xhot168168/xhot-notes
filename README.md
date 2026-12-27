<p align="center">
  <img src="./assets/readme/hero.svg" width="100%" alt="XHot Notes：住在屏幕刘海里的笔记。动画里鼠标移到屏幕顶部，刘海展开成一块笔记面板，移开就收回去。">
</p>

<p align="center">
  <a href="#下载">下载</a> ·
  <a href="#怎么用">怎么用</a> ·
  <a href="#笔记存在哪">笔记存在哪</a>
</p>

XHot Notes 把笔记放进屏幕顶部的刘海，支持 macOS 和 Windows。鼠标移上去就展开，记完移开就收起，不用切换窗口。没有刘海的屏幕会在顶部画一个，也可以在设置里关掉。

<p align="center">
  <img src="./assets/readme/features.svg" width="100%" alt="三个功能：文件拖到刘海上暂存，要用再拖走；标题和正文一起搜；8 种主题色，浅色深色，三档大小。">
</p>

## 怎么用

- **打开**：鼠标停在刘海上，或按快捷键：macOS 是 <kbd>⌃</kbd><kbd>⌥</kbd><kbd>N</kbd>，Windows 是 <kbd>Alt</kbd><kbd>Shift</kbd><kbd>N</kbd>。点进去写字后，点外面或按 <kbd>Esc</kbd> 才收起。
- **写**：支持常用的 Markdown，输入时直接显示成样式。写算式时，在末尾打一个 `=` 就出结果。停下来会自动保存。
- **换一篇**：点顶部的标签，或在触控板上左右滑。关掉标签只是收起来，在「全部笔记」里还能找到。
- **发给别人**：把标签拖进聊天窗口或文件夹，拖出去的就是一个 `.md` 文件。
- **右键标签**：重命名、复制或删除。删除的笔记会进废纸篓，也可以马上撤销。
- **暂存文件**：把文件拖到刘海上松手，要用时再拖出去。这里只记下位置，不复制也不移动原文件。

## 笔记存在哪

每篇笔记是一个普通的 `.md` 文件，默认放在「文稿」（Windows 是「文档」）里的 `XHot Notes` 文件夹，可以在设置里换位置。用别的编辑器改了，这里会自动更新；两边同时改动时，两份都会留下。

XHot Notes 不联网，也不收集任何数据。

## 下载

当前版本 0.1.0，点击按钮直接下载：

<p align="center">
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.0/xhot-notes-0.1.0-macos-apple-silicon.dmg"><img src="./assets/readme/download-macos-apple-silicon.svg" width="32%" alt="下载 macOS 版，Apple 芯片"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.0/xhot-notes-0.1.0-macos-intel.dmg"><img src="./assets/readme/download-macos-intel.svg" width="32%" alt="下载 macOS 版，Intel"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.0/xhot-notes-0.1.0-windows-x64-setup.exe"><img src="./assets/readme/download-windows.svg" width="32%" alt="下载 Windows 版，64 位"></a>
</p>

需要 macOS 12 或 Windows 10 及以上。不确定 Mac 是哪种芯片，点屏幕左上角的苹果菜单 →「关于本机」查看。

- **macOS**：首次启动时右键点击应用，选择「打开」。如果仍然被拦截，前往「系统设置 → 隐私与安全性」，点「仍要打开」。
- **Windows**：SmartScreen 提示时点「更多信息 → 仍要运行」。

打开后没有窗口，也不进程序坞，看屏幕顶部的刘海，或菜单栏、托盘里的小火苗。

## 从源码运行

需要 [Rust](https://rustup.rs)。macOS 要装 Xcode，Windows 要装 Visual Studio 生成工具（含 Windows SDK）。

```bash
cargo run --release
```

## 许可

代码以 [MIT](./LICENSE) 授权。XHot 形象和图标[不在授权范围内](./assets/brand/LICENSE.md)，发布自己的版本时请换成你自己的。

交互参考了 [NotchNotes](https://github.com/oil-oil/NotchNotes)，没有使用它的代码和素材。
