<p align="center">简体中文 | <a href="./README.en.md">English</a></p>

<p align="center">
  <img src="./assets/readme/hero.svg" width="100%" alt="XHot Notes：住在屏幕刘海里的笔记。想到就记，即用即走。动画里，先对 AI 助手说「帮我记一下：周五出差」，它回复已记到 XHot Notes；鼠标移到屏幕顶部，刘海展开成笔记面板，刚记的那篇就在第一个标签；打完一行算式，勾掉一条任务，再把标签拖到和朋友的聊天窗口，笔记就作为文件发出去；点一下别处，面板就收回刘海。">
</p>

<p align="center">
  <a href="#让-ai-助手帮你记">AI 助手</a> ·
  <a href="#download">下载</a> ·
  <a href="#使用方法">使用方法</a> ·
  <a href="./CHANGELOG.md">更新记录</a>
</p>

鼠标移到屏幕顶部，刘海就会展开成笔记面板；写完点一下别处，它就收回去。支持 macOS 和 Windows，没有刘海的屏幕也能用。

## 让 AI 助手帮你记

跟 Claude Code、Codex 等 AI 助手说一句「帮我记一下」，内容就会存进 XHot Notes，并在第一个标签里打开。

| 你说 | AI 助手会 |
| --- | --- |
| 「帮我记一下：明天下午三点评审」 | 新建一篇笔记 |
| 「把刚才的结论记到刘海笔记」 | 把对话里的结论存成笔记 |
| 「把方案和这张图存到笔记」 | 方案存成笔记并打开，图片放进刘海的暂存架 |
| 「购物清单里再加上面包」 | 补到原来那篇里 |
| 「我的笔记里，预算是多少？」 | 找到那篇，告诉你答案 |

第一次用时，打开 XHot Notes 的设置，在「AI 助手」那一行点「复制提示词」，发给你的 AI 助手，它会自己装好。AI 助手读到的笔记内容会交给它背后的 AI 服务。

<p align="center">
  <img src="./assets/readme/features.svg" width="100%" alt="三个功能的截图：文件可以先放在刘海里，要用再拖走；搜索时标题和正文一起搜；有 8 种主题颜色，支持浅色和深色。">
</p>

<h2 id="download">下载v0.1.5</h2>

<p align="center">
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.5/xhot-notes-0.1.5-macos-apple-silicon.dmg"><img src="./assets/readme/download-macos-apple-silicon.svg" width="32%" alt="下载 macOS 版，Apple 芯片"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.5/xhot-notes-0.1.5-macos-intel.dmg"><img src="./assets/readme/download-macos-intel.svg" width="32%" alt="下载 macOS 版，Intel"></a>
  <a href="https://github.com/xhot168168/xhot-notes/releases/download/v0.1.5/xhot-notes-0.1.5-windows-x64-setup.exe"><img src="./assets/readme/download-windows.svg" width="32%" alt="下载 Windows 版，64 位"></a>
</p>

需要 macOS 12 或 Windows 10 及以上。Mac 的芯片型号可以在苹果菜单的「关于本机」里查看。

如果第一次打不开，macOS 到「系统设置 → 隐私与安全性」点「仍要打开」，Windows 点「更多信息 → 仍要运行」。

## 使用方法

| | |
| --- | --- |
| **打开** | 把鼠标停在刘海上，或者点菜单栏、托盘里的小火苗。快捷键是 <kbd>⌃</kbd> <kbd>⌥</kbd> <kbd>N</kbd>，Windows 是 <kbd>Alt</kbd> <kbd>Shift</kbd> <kbd>N</kbd> |
| **收起** | 没点进面板时，移开鼠标就会收起；点进去以后，点别处或按 <kbd>Esc</kbd> |
| **记录** | 支持常用的 Markdown，自动保存。在算式末尾输入 `=`，会显示计算结果 |
| **切换** | 点顶部的标签，或在触控板上左右滑动。关掉的笔记可以在「全部笔记」里找到 |
| **分享** | 把标签拖进聊天窗口或文件夹，得到一份 `.md` 文件 |
| **暂存文件** | 把文件拖到刘海上，要用的时候再拖出去，原文件不会移动 |

笔记都是普通的 `.md` 文件，默认保存在「文稿」（Windows 是「文档」）的 `XHot Notes` 文件夹里，可以在设置里更换位置。XHot Notes 不联网，也不收集数据。

## 从源码运行

先安装 [Rust](https://rustup.rs)。macOS 还需要 Xcode，Windows 还需要 Visual Studio 生成工具和 Windows SDK。

```bash
cargo run --release
```

## 许可

代码使用 [MIT 许可](./LICENSE)。XHot 的形象和图标[不在授权范围内](./assets/brand/LICENSE.md)，发布自己的版本时请换掉。
