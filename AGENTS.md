# Pudding Pet

- 唯一源码目录为本仓库，原地维护，不创建副本或 worktree。
- `web/` 是网页预览和桌宠共用的界面与交互；`desktop/` 是 Windows 透明窗口宿主；`plugins/` 是声明式插件；Git 中的 `assets/` 只保留实际运行资产。
- 绘画工程和原件、制作脚本、VTube Studio 兼容格式仅本地保留，分别位于已忽略的 `assets/artwork/`、`scripts/authoring/` 和 `assets/models/sandrone/vtube/`；不把这些资料提交到运行仓库。`docs/media/` 只保留 README 实际引用的预览图，不提交逐轮报告或调试视频。
- 构建、运行验证、截图和工具临时文件统一归 `target/`，不得写入系统或用户 Temp。任务临时资源归 `target/.tmp/<功能>/`，使用后清理；运行数据使用 `%LOCALAPPDATA%/PuddingPet/`，验证时指定项目内隔离目录。
- 最终交付物仅放 `dist/`，稳定命名并覆盖。本机可直接运行的目录为 `dist/PuddingPet/`；CI 发布版本 ZIP，本机不并存相同软件的 ZIP 和解包目录。制作资料可保留为本机 `dist/PuddingPet-<版本>-artwork.zip`，不提交 Git。网页构建输出为 `target/site/`，Windows 构建输出为 `target/desktop/`。
- JavaScript 仅使用 pnpm，复用本机 E 盘共享仓库；不提交 node_modules、构建缓存、用户配置、凭据和调试截图。
- 发布和 Pages 部署只通过手动触发的 GitHub Actions，不因推送自动发布。用户明确要求发布时可手动触发并跟踪到完成。
- 不新增测试或运行测试命令，除非用户明确要求。执行必要的构建、真实网页和原生宿主验证，不能互相冒充。
- 保留二维绘画笔触，禁止给角色添加油亮或 3D 材质；脚边阴影是独立的柔和投影。
- 按钮主题色表面使用白色文字或线条，交互和展开收起保留完整动效；不得添加关闭或弱化动画的分支。
- 本机删除统一通过 `E:/tools/Remove-Directory.ps1`，核对范围、退出码及目标是否已不存在。不得删除未知进程或其他任务资源。
