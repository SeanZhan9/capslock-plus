# Capslock Plus

Capslock Plus 是一个 Windows 后台工具。按住 Caps Lock 时，它会按配置将按键映射为其他按键。轻按 Caps Lock 仍可切换大小写锁定。

## 安装与使用

在 Windows x64 上运行 `CapsLock-Plus-Setup-x64.exe`。安装程序将后台、设置窗口和默认配置部署到当前用户的 `%LOCALAPPDATA%\Programs\CapsLock Plus`，并在开始菜单添加两个启动入口。安装无需管理员权限。

升级或卸载前，先关闭设置窗口，再从托盘选择 **退出**。升级会保留安装目录里的 `capslock-plus.conf`。如需迁移便携版或旧电脑上的键位，退出程序后用自己的配置替换安装目录中的默认配置。可以从 Windows 的「已安装的应用」卸载，也可以运行安装目录里的 `uninstall.exe`。卸载会清理程序、快捷方式、配置锁文件和卸载记录。默认保留键位配置，勾选 **Also delete my key mapping configuration** 可一并删除。安装目录为空时会移除。

## 构建与运行

在 Windows 上使用 Rust 1.91 或更新版本构建：

```shell
cargo build --locked --release --bins
```

将 `target/release` 中的 `capslock-plus.exe` 和 `capslock-plus-settings.exe` 放在同一目录，然后启动 `capslock-plus.exe`。

1. 双击托盘图标打开设置面板，或右键单击图标，选择 **设置…**。
2. 点击源键或目标键，按一次要录入的键。例如，选择 **添加映射** 后按 H，再点击目标键并按 Backspace，即可配置 Caps Lock + H 发送退格键。
3. 选择 **应用配置**。设置窗口会校验并保存文件，收到后台确认后显示应用结果。关闭设置窗口，映射仍然有效。

录入时，Esc、Tab 和退格键都会作为键值记录。Caps Lock 用作组合键，不能录为源键。点击 **取消录入** 或切换到其他窗口可取消当前录入。选择 **编辑文本** 可直接填写键名或虚拟键码。配置中保留英文键名，未命名的键按十六进制键码保存。

选择 **仅保存** 可只写入文件。想让配置生效，直接在设置面板中点 **应用配置** 即可。应用时配置无效或无法读取，后台继续使用上一次生效的映射。若在外部编辑了文件，请重新打开设置面板加载最新内容。

托盘右键菜单中的 **重启应用** 会重新启动后台，从磁盘读取配置。已打开的设置窗口会保留，未保存的编辑不会自动应用。

### 自定义托盘文案

在 **编辑文本** 中修改或添加下面的文案映射，再选择 **应用配置**。省略的项目使用默认值。它们不会出现在按键映射表中。

```ini
tray.tooltip = 双击打开设置面板
tray.settings = 设置…
tray.restart = 重启应用
tray.exit = 退出
```

### 配置文件与后台

若设置窗口提示配置已保存但找不到后台，请启动与设置程序配套的 `capslock-plus.exe`。若提示无法确认是否生效，请检查同一配置是否有多个后台在运行，再次选择 **应用配置**。建议同时更新两个 EXE。

设置窗口也可以单独启动。关闭窗口后，后台继续运行。两个程序共用 `capslock-plus.conf`，优先查找 EXE 所在目录，其次查找当前工作目录。新安装或两个位置都没有配置时，按住 Caps Lock，I、K、J、L 分别对应上、下、左、右。升级保留已有配置。设置窗口也支持修正无法解析的配置文本。

## 构建安装包

安装 NSIS 3，在仓库根目录运行以下 PowerShell 命令。若 `makensis.exe` 尚未加入 PATH，可以使用它的完整路径。

```powershell
cargo build --locked --release --bins
$payload = (Resolve-Path target/release).Path
$output = Join-Path $PWD 'target/CapsLock-Plus-Setup-x64.exe'
makensis.exe "/DPAYLOAD_DIR=$payload" "/DOUTPUT_FILE=$output" installer/windows.nsi
```

使用 Windows x64 的两个 EXE 作为输入。Linux 交叉打包时，使用 `makensis` 和 `-D` 参数，并将 `PAYLOAD_DIR` 指向 Windows 目标的发布目录。

## 开发检查

运行 `cargo fmt --all -- --check` 检查格式。在 Windows 上运行 `cargo test --locked`。其中，设置界面测试使用内存中的 egui 输入，跨进程测试使用临时配置和隐藏窗口，不注册全局键盘钩子。Linux 云环境可以运行 `cargo test --locked --lib --bin capslock-plus-settings` 验证配置读写、键码转换和映射表逻辑。

## 项目路线图

后续目标和待验证事项见[项目路线图](ROADMAP.md)。
