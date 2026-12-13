# CapsLock Plus

CapsLock Plus 是一款 Windows x64 键盘映射工具。轻按 <kbd>Caps Lock</kbd> 切换大小写锁定，按住它再按其他键，就能发送方向键、退格键或组合键。设置面板可以直接录入按键并应用配置，关闭面板后映射继续生效。

新安装默认使用 I、K、J、L 控制方向。升级会保留已有键位。

| 按住 Caps Lock 再按 | I | K | J | L |
| --- | --- | --- | --- | --- |
| 默认发送 | ↑ 上 | ↓ 下 | ← 左 | → 右 |

## 快速上手

从 [GitHub Releases](https://github.com/SeanZhan9/capslock-plus/releases) 下载安装包 `CapsLock-Plus-Setup-x64.exe`，按提示完成安装。使用便携版时，将 `CapsLock-Plus-portable-x64.zip` 中的两个 EXE 解压到同一目录。启动 `capslock-plus.exe` 后，双击托盘图标打开设置面板，或右键选择 **设置…**。

### 给 Caps Lock + U 配置 Ctrl + Left

下面是一条自定义映射。默认配置没有占用 U 键。

1. 点击 **添加映射**，直接按 <kbd>U</kbd> 录入源键。录入时无需按住 Caps Lock。
2. 面板自动进入目标键录入。按住 <kbd>Ctrl</kbd>。面板显示 `Ctrl + …` 时，按一下 <kbd>←</kbd>，再松开 Ctrl。
3. 点击 **应用配置**，确认面板提示后台已应用。
4. 在记事本中输入 `one two`，把光标放到行尾。按下 <kbd>Caps Lock</kbd> + <kbd>U</kbd>，光标应移到 `two` 的开头，效果与直接按 <kbd>Ctrl</kbd> + <kbd>←</kbd> 相同。

点击已有的键名可以重新录入。Esc、Tab 和 Backspace 都会被记为键值。要保留原值，点击 **取消录入** 或切换到其他窗口。新增时取消录入会撤销未完成的这一行。如果系统先响应了某个快捷键，可以关闭面板，用文本编辑器修改配置文件。

在侧栏选择 **设置 → 通用 → 语言**，可切换中文或 English。语言偏好保存在 `%LOCALAPPDATA%\CapsLockPlus\language`，不影响键位或托盘文案。外观暂时固定为浅色。

### 保存、应用与重启

| 操作 | 对配置和后台的影响 |
| --- | --- |
| 设置面板 → **应用配置** | 校验并保存，通知运行中的后台加载这次修改，显示后台返回的结果。日常改键用这一项。 |
| 设置面板 → **仅保存** | 只写入文件，后台继续使用当前映射。 |
| 托盘 → **重启应用** | 重新启动后台并读取磁盘配置。设置面板保持打开，尚未保存的修改不会生效。 |
| 托盘 → **退出** | 关闭后台，停止按键映射。 |

可以单独启动 `capslock-plus-settings.exe` 编辑键位。若面板提示已保存但未找到后台，请启动同目录的 `capslock-plus.exe`。若提示无法确认结果，请检查是否有多个后台实例，再点击 **应用配置**。

## 配置文件

两个程序共用 UTF-8 文本文件 `capslock-plus.conf`。启动时先找 EXE 所在目录，再找当前工作目录。两处都没有时，后台使用[内置默认配置](assets/default-capslock-plus.conf)，并尝试在 EXE 旁创建文件。将鼠标悬停在键位映射页左下角的状态文字上可查看文件路径。

可以用文本编辑器直接修改配置，保存后重新打开设置面板并点击 **应用配置**。下面的示例保留默认方向键，并增加按词移动、按词选择和退格三条映射。

```ini
[mappings]
I = Up
K = Down
J = Left
L = Right
U = Ctrl + Left
Y = Ctrl + Shift + Left
H = Backspace
```

- 等号左侧只写一个源键，例如 `U`。Caps Lock 已用作触发键，无需写入配置。目标可以是一个键，也可以是 Ctrl、Alt、Shift、Win 中的一个或多个修饰键加一个主键。每种修饰键最多出现一次。
- 键名不区分大小写，支持 `F1` 到 `F24`、`Numpad0` 到 `Numpad9`、`PageUp`、`VK_LEFT` 和 `0x25` 等写法。组合键录入会合并左右修饰键的名称。需要指定一侧时可在文本中写 `RCtrl + Left`。
- `#` 后面是注释。相同源键出现多次时，以最后一条为准。只修改某一行时，表格会保留其他行及已有注释。
- 若文件有语法错误，面板会进入文本编辑模式并提示行号。修正后选择 **返回映射表** 或 **应用配置**。若文件被其他程序改过，请重新打开面板载入最新版本。

### 托盘文案

在同一份配置中添加或修改以下文案映射，点击 **应用配置** 即可更新。省略的项目使用下列默认值，`tray.*` 项不会占用按键映射表的行。

```ini
tray.tooltip = 双击打开设置面板
tray.settings = 设置…
tray.restart = 重启应用
tray.exit = 退出
```

## 架构设计

后台和设置面板是两个独立进程，共用 Rust 配置解析代码。后台负责托盘、键盘钩子和当前生效的映射。[设置面板](src/bin/settings/window.rs) 使用 eframe 和 egui，只在打开时占用资源。界面规范与迭代流程见 [UI 设计基线](docs/UI_DESIGN.md)。按键处理直接查内存中的映射表，无需读取磁盘或等待设置面板响应。

```mermaid
flowchart TB
    UI["设置面板 · eframe / egui"] -->|校验并写入| File["capslock-plus.conf"]
    UI -->|发送重载请求和内容指纹| Window["后台 · Win32 隐藏窗口"]
    File -->|读取配置| Window
    Window -->|返回应用结果| UI
    Window -->|校验通过后替换| Config["内存配置 · 映射表和托盘文案"]
    Config -->|读取文案| Tray["托盘图标和菜单"]
    Config -->|查询目标键| Hook["键盘钩子"]
    Input["Caps Lock + U"] --> Hook
    Hook -->|Ctrl + Left| Output["SendInput"]
```

### 一次配置如何生效

1. [录入模块](src/bin/settings/capture.rs) 在设置窗口的消息循环中捕获按键。[编辑器](src/bin/settings/editor.rs) 将表格中的源键和目标键写成 `U = Ctrl + Left`。
2. [共享配置模块](src/lib.rs) 和[组合键解析器](src/shortcut.rs) 校验输入。保存时先锁定配置并核对文件是否被其他进程修改，再用同目录临时文件替换原文件。
3. [重载模块](src/reload.rs) 根据配置路径定位后台的隐藏窗口，通过 Windows 消息发送已保存内容的指纹。后台只读取启动时选定的文件，解析配置、核对指纹，按需更新托盘提示，再用写锁替换整份配置。
4. 后台拒绝重载时保留上一次生效的映射。请求超时则显示「无法确认是否生效」。若启动时文件损坏，后台提示错误并使用内置默认配置。

### 一次按键如何发送

[后台入口](src/main.rs) 注册 Windows 低级键盘钩子 `WH_KEYBOARD_LL`。[键盘状态机](src/keyboard.rs) 区分轻按和组合使用，并在源键首次按下时记住处理方式。即使中途重载配置或先松开 Caps Lock，对应的松键事件仍按原来的方式处理。

以 `U = Ctrl + Left` 为例，[输出模块](src/output.rs) 依次发送 Ctrl 按下、Left 按下、Left 松开、Ctrl 松开。若用户已经按住 Ctrl，程序只发送 Left 的按下和松开。钩子会跳过注入事件，避免重复映射。

## 安装、升级与卸载

安装程序将两个 EXE 和默认配置放入当前用户的 `%LOCALAPPDATA%\Programs\CapsLock Plus`，并在开始菜单添加后台和设置入口。安装无需管理员权限。

升级或卸载前，先关闭设置面板，再从托盘选择 **退出**。升级会保留安装目录中的配置。便携版升级时请同时替换两个 EXE。迁移键位时，退出程序后将旧的 `capslock-plus.conf` 复制到新目录。

从 Windows 的「已安装的应用」卸载，或运行安装目录里的 `uninstall.exe`。卸载会清理程序、快捷方式、配置锁文件和卸载记录，默认保留配置。勾选 **Also delete my key mapping configuration** 可同时删除配置。

## 开发与构建

在 Windows x64 上使用 Rust 1.91 或更新版本，在仓库根目录运行以下命令。两个可执行文件生成在 `target/release`。

```powershell
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --bins
```

自动测试使用临时配置、内存中的 egui 输入和 Windows 隐藏窗口，检查按键录入、跨进程重载和发键顺序。不会安装全局键盘钩子或向桌面发送测试按键。实体键盘和不同权限下的验收步骤见[路线图](ROADMAP.md)。

Linux 环境可运行 `cargo test --locked --lib --bin capslock-plus-settings` 检查平台无关的配置与编辑逻辑。

### 本地打包

安装 NSIS 3 后，用上一步生成的 Windows x64 程序打包。若 NSIS 在自定义目录，可用 `-Makensis` 指定 `makensis.exe` 的完整路径。

```powershell
./installer/package.ps1
```

[打包脚本](installer/package.ps1) 将安装包、便携 ZIP 和 `SHA256SUMS.txt` 写入 `target/dist`。便携包包含两个 EXE 和 Lucide 图标许可证，安装包还包含仓库内的默认配置。在 Linux 上可用 `makensis` 编译[安装脚本](installer/windows.nsi)，通过 `-DPAYLOAD_DIR` 指向存放两个 Windows x64 可执行文件的目录。

## 发布新版本

在 `main` 上提交完要发布的改动后，选择一个未使用的版本号。例如发布 `v0.3.0` 时运行以下两条命令。

```powershell
git tag v0.3.0
git push origin main v0.3.0
```

[Windows release 工作流](.github/workflows/release.yml) 在新建版本标签时运行测试、构建程序并打包。校验通过后，GitHub 自动生成发布说明，并将三个文件附到同名 Release。版本号直接取自标签，无需同步修改 `Cargo.toml`。

- 正式版使用 `v主版本.次版本.修订号`。预发布版可用 `v0.3.0-rc.1`，不会替换最新正式版。
- 只想试构建时，先把工作流推到默认分支，再到 [Actions → Windows release](https://github.com/SeanZhan9/capslock-plus/actions/workflows/release.yml) 点击 **Run workflow**。在运行结果中下载 `windows-x64`，版本为 `0.0.0-dev`。手动运行和普通分支推送都不会发布。
- 构建失败时可在 Actions 查看日志。临时故障可重跑，修改代码后请使用新标签。
