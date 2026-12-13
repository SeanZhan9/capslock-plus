# CapsLock Plus 设置面板 · UI v1

设计基线为 [Figma 键位映射](https://www.figma.com/design/iJ2VEqAOunyt4JgYfQT3wr?node-id=2-2)、[通用设置](https://www.figma.com/design/iJ2VEqAOunyt4JgYfQT3wr?node-id=7-560) 和 [语言下拉菜单](https://www.figma.com/design/iJ2VEqAOunyt4JgYfQT3wr?node-id=9-10)。UI 版本与应用发布版本独立。

[下载 UI v1 的 Figma 源文件](../design/CapsLock-Plus-v1.fig)。这份快照用于备份和跨账号迁移。导入新账号后，核对映射、设置和语言菜单的跳转，再更新上方的画板链接。后续大版本另存快照，日常修改沿用同一份在线设计稿。

## 如何继续迭代

1. 先看现有画板和下面的组件表。间距、颜色、文案等小改动直接在对应 Rust 模块试验。用 `cargo run --bin capslock-plus-settings -- --config target/ui-preview.conf` 打开独立预览，不需要启动键盘后台。
2. 调整布局或流程时，在同一份 Figma 文件中复制受影响的画板到 Playground，保留原稿以便对照和回退。确认后更新 Current 中对应画板，复用 Design System 中的公共组件。三个分区尚待在 Figma 中建立，当前以文首节点为准。
3. 修改公共控件后同时检查中英文、录入与禁用状态。更新本页的参数和画板链接，让设计变更和实现一起进入 Git 历史。

## 组件与尺寸

尺寸为 egui 逻辑点。图片和线条由 egui 按系统缩放渲染。

| 设计项 | Rust 文件 | 约定 |
| --- | --- | --- |
| 窗口 | [window.rs](../src/bin/settings/window.rs) | 默认 800 × 500，最小 420 × 360 |
| 页面骨架 | [ui/mod.rs](../src/bin/settings/ui/mod.rs) | 左侧导航 200，窗口宽度不足 690 时收成 54 的图标栏 |
| 主题 | [theme.rs](../src/bin/settings/ui/theme.rs) | 主文字 #172038，次文字 #5D697D，强调 #3157D5，页面 #F6F8FB，边框 #DFE4EE |
| 导航 | [sidebar.rs](../src/bin/settings/ui/sidebar.rs) | Logo 26，图标 20，菜单高 46，选中底色 #D5E6FA |
| 标题、按钮、卡片 | [components.rs](../src/bin/settings/ui/components.rs) | 标题 21，按钮字号 13，按钮圆角 7，卡片圆角 12 |
| 映射表、键帽和底栏 | [mappings.rs](../src/bin/settings/ui/mappings.rs) | 标题区高 90，表头 36，行高 58，键帽高 30，底栏高 66 |
| 通用设置 | [general.rs](../src/bin/settings/ui/general.rs) | 分组标题 16，设置行高 72，下拉框最大 182 × 36 |

设计稿使用 Noto Sans SC，Windows 优先加载微软雅黑及其粗体，缺失时回退。导航图标采用 [Lucide](../assets/LUCIDE-LICENSE.txt)，与项目 Logo 一起由 build.rs 将 [SVG](../assets/icons/source) 转成内嵌纹理。

## 行为和验收

- 标题和右侧按钮垂直居中。标题下方及录入期间无额外提示段落，蓝色键帽显示正在录入的按键。
- 新增时按源键后自动录入目标。取消、失焦或切换页面时撤销未完成的新行，已完成的编辑保留。编辑现有行只录入所选单元格。
- 保留「仅保存」和「应用配置」。后台可能使用不同配置，初始只显示行数，未修改时也允许重新应用。只有后台确认后才显示应用成功。
- 窄窗口收起重复的 Caps Lock 前缀。长键名可悬停查看。表格纵向滚动时保留列名和操作栏。
- 语言偏好独立于映射文件。外观禁用且固定浅色。配置解析失败时保留文本修复界面，正常页面无文本入口。
- 运行 `cargo test` 和 `cargo clippy --all-targets -- -D warnings`。桌面验收时检查 100%、150%、200% 缩放、真实按键录入、后台应用与失败重试。
