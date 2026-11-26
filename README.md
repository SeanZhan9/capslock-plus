# Capslock Plus

Capslock Plus 是一个 Windows 后台工具。按住 Caps Lock 时，它会按配置将按键映射为其他按键。轻按 Caps Lock 仍可切换大小写锁定。

## 构建与运行

在 Windows 上使用 Rust 1.91 或更新版本构建：

```shell
cargo build --locked --release --bins
```

将 `target/release` 中的 `capslock-plus.exe` 和 `capslock-plus-settings.exe` 放在同一目录，然后启动 `capslock-plus.exe`。

1. 右键单击托盘图标，选择 **Settings…**。
2. 添加、修改或移除映射，然后选择 **Save changes**。
3. 回到托盘菜单，选择 **Reload Config** 使磁盘上的配置生效。如果新配置无法加载，后台会显示错误并继续使用上一次生效的映射。

设置窗口也可以单独启动。关闭窗口后，后台继续运行。两个程序共用 `capslock-plus.conf`，优先查找 EXE 所在目录，其次查找当前工作目录。两个位置都没有配置时会使用默认映射（H、J、K、L 对应方向键）。已有配置可以继续使用。设置窗口也支持修正无法解析的配置文本。

## 开发检查

运行 `cargo fmt --all -- --check` 检查格式。在 Windows 上，运行 `cargo test --locked` 执行测试。Linux 云环境可以运行 `cargo test --locked --lib --bin capslock-plus-settings` 验证配置读写和映射表逻辑。

## 项目路线图

后续目标和待验证事项见[项目路线图](ROADMAP.md)。
