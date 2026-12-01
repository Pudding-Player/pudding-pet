<div align="center">
  <img src="assets/ui/avatar.png" width="72" alt="" />
  <h1>Pudding Pet</h1>
  <p>Live2D 桑多涅交互预览与 Windows 桌宠</p>
  <p>
    <a href="https://pudding-player.github.io/pudding-pet/"><strong>在线体验</strong></a>
    &nbsp;&nbsp;
    <a href="https://github.com/Pudding-Player/pudding-pet/releases/latest">Windows 下载</a>
    &nbsp;&nbsp;
    <a href="#本地开发">本地开发</a>
  </p>
</div>

![Pudding Pet 实际预览](docs/media/preview.png)

## 在线体验

打开 [体验页面](https://pudding-player.github.io/pudding-pet/)，即可播放自然待机、挥手、歪头、欢呼、欠身和打盹。支持四种表情、鼠标跟随、深浅背景和缩放；无需安装软件。

| 操作           | 用法                                                |
| -------------- | --------------------------------------------------- |
| 切换动作与表情 | 使用右侧面板；窄窗点右上角展开                      |
| 调整视图       | 滚轮缩放，拖动平移，点击“复位视图”恢复              |
| 键盘控制       | 方向键平移，`+`、`-` 缩放，`0` 复位，空格播放或暂停 |

## Windows 桌宠

从 [Releases](https://github.com/Pudding-Player/pudding-pet/releases/latest) 下载 **Windows EXE**，双击即可摆放。模型、插件默认配置和头部图标均内嵌于单个程序，角色通过原生逐像素 Alpha 窗口显示，脚边有独立软阴影。

<img src="docs/media/desktop.png?v=0.1.1" width="260" alt="Windows 桌宠透明画面" align="right" />

| 操作           | 响应                     |
| -------------- | ------------------------ |
| 拖动角色       | 自由摆放，松手保存位置   |
| 点击头部       | 歪头并微笑               |
| 点击身体       | 挥手                     |
| 点击鞋子       | 欠身                     |
| 双击           | 欢呼                     |
| 右键或托盘菜单 | 打开设置、恢复操作或退出 |

设置可以实时调整大小、置顶、边缘吸附、鼠标跟随和阴影。标题栏关闭设置，页内“关闭桌宠”退出程序。启用鼠标穿透后，可从托盘菜单或按 **Ctrl+Alt+P** 恢复操作。菜单与设置使用系统的 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。

<br clear="right" />

## 互动插件

在设置中导入 JSON，即可替换某个部位的点击响应，或增加闲时和拖动事件。插件可随时启用或停用，位置、阴影和插件状态会保存在本机。

[编写一个互动插件](docs/plugins.md)

## 本地开发

需要 Node.js 24 和 pnpm 11。

```sh
pnpm install --no-frozen-lockfile
pnpm run build
pnpm exec node scripts/serve.mjs
```

打开 `http://127.0.0.1:4173/`。网页构建结果在 `target/site/`，GitHub Pages 通过 Actions 中的 **Publish Pages** 手动部署。

Windows 开发还需要 Rust MSVC 工具链和 Visual Studio C++ 构建工具。运行 `pnpm run desktop` 后，直接打开 `dist/PuddingPet-0.1.2-windows-x64.exe`。Windows 单文件程序通过 **Publish Windows** 手动构建和发布。

| 目录       | 内容                                   |
| ---------- | -------------------------------------- |
| `web/`     | 网页预览与桌宠共用的界面、播放器和交互 |
| `desktop/` | Windows 桌面窗口宿主                   |
| `plugins/` | 声明式交互配置                         |
| `assets/`  | 实际运行的模型、运行时与图标           |
| `scripts/` | 网页、桌面程序的构建与发布入口         |

## 许可与来源

脚本和界面使用 [GPL-3.0-only](LICENSE)。第三方播放器与运行时的许可见 [第三方说明](THIRD_PARTY_NOTICES.txt)。模型以用户提供的角色参考图制作，是桑多涅同人模型。
