<div align="center">
  <img src="assets/ui/avatar.png" width="72" alt="" />
  <h1>Pudding Pet</h1>
  <p>Live2D 桑多涅交互预览与 Windows 桌宠</p>
  <p>
    <a href="https://pudding-player.github.io/pudding-pet/"><strong>在线体验</strong></a>
    &nbsp;&nbsp;
    <a href="https://github.com/Pudding-Player/pudding-pet/releases">版本下载</a>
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

## 本地开发

需要 Node.js 24 和 pnpm 11。

```sh
pnpm install --frozen-lockfile
pnpm run build
pnpm exec node scripts/serve.mjs
```

打开 `http://127.0.0.1:4173/`。网页构建结果在 `target/site/`，GitHub Pages 通过 Actions 中的 **Publish Pages** 手动部署。

| 目录              | 内容                                   |
| ----------------- | -------------------------------------- |
| `web/`            | 网页预览与桌宠共用的界面、播放器和交互 |
| `desktop/`        | Windows 桌面窗口宿主                   |
| `plugins/`        | 声明式交互配置                         |
| `assets/models/`  | 实际加载的模型及 VTube Studio 格式     |
| `assets/artwork/` | 绘画工程、参考图和生成原件             |
| `scripts/`        | 构建、发布和模型制作入口               |

## 许可与来源

脚本和界面使用 [GPL-3.0-only](LICENSE)。第三方播放器与运行时的许可见 [第三方说明](web/vendor/NOTICE.txt)。模型以用户提供的角色参考图制作，是桑多涅同人模型。
