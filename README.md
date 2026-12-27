<p align="center">简体中文 | <a href="./README.en.md">English</a></p>

<p align="center">
  <img src="./assets/readme/hero.svg" width="100%" alt="XHot Notes：住在屏幕刘海里的笔记。动画里有一台笔记本电脑，鼠标移到屏幕顶部，刘海展开成一块深色的笔记面板，移开就收回去。">
</p>

<p align="center">
  <a href="#下载">下载</a> ·
  <a href="#使用方法">使用方法</a> ·
  <a href="#更新记录">更新记录</a> ·
  <a href="#赞助">赞助</a>
</p>

XHot Notes 是一个放在屏幕刘海里的笔记应用，支持 macOS 和 Windows。想记点什么的时候，把鼠标移到屏幕顶部，刘海就会展开成一块笔记面板。记完以后点一下别处，面板会收回去，你可以接着做刚才的事，不用来回切换窗口。

屏幕没有刘海也能用，XHot Notes 会在顶部中间画一个。不想看到它的话，可以在设置里关掉，屏幕顶边的中间仍然能唤起面板。

<p align="center">
  <img src="./assets/readme/features.svg" width="100%" alt="三个功能的截图：文件可以先放在刘海里，要用再拖走；搜索时标题和正文一起搜；有 8 种主题颜色，支持浅色和深色。">
</p>

## 下载

当前版本是 0.1.2，点击按钮就会开始下载。

<p align="center">
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.2/xhot-notes-0.1.2-macos-apple-silicon.dmg"><img src="./assets/readme/download-macos-apple-silicon.svg" width="32%" alt="下载 macOS 版，Apple 芯片"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.2/xhot-notes-0.1.2-macos-intel.dmg"><img src="./assets/readme/download-macos-intel.svg" width="32%" alt="下载 macOS 版，Intel"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.2/xhot-notes-0.1.2-windows-x64-setup.exe"><img src="./assets/readme/download-windows.svg" width="32%" alt="下载 Windows 版，64 位"></a>
</p>

系统需要 macOS 12 或 Windows 10 以上。如果不确定 Mac 用的是哪种芯片，可以点屏幕左上角的苹果菜单，在「关于本机」里查看。

安装包还没有代码签名，所以第一次打开时会被系统拦下来，需要手动允许一次：

- **macOS**：把应用拖进「应用程序」，先打开一次，再到「系统设置 → 隐私与安全性」里点「仍要打开」。
- **Windows**：看到 SmartScreen 的提示时，点「更多信息 → 仍要运行」。

XHot Notes 打开后没有单独的窗口，程序坞和任务栏里也看不到它。把鼠标移到屏幕顶部的刘海上，或者点菜单栏、托盘里的小火苗，就能打开面板。

## 使用方法

**打开和收起。** 把鼠标停在刘海上，面板就会展开；如果只是看一眼，移开鼠标它就收回去。点进面板开始写字以后，它会一直开着，直到你点了别处或按下 <kbd>Esc</kbd>。你也可以用快捷键打开，macOS 是 <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>N</kbd>，Windows 是 <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd>。

**写笔记。** 编辑器支持常用的 Markdown，标题、待办和粗体这些格式在输入时就会显示出来。写算式时，在末尾打一个 `=`，后面会出现计算结果。停止输入半秒后，笔记会自动保存。

**切换和整理。** 每篇打开的笔记是顶部的一个标签，点标签就能切换，也可以在触控板上左右滑动。关闭标签不会删除笔记，在「全部笔记」里还能找到它。右键点标签可以重命名、复制或删除，删错了可以马上撤销。

**发给别人。** 把标签拖进聊天窗口或文件夹，得到的是这篇笔记的 `.md` 文件，原来的笔记不受影响。

**暂存文件。** 把文件拖到刘海上松手，它就会留在面板里，要用的时候再拖出去。XHot Notes 只记住文件的位置，不会复制或移动原文件。

## 笔记保存在哪里

每篇笔记都是一个普通的 `.md` 文件，默认保存在「文稿」里的 `XHot Notes` 文件夹（Windows 是「文档」），你可以在设置里换成别的文件夹。

用其他编辑器修改这些文件以后，XHot Notes 会自动更新内容。如果两边同时改了同一篇，两个版本都会保留下来。

XHot Notes 不联网，也不收集任何数据。

## 更新记录

**0.1.2**（2026-12-28）

修正 macOS 上点进笔记后打不进字的问题。

**0.1.1**（2026-12-28）

悬停时面板直接从刘海展开；删除笔记后的提示多了一条倒计时条，看得出还能撤销多久。

**0.1.0**（2026-12-27）

第一个版本，包含刘海面板、Markdown 编辑、标签、文件暂存和全文搜索，支持中文和英文。

所有版本见[更新记录](./CHANGELOG.md)。

## 赞助

XHot Notes 免费、开源，没有广告。

如果它帮你留住了一些差点忘掉的想法，欢迎给 XHot 添把柴，每一份都会用来继续打磨它。点个 Star，或者把它推荐给朋友，也是在帮忙。

<p align="center">
  <img src="./assets/readme/sponsor-wechat.png" width="300" alt="微信赞助码，收款方 OK XHot。请用微信扫一扫。">
</p>

<p align="center">谢谢你，火苗会烧得更旺一点🔥。</p>

## 从源码运行

需要先安装 [Rust](https://rustup.rs)。macOS 还需要 Xcode，Windows 还需要 Visual Studio 生成工具和 Windows SDK。

```bash
cargo run --release
```

## 许可

代码使用 [MIT 许可](./LICENSE)。XHot 的形象和图标[不在授权范围内](./assets/brand/LICENSE.md)，如果你要发布自己的版本，请换成自己的图标和形象。
