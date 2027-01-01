<div align="center">

<h1><img src="site/name.png" alt="OpenCatbox" width="560"></h1>

[English](README.md) · **简体中文**

**在 PC、Android 和 iOS 上原生游玩《海猫鸣泣之时咲 ～猫箱与梦想的交响曲～》，支持英语、日语与简体中文。**

*逐块重建的棋盘，只为让魔女的茶会在主机之外继续下去。*

[![最新版本](https://img.shields.io/github/v/release/vVKamiVv/Open-Catbox-Project?label=release&color=b3242c)](https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest)
![支持平台](https://img.shields.io/badge/Windows%20·%20Linux%20·%20macOS%20·%20Android%20·%20iOS-6b3fa0)
[![许可证：MPL 2.0](https://img.shields.io/badge/license-MPL%202.0-c9a227)](LICENSE)

**[项目官网](https://vvkamivv.github.io/Open-Catbox-Project/zh/)** ·
**[下载](https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest)** ·
**[Mod 指南](https://vvkamivv.github.io/Open-Catbox-Project/zh/modding.html)** ·
**[更新日志](CHANGELOG.md)**

<a href="https://recomplauncher.com/game/open-catbox-project"><picture><source media="(prefers-color-scheme: dark)" srcset="https://recomplauncher.com/assets/press/launcher/badge-light.svg"><img alt="在 RecompLauncher 获取" src="https://recomplauncher.com/assets/press/launcher/badge-dark.svg" height="48"></picture></a>

<img src="site/screenshots/ep3-beatrice-red-truth.webp" alt="EP3 中贝阿朵莉切说出红字真实" width="820">

</div>

《海猫鸣泣之时咲 ～猫箱与梦想的交响曲～》（*Umineko no Naku Koro ni Saku ~Nekobako to Musou no Koukyoukyoku~*）的原生重制移植版，无需模拟器即可直接运行在电脑或手机上。游玩前，你需要准备自己拥有的 Switch 正版游戏本体。

> [!NOTE]
> 英语同人翻译 [Catbox English](https://github.com/andOlga/umineko-catbox-english)（&Olga 及贡献者）与
> [Catbox X](https://github.com/Foxdear/umineko-catbox-X-english)（Foxdear），以及简体中文同人汉化补丁
> [日不落汉化组（SNSTeam）](https://snsteam.club/saku/)，均是为 Switch 版游戏制作，并非为 Open Catbox 制作，各翻译/汉化团队均未参与本项目。
> 本项目绝不打包也不托管任何中文汉化补丁文件。请不要就 Open Catbox 的使用问题联系上述作者或汉化组，如有问题请
> [在本仓库提交 Issue](https://github.com/vVKamiVv/Open-Catbox-Project/issues)。

## 🟥 红字真实

- $\color{red}{\textsf{本仓库不包含任何游戏数据、密钥或反编译代码。}}$
- $\color{red}{\textsf{你必须拥有正版游戏才能游玩。}}$

## 🖼️ 游戏截图

<table>
  <tr>
    <td><img src="site/screenshots/ep1-battler-and-jessica.webp" alt="EP1 中通往洋馆小路上的战人与朱志香"></td>
    <td><img src="site/screenshots/ep1-the-family.webp" alt="EP1 中的藏臼、绘羽与夏妃"></td>
  </tr>
  <tr>
    <td><img src="site/screenshots/ep3-beatrice-red-truth.webp" alt="EP3 中贝阿朵莉切说出红字真实"></td>
    <td><img src="site/screenshots/config-advanced.webp" alt="游戏设置菜单中的 Advanced 高级标签页"></td>
  </tr>
</table>

<sub>以上截图取自英文版（Catbox English，已缩小展示），导入简体中文补丁后游戏内即显示中文。</sub>

## 🦋 黄金乡的现状

**与原版逐像素比对。** 在三个剧情特效场景与三个菜单界面的并排比对中，两百万像素里最多仅有 5 个像素存在细微差异（[验证方法](research/docs/alignment-plan.md#accuracy)）。原版剧情所用到的一切功能、特效与画面转场均已完整支持。

**相比 Switch 原版新增的特性：**

| | |
|---|---|
| ⚙️ **高级设置** | 窗口模式与窗口大小、垂直同步、帧率上限、超采样。手机与平板端还支持分辨率、屏幕常亮、后台播放声音、黑色画面边框、隐藏快捷按钮、Android 状态栏与 iOS 振动设置。 |
| 🎮 **按键控制** | 键盘、鼠标与手柄均可自定义键位，支持 Xbox、PlayStation 与 Switch 按键图标。 |
| 💾 **快速存档与读档** | 阅读剧情时，一键保存到上次在存档菜单使用的存档位，另一键直接读取。 |
| 🖼️ **鉴赏内容导出** | 可直接保存鉴赏模式中的图片、音乐、影片与角色立绘。 |
| 📸 **游戏截图** | PC 端按 F12，手机端点击画面旁的截图按钮；截图可在启动器中查看。 |
| 🖥️ **任意刷新率** | 120、144 与 240 Hz 显示器均能以正确速度运行。 |
| 📱 **触屏操作** | Android 与 iOS 端在画面旁提供保存、返回、快速存档/读档等按钮，画匣与角色立绘鉴赏支持双指缩放。 |
| 💬 **Discord 状态** | 在你的个人资料中显示当前阅读的篇章与章节，可在 **Config → Advanced** 中关闭。 |
| 🧩 **Mod 支持** | 支持替换图片、立绘、音乐、文本乃至修改剧情，可通过启动器的 **Mod** 页面安装（[指南](https://vvkamivv.github.io/Open-Catbox-Project/zh/modding.html)、[示例](examples/)）。 |
| 🏆 **成就系统** | 通过 [RecompLauncher](https://recomplauncher.com/game/open-catbox-project) 游玩时支持 PS4 版的奖杯成就。 |
| 🚀 **专用启动器** | 负责首次配置游戏、自动保持更新，并可直接播放游戏原声音乐；支持自动/手动备份存档、展示各存档进度、用代码将存档跨设备传到另一台电脑或手机，背景还会随你的存档进度切换标题画面。 |

## 🍰 筹备茶会

第 1 至第 3 步只需完成一次。之后只需打开启动器并点击 **开始游戏**。

1. **下载**对应你系统的启动器安装包（前往[最新版本发布页](https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest)）并完成安装（见下表）。
2. **启动器首次设置：选择你的游戏导出文件**，即从你自己的 Switch 导出的 NSP、XCI 或 `.nup` 文件。如需游玩日语原版，还需选择 1.0.3 更新补丁（若导出文件已合并更新则无需另选）。如果选择的是 NSP 或 XCI，还需提供你的 Switch 密钥文件 `prod.keys`。启动器会自动从这些文件中提取并配置游戏数据。
3. **选择语言：** **英语（Catbox English）**、**英语（Catbox X，目前至 EP7）**、**日语** 或 **简体中文（日不落汉化）**。
   - **英语：** 启动器会直接从原作者处下载英语翻译。
   - **简体中文：** 在 **语言** 页选择 **基础版** 或 **还原版**，点击 **下载**。启动器直接从[日不落汉化组（SNSTeam）](https://www.snsteam.club/download/saku/)的 MEGA 下载补丁。如无法连接 MEGA，可以导入 ZIP，桌面端也可选择解压后的文件夹。
4. 点击 **开始游戏**。

| 系统 | 下载文件 | 说明 |
|---|---|---|
| Windows 10 及以上 | `OpenCatbox-Setup.exe` | 直接运行安装。 |
| Linux | `OpenCatbox-x86_64.AppImage`、`.deb` 或 `.rpm` | 详见下方折叠说明。 |
| macOS 11 及以上 | `OpenCatbox-macOS.dmg` | 打开后将 **Open Catbox** 拖入“应用程序”；首次启动方法见下方。 |
| Android 9 及以上 | `OpenCatbox.apk` | 支持手机、平板与 Chromebook，详见下方。 |
| iPhone 与 iPad（iOS 15 及以上） | `OpenCatbox.ipa`（通过 AltStore 或 SideStore） | 详见下方。 |
| [RecompLauncher](https://recomplauncher.com/game/open-catbox-project) | 从其游戏目录安装 | 详见下方。 |

<details>
<summary><b>Linux</b></summary>

需要 64 位系统且 glibc 版本为 2.35 及以上（例如 Ubuntu 22.04、Debian 12、Fedora 36 或 SteamOS 3）。

- `OpenCatbox-x86_64.AppImage`：赋予可执行权限（`chmod +x`）后运行。部分系统运行 AppImage 需要安装 FUSE 库（Ubuntu 24.04 为 `libfuse2t64`）。
- `OpenCatbox-amd64.deb`（Debian / Ubuntu）：`sudo apt install ./OpenCatbox-amd64.deb`
- `OpenCatbox-x86_64.rpm`（Fedora）：`sudo dnf install ./OpenCatbox-x86_64.rpm`

播放游戏影片需要视频解码器。`.deb` 与 `.rpm` 会自动安装依赖；AppImage 则使用系统自带的 GStreamer 或 `ffmpeg`。若游戏中跳过影片，请安装 `ffmpeg`（Fedora 请安装 `gstreamer1-plugin-openh264`）。

</details>

<details>
<summary><b>macOS</b></summary>

支持 Apple Silicon 与 Intel 芯片。打开 `OpenCatbox-macOS.dmg`，将 **Open Catbox** 拖入“应用程序”。由于应用未经 Apple 签名，首次打开时 macOS 会进行拦截：

1. 从“应用程序”打开 **Open Catbox**，当系统提示无法验证时点击 **完成**。
2. 打开 **系统设置 → 隐私与安全性**，向下滚动找到“已阻止‘Open Catbox’”，点击 **仍要打开** 并确认。

之后即可正常打开。（macOS 14 及更早版本：按住 Control 点击应用，选择 **打开**，再次点击 **打开**。）

</details>

<details>
<summary><b>Android</b></summary>

在设备上打开 `OpenCatbox.apk`，并在系统提示时允许从浏览器安装应用。将游戏导出文件与密钥复制到设备后，在应用内的设置向导中选择它们。游戏数据约占用 11 GB 空间。卸载应用会同时删除游戏数据与存档，请务必先导出存档备份。有新版本发布时应用会主动提示更新。若 Vulkan 初始化失败，下次启动会自动切换到 OpenGL ES；你也可以在 **设置 → 疑难解答** 中手动更改 **图形后端**。

</details>

<details>
<summary><b>iPhone 与 iPad</b></summary>

本应用需通过 [AltStore](https://altstore.io) 或 SideStore 安装，并使用你自己的 Apple ID 签名（免费账号即可，之后每 7 天刷新一次）。在 AltStore 中进入 **Sources → +**，添加源地址
`https://github.com/vVKamiVv/Open-Catbox-Project/releases/latest/download/altstore.json`，随后在 **Browse** 中安装 Open Catbox；新版本也会在此作为更新显示。将游戏导出文件与密钥复制到“文件”App，再在应用内的设置向导中选择它们。游戏数据约占用 11 GB 空间。截至 2026-12-08，尚未在 iPad 实机上测试。

</details>

<details>
<summary><b>RecompLauncher</b></summary>

在 [RecompLauncher](https://recomplauncher.com/game/open-catbox-project)（支持 Windows、Linux、macOS 与 Android）中安装 Open Catbox 并选择你的游戏导出文件与密钥；它会自动完成配置、保持版本更新，并提供 PS4 版奖杯作为成就。截至 2026-12-08，尚未在 Linux、macOS 或 RecompLauncher 的 Android 客户端上测试。

</details>

<details>
<summary><b>手动配置与从源码构建（不使用启动器）</b></summary>

1. 从你的基础版 NSP（Title ID `01006A300BA2C000`）中提取 `data.rom` 到 `assets` 文件夹。
2. 将翻译补丁的 `patch.rom` 放入同一文件夹，若补丁包含 `exefs` 文件夹也一并放入：
   [Catbox English](https://github.com/andOlga/umineko-catbox-english)、
   [Catbox X](https://github.com/Foxdear/umineko-catbox-X-english)，或你自己获取的
   [日不落汉化组（SNSTeam）](https://snsteam.club/saku/)补丁文件（若使用 Atmosphère 包 `patch_atmos`，还需将
   `exefs_patches/` 下的 `.ips` 文件复制到 `exefs/` 目录内，因为引擎只读取 `exefs/` 中的 `.ips`；或直接使用 `patch_yuzu`）。
3. 使用 [Rust](https://www.rust-lang.org/) 构建并运行：

```bash
cargo build --release -p shin
```

将 `assets` 文件夹放在 `shin.exe`（Linux 与 macOS 下为 `shin`）同级目录，或将环境变量 `SHIN_ASSETS` 指向该目录。影片播放使用系统自带解码器：Windows 为 Media Foundation，Linux 为带 H.264 插件的 GStreamer（构建时需安装对应开发包），macOS 为 VideoToolbox。若系统解码失败且已安装 `ffmpeg`，游戏会回退到 `ffmpeg`，否则跳过影片。更多命令行选项请运行 `shin --help`。

</details>

启动器工作原理详见：[`launcher.md`](research/docs/launcher.md)。

## 🎮 移动棋子（操作方式）

| 键盘 / 鼠标 | 手柄（Switch 键位标注） | 功能 |
|---|---|---|
| 左键、空格、回车、下方向键 | A、下 | 前进、确认 |
| 退格、Escape、右键 | B | 返回、隐藏对话框、跳过演出 |
| 长按左键（或长按屏幕） | | 跳过演出 |
| Y | Y | 系统菜单 |
| X | X | 历史记录 |
| A / S | L / R | 自动模式 / 快进模式 |
| 按住左 Ctrl | | 按住快进 |
| F5 或 P / F9 或 L | ZR / ZL | 快速存档（鉴赏模式中为保存项目）/ 快速读档 |
| F11（Mac 为 Cmd+Ctrl+F）/ F12 | | 全屏 / 截图 |

在手机或平板上阅读剧情时可使用手势滑动：向右滑打开系统菜单，向左滑呼出自动、快进、历史记录与章节按钮，向下滑隐藏对话框。

<details>
<summary>更多按键</summary>

| 键盘 / 鼠标 | 手柄（Switch 键位标注） | 功能 |
|---|---|---|
| `-` / `=` | − / + | 上一章节 / 下一章节 |
| 上方向键 | 上 | 回退一行 |
| Page Up / Page Down | 右摇杆 | 滚动长文本 |

</details>

你可以在 **Config → Advanced → 按键设置** 中自定义所有键位。若希望使用 Xbox 的 A 键 / PlayStation 的 ✕ 键确认，可将 **确认键** 设为 **下**。

## 📜 棋盘规则

1. **忠于原版。** 演出时序、特效与菜单均源自原版游戏代码，并与原版逐一并排校验。
2. **完全开放。** 关于引擎的所有逆向研究与笔记均记录在 [`research/`](research/) 目录中。
3. **基于 DCNick3 开发的 [shin](https://github.com/DCNick3/shin)**，在此基础上作为独立项目持续演进。

<details>
<summary><b>🗝️ 洋馆内部：代码结构</b></summary>

| 路径 | 内容 |
|---|---|
| `shin/` | 游戏主引擎 |
| `shin-core/` | 游戏数据格式库 |
| `shin-render*`、`shin-audio`、`shin-video`、`shin-tasks`、`shin-window`、`shin-input`、`shin-primitives`、`shin-derive` | 渲染、音频、视频、多线程、窗口与输入模块 |
| `sdu/`、`shin-asm/` | 数据提取工具与脚本汇编器 |
| `launcher/` | 启动器 |
| `shin-android/`、`android/` | Android 库及 APK 构建脚本 |
| `ios/` | iOS 应用的 `Info.plist`、图标与启动画面；应用由 `.github/workflows/ios.yml` 构建（[`ios-port.md`](research/docs/ios-port.md)） |
| `third_party/winit/` | 面向 Android 与 iOS 打过补丁的 winit 副本（[`PATCHED.md`](third_party/winit/PATCHED.md)） |
| `site/` | 项目官网源码，随代码文档 [`rustdoc/`](https://vvkamivv.github.io/Open-Catbox-Project/rustdoc/) 一起发布至 GitHub Pages |
| `research/` | 引擎笔记与逆向工具；建议从 [`architecture.md`](research/docs/architecture.md) 开始阅读 |

</details>

## 🌹 致谢

- **[shin](https://github.com/DCNick3/shin)**（DCNick3 及贡献者）：本项目赖以成长的引擎基础。
- **[umineko-catbox-english](https://github.com/andOlga/umineko-catbox-english)**（andOlga 及贡献者）与
  **[Catbox X](https://github.com/Foxdear/umineko-catbox-X-english)**（Foxdear）：英语翻译补丁，为 Switch 版制作，并非为 Open Catbox 制作。
- **[日不落汉化组（SNSTeam）](https://github.com/Umineko-Project-CN/umineko-catbox-chinese)**：简体中文汉化补丁，为 Switch 版制作，并非为 Open Catbox 制作；汉化组未参与本项目，本项目亦不打包或托管补丁文件。
- **07th Expansion** 与 **Entergram**：原作与 Switch 版游戏发行方。

完整致谢名单请见 [CREDITS.md](CREDITS.md)。

## ⚖️ 许可证

采用与 shin 相同的 [Mozilla Public License 2.0](LICENSE) 许可证。

本项目与 Entergram、07th Expansion、shin 项目及各翻译/汉化团队均无隶属关系。
