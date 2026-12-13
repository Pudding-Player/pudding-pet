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

<div align="center"><img src="docs/media/preview.png" width="484" alt="Pudding Pet 分层模型的默认姿势" /></div>

## 在线体验

打开 [体验页面](https://pudding-player.github.io/pudding-pet/)，可播放当前线上版本的动作，调整表情、鼠标跟随、背景和缩放。

| 操作           | 用法                                                |
| -------------- | --------------------------------------------------- |
| 切换动作与表情 | 使用右侧面板；窄窗点右上角展开                      |
| 调整视图       | 滚轮缩放，拖动平移，点击“复位视图”恢复              |
| 逐帧查看       | 在本地预览中拖动进度条暂停，使用两侧按钮逐帧查看    |
| 键盘控制       | 方向键平移，`+`、`-` 缩放，`0` 复位，空格播放或暂停 |

## Windows 桌宠

从 [Releases](https://github.com/Pudding-Player/pudding-pet/releases/latest) 下载 **Windows EXE**，双击即可摆放。模型、插件默认配置和头部图标均内嵌于单个程序，角色通过原生逐像素 Alpha 窗口显示，脚边有独立软阴影。

<img src="docs/media/desktop.png" width="260" alt="Windows 桌宠透明画面" align="right" />

| 操作           | 响应                     |
| -------------- | ------------------------ |
| 拖动角色       | 自由摆放，松手保存位置   |
| 点击头部       | 好奇歪头或点头，并微笑   |
| 点击身体       | 挥手                     |
| 点击鞋子       | 提裙礼                   |
| 双击           | 欢呼                     |
| 右键或托盘菜单 | 打开设置、恢复操作或退出 |

设置可以实时调整大小、置顶、边缘吸附、鼠标跟随和阴影。标题栏关闭设置，页内“关闭桌宠”退出程序。启用鼠标穿透后，可从托盘菜单或按 **Ctrl+Alt+P** 恢复操作。菜单与设置使用系统的 [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/)。

0.1.6 提供 16 个动作，包括喝茶、看书、思考、倾听和伸懒腰。右键打开“动作与道具”即可播放。拖动时角色会随移动方向轻摆，放下后回正。

[查看喝茶、看书和思考的实际模型画面](docs/media/actions.png)

<br clear="right" />

## 互动插件

在设置中导入 JSON，即可替换某个部位的点击响应，或增加闲时和拖动事件。插件可随时启用或停用，位置、阴影和插件状态会保存在本机。

[编写一个互动插件](docs/plugins.md)

[扩展功能与 Pudding 联动设计](docs/extensions.md)描述后续玩法、连接边界和实施顺序，目前尚未实现。

## 本地开发

需要 Node.js 24 和 pnpm 11。

```sh
pnpm install --no-frozen-lockfile
pnpm run build
pnpm exec node scripts/serve.mjs
```

打开 `http://127.0.0.1:4173/`。网页构建结果在 `target/site/`，GitHub Pages 通过 Actions 中的 **Publish Pages** 手动部署。

Windows 开发还需要 Rust MSVC 工具链和 Visual Studio C++ 构建工具。运行 `pnpm run desktop` 后，直接打开 `dist/PuddingPet.exe`。版本保存在 EXE 属性和 `PuddingPet.json`，校验文件为 `PuddingPet.sha256`。Windows 单文件程序通过 **Publish Windows** 手动构建和发布。只构建时关闭 `publish`，可在对应的 Actions 记录下载 EXE 和校验文件。

| 目录       | 内容                                   |
| ---------- | -------------------------------------- |
| `web/`     | 网页预览与桌宠共用的界面、播放器和交互 |
| `desktop/` | Windows 桌面窗口宿主                   |
| `plugins/` | 声明式交互配置                         |
| `assets/`  | 实际运行的模型、运行时与图标           |
| `scripts/` | 网页、桌面程序的构建与发布入口         |

## 许可与来源

脚本和界面使用 [GPL v3](LICENSE)。第三方播放器与运行时的许可见 [第三方说明](THIRD_PARTY_NOTICES.txt)。模型以用户提供的角色参考图制作，是桑多涅同人模型。
