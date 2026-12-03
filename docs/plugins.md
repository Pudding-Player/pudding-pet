# 互动插件

在“桌宠设置 → 互动插件”中导入 JSON 文件，即可启用自定义互动。插件保存在 `%LOCALAPPDATA%/PuddingPet/plugins/`，开关状态保存在同目录下的 `config.json`。网页版将这些设置保存在当前浏览器中。

例如，将下面的内容保存为 `greeting.json` 并导入，可在点击身体时欠身：

```json
{
  "schemaVersion": 1,
  "id": "my.greeting",
  "name": "欠身问候",
  "description": "点击身体时欠身，双击时挥手。",
  "version": "1.0.0",
  "rules": [
    { "event": "click", "region": "body", "motion": "Bow", "seconds": 3.2 },
    { "event": "doubleClick", "motion": "Greeting", "expression": "smile", "seconds": 3.2 }
  ]
}
```

后导入的插件优先处理命中的事件；未命中的事件保留默认行为。在设置中停用插件即可恢复。使用相同 `id` 再次导入会替换该插件，`pudding.` 前缀保留给内置插件。

## 事件与部位

| 字段         | 可用值                                                                                     |
| ------------ | ------------------------------------------------------------------------------------------ |
| `event`      | `click`、`doubleClick`、`idle`、`dragStart`、`dragEnd`                                     |
| `region`     | `head` 头部、`body` 身体、`feet` 鞋子；省略时匹配任意部位                                  |
| `motion`     | [模型动作表](../assets/models/sandrone/metadata.json)中任一动作的 `id` |
| `expression` | `smile` 微笑、`sad` 低落、`angry` 生气、`surprised` 惊讶                                   |
| `seconds`    | 可选，0.5 到 15 秒。默认按所选动作的时长返回待机，非循环动作播完即结束 |

将 `motion` 换成 `motions` 数组，可从多个动作中随机选择，例如 `"motions": ["Curious", "Doze"]`。闲时动作的触发间隔可直接在设置中调整。

动作表中 `preview: false` 的项目暂不出现在动作面板，原动作 ID 仍可供已有插件使用。
