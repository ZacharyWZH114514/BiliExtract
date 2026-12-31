<div align="center">

<img src="assets/icon.png" width="112" alt="BiliExtract 图标">

# BiliExtract

**哔哩视频提取器 · 原生 Rust 桌面应用**

把 B 站视频，干净地存成 MP4。

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-d94f6b.svg)](https://github.com/the-shop/mitnc)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
![Platform](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?logo=windows)
![Version](https://img.shields.io/badge/Version-1.2.1-00AEEC)
[![FFmpeg](https://img.shields.io/badge/FFmpeg-9.0.2-62b94f?logo=ffmpeg&logoColor=white)](https://ffmpeg.org/)
[![GitHub](https://img.shields.io/badge/GitHub-ZacharyWZH114514%2FBiliExtract-181717?logo=github)](https://github.com/ZacharyWZH114514/BiliExtract)

[下载](#-下载) · [界面预览](#-界面预览) · [功能特性](#-功能特性) · [从源码构建](#-从源码构建) · [问题反馈](#-问题反馈) · [许可证](#-许可证)

</div>

---

**BiliExtract** 是一个专注、轻量的 Windows 桌面工具：粘贴 B 站视频 / 番剧链接，选择分 P 与画质，软件直接请求 B 站 Web 接口，分别下载视频流和音频流，再调用内置 FFmpeg **无损合并为 MP4**。界面使用 Rust + egui 原生绘制，不依赖 Electron 或浏览器内核。

> [!IMPORTANT]
> 本项目并非哔哩哔哩官方软件。仅用于下载你有权访问、保存的内容，请遵守平台服务协议与著作权规定。本软件不提供付费内容破解或 DRM 绕过。

## 📦 下载

在 [Releases](../../releases/latest) 页面获取最新版本：

| 版本 | 文件 | 说明 |
| --- | --- | --- |
| **安装版** | [`BiliExtract-v1.2.1-setup.exe`](../../releases/latest/download/BiliExtract-v1.2.1-setup.exe) | 双击按向导安装，完成后可勾选 **启动 BiliExtract**；自动创建开始菜单与桌面快捷方式，带卸载程序 |
| **便携版** | [`BiliExtract-v1.2.1-portable.zip`](../../releases/latest/download/BiliExtract-v1.2.1-portable.zip) | 解压即用，无需安装；数据、设置、登录态与 FFmpeg 全部保存在程序旁的 `BiliExtractData` 目录 |
| 校验 | [`SHA256SUMS.txt`](../../releases/latest/download/SHA256SUMS.txt) | 下载后建议核对 SHA-256 |

### 安装版

1. 运行 `BiliExtract-v1.2.1-setup.exe`（按当前用户安装，无需管理员权限）。
2. 默认安装到 `%LOCALAPPDATA%\Programs\BiliExtract`；可自行选择目录。
3. 安装完成后，保持 **“启动 BiliExtract”** 勾选，点击“完成”即可启动。
4. 开始菜单和桌面会生成快捷方式；可在“设置 → 应用”或开始菜单中卸载。

用户数据（登录态、设置、下载历史）保存在 `%LOCALAPPDATA%\BiliExtract`，**卸载程序不会删除这些数据**，重新安装后仍可沿用。

### 便携版

1. 将 `BiliExtract-v1.2.1-portable.zip` 解压到可写目录（不要直接在压缩包里运行）。
2. 打开文件夹，双击 `BiliExtract.exe` 即可启动。
3. 因为同目录包含 `portable.flag`，程序会自动进入便携模式：所有数据写入同目录的 `BiliExtractData\`。

> [!NOTE]
> 便携模式依赖程序目录可写，请不要把它放进只读目录或 `Program Files`。安装版目录中不包含 `portable.flag`，因此使用 `%LOCALAPPDATA%\BiliExtract`。

## 🖼 界面预览

<p align="center">
  <img src="docs/screenshot-main.png" alt="BiliExtract 主界面" width="860">
</p>

<details>
<summary><b>扫码登录 · 下载完成提醒 · 开源许可界面（点击展开）</b></summary>

<br>

| 扫码登录 | 开源许可界面 |
| --- | --- |
| <img src="docs/screenshot-login.png" alt="扫码登录" width="420"> | <img src="docs/screenshot-licenses.png" alt="开源许可" width="420"> |

<p align="center">
  <img src="docs/screenshot-toast.png" alt="下载完成提醒" width="860">
</p>

<p align="center">
  <img src="docs/screenshot-about.png" alt="关于界面" width="680">
</p>

</details>

## ✨ 功能特性

- **链接解析**：支持 `BV` / `av` / `ep` / `ss`、`b23.tv` 短链，以及含分享文字的整段文本。
- **分 P / 剧集**：普通多 P 视频与番剧 `ss` 季链接会列出全部可下载分 P；`ep` 链接直接定位到对应剧集。
- **扫码登录**：内置哔哩哔哩手机客户端扫码登录，也支持导入 Netscape 格式 `cookies.txt`；登录态使用 Windows DPAPI 加密保存在本机。
- **账号画质**：按账号实际权限列出可用画质（分辨率、编码、码率、预估大小），不绕过付费墙。
- **原生下载**：Rust 直接调用 B 站 Web 接口（含 WBI 签名），4 MB 分块 Range 下载，支持备用 CDN 线路。
- **无损合并**：内置 FFmpeg 9.0.2，自动将视频流与音频流合并为 MP4（`-c copy`，不重新编码）。
- **完成提醒**：下载完成后在应用右下角显示完成卡片（可打开文件 / 打开文件夹 / 关闭，自动消失）；应用在后台或最小化时，由下载线程直接发送 Windows 右下角系统通知。
- **下载历史**：记录最近 30 条下载，可直接打开文件或定位所在文件夹。
- **文件夹管理**：默认保存到 `视频\BiliExtract`，支持更改目录、打开目录、一键恢复默认目录；下载完成后可一键打开文件所在位置。
- **路径兼容**：`打开文件夹` / `所在位置` 使用 Explorer 原生命令行 `/select,"路径"`，含空格、逗号、中文的路径也能正确定位并选中文件（v1.2.1 修复）。
- **深色原生界面**：卡片式布局、20 px 左右栏间距、扫码弹窗、关于界面与内置许可证查看器。
- **关于与许可**：应用内可查看第三方组件声明、FFmpeg GPLv3 说明与 MITNC-1.1 许可证全文。
- **问题反馈**：页脚、错误提示弹窗与关于界面均提供「如遇 bug 请提交 Issue」入口，直达 GitHub Issues。
- **隐私**：无遥测、无统计、无后台上传。

## 🚀 快速开始

1. 启动 BiliExtract（安装版或便携版）。
2. 粘贴 B 站链接，点击「解析」（或在输入框内按 Enter）。
3. 在「视频信息」中选择分 P 与画质。
4. 点击「开始下载」；完成后可点击「打开文件」或「打开文件夹」。

### 登录与画质

- **未登录**：B 站通常只返回最高 480P 的公开流。
- **登录后**：列出账号权限内可用的画质；例如大会员账号可选择 1080P 高码率、4K 等（以接口实际返回为准）。
- 点击侧栏「扫码登录」，用哔哩哔哩手机 App 扫码并确认；或者点击「导入 cookies.txt」导入 Netscape 格式的 Cookie 文件。
- 点击「退出登录」会删除本机保存的登录会话。

## 🗂 数据存放位置

| 模式 | 数据目录 |
| --- | --- |
| 安装版 / 直接运行 exe | `%LOCALAPPDATA%\BiliExtract` |
| 便携版（存在 `portable.flag`） | 程序旁的 `BiliExtractData\` |
| 下载文件默认位置 | `%USERPROFILE%\Videos\BiliExtract`（可更改） |

数据目录内包含：`session.dat`（DPAPI 加密的登录 Cookie）、`settings.json`、`history.json`、`app.log`（不记录 Cookie 与密码）以及首次合并时释放的 `bin\ffmpeg.exe`。下载过程的临时目录以 `.biliextract-tmp-` 开头，任务结束自动删除；异常遗留的临时目录会在后续下载时清理。

## 🔐 代码签名

发布版使用本地自签名代码签名证书签名：

| 项目 | 信息 |
| --- | --- |
| 签名者 | `CN=ZacharyWZH` |
| 证书类型 | 本地自签名代码签名证书（RSA 3072 / SHA-256） |
| SHA-1 指纹 | `12117E2062B33E4F9CFD490AB72ED65C6EB26920` |
| 公钥证书 | [`signing/ZacharyWZH-codesign.cer`](signing/ZacharyWZH-codesign.cer) |
| 详细说明 | [`SIGNING.md`](SIGNING.md) |

> 自签名证书只在手动信任它的电脑上显示为可信；其他电脑的策略与 SmartScreen 可能仍会提示。详细的验证、信任导入与移除命令见 [SIGNING.md](SIGNING.md)。

## 🔨 从源码构建

环境要求：Windows 10/11 x64、Rust stable（MSVC 工具链）、Visual Studio Build Tools（C++ 生成工具 + Windows SDK）、PowerShell 5.1+。制作安装包还需要 [NSIS](https://nsis.sourceforge.io/) 3.x。

```powershell
git clone https://github.com/ZacharyWZH114514/BiliExtract.git
cd BiliExtract

# 1) 获取 FFmpeg essentials 构建（放置到 assets\bin\ffmpeg.exe，不会提交进 Git）
powershell -ExecutionPolicy Bypass -File scripts\fetch-ffmpeg.ps1

# 2) 测试并构建（发布版会把 FFmpeg、图标与版本资源内嵌进 exe）
cargo test
cargo build --release
```

发布构建会将 `assets/bin/ffmpeg.exe` 通过 `include_bytes!` 嵌入 `target\release\biliextract.exe`，用户机器上无需单独安装 FFmpeg。

### 打包安装版与便携版

```powershell
# 构建便携目录
$stage = "dist\BiliExtract-v1.2.1-portable"
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item target\release\biliextract.exe "$stage\BiliExtract.exe"
Copy-Item LICENSE, THIRD_PARTY_NOTICES.md, README.md, SIGNING.md $stage
Copy-Item signing, docs -Destination $stage -Recurse
New-Item -ItemType Directory -Force -Path "$stage\assets" | Out-Null
Copy-Item assets\icon.png, assets\icon.ico "$stage\assets"
Set-Content "$stage\portable.flag" "BiliExtract portable mode"
Compress-Archive -Path $stage -DestinationPath "dist\BiliExtract-v1.2.1-portable.zip" -Force

# 编译安装包（输出到 dist\BiliExtract-v1.2.1-setup.exe）
makensis installer\BiliExtract.nsi
```

### 开发用命令行模式

```powershell
BiliExtract.exe --cli-info "https://www.bilibili.com/video/BV1W94y1Y71j" "info.json"
BiliExtract.exe --cli-download "https://www.bilibili.com/video/BV1W94y1Y71j" "D:\Videos\out" "result.json" 0
BiliExtract.exe --cli-notify "BiliExtract · 下载完成" "测试通知"
```

`quality_index` 对应 `--cli-info` 输出的 `qualities` 数组下标，默认 0 为当前登录态下的最高可用画质。CLI 模式复用本机保存的登录态。

## 🧱 项目结构

```text
BiliExtract/
├─ assets/                 # 图标、构建时本地放置的 ffmpeg.exe（不提交）
├─ docs/                   # README 截图
├─ installer/              # NSIS 安装脚本
├─ scripts/                # fetch-ffmpeg.ps1
├─ signing/                # 代码签名公钥证书
├─ src/
│  ├─ main.rs              # 入口、窗口设置、CLI 分发
│  ├─ app.rs               # egui 界面、事件循环、关于/许可/登录/完成提醒
│  ├─ api.rs               # B 站接口：解析、WBI 签名、扫码登录、画质
│  ├─ download.rs          # 分块下载、取消、合并、进度
│  ├─ ffmpeg.rs            # release 模式下释放内嵌 FFmpeg
│  ├─ notify.rs            # Windows 托盘气球通知（右下角提醒）
│  ├─ storage.rs           # DPAPI 加密会话、设置、历史、日志
│  ├─ models.rs            # 数据模型
│  ├─ util.rs              # 链接归一化、文件名清洗、剪贴板、便携模式
│  └─ cli.rs               # --cli-info / --cli-download / --cli-notify
├─ vendor/egui/            # egui 0.32.3 本地补丁（命中测试 NaN 修复）
├─ Cargo.toml / Cargo.lock
├─ LICENSE                 # MITNC-1.1
├─ THIRD_PARTY_NOTICES.md  # 第三方组件与 FFmpeg GPLv3 声明
├─ SIGNING.md              # 代码签名说明
└─ README.md
```

## 🐞 问题反馈

如遇 bug，欢迎到 [GitHub Issues](https://github.com/ZacharyWZH114514/BiliExtract/issues) 提交反馈。应用内页脚、错误弹窗和「关于」界面也都有「如遇 bug 请提交 Issue」入口。

提交时请尽量附带：

1. BiliExtract 版本号与使用形态（安装版 / 便携版 / 从源码运行）；
2. 复现步骤与期望行为；
3. 相关截图或日志（安装版位于 `%LOCALAPPDATA%\BiliExtract\app.log`，便携版位于 `BiliExtractData\app.log`）。

> 请勿在 Issue 中粘贴 Cookie、SESSDATA、GitHub 令牌或其他敏感信息。

## 🧾 许可证与声明

### 原创代码：MIT + No Capture License（MITNC-1.1）

本项目的原创源代码采用 **[MIT + No Capture License (MITNC-1.1)](https://github.com/the-shop/mitnc/blob/v1.1/LICENSE)**，全文见 [LICENSE](LICENSE)。

- **Source-Available，不是 OSI 开源许可证**：MITNC-1.1 限制特定被排除方（Excluded Party）的抓取、训练等行为，因此不符合 OSI 开源定义；GitHub 会将其识别为 `Other`。
- **普通用户、独立开发者、普通公司和科研项目可自由使用、修改、商用和再分发**；限制只针对同时从事“利用公开作品训练通用模型”并实施不对称研究限制 / VIP 门控的特定 AI 实体。
- **NC = No Capture，不是 Non-Commercial**。如果你的使用场景需要标准的 OSI 开源许可证，请自行评估是否适用。

### 第三方组件与 FFmpeg

第三方 Rust 组件保留各自原有许可证（MIT / Apache-2.0 等）。发布版内嵌的 **FFmpeg 9.0.2** 构建单独采用 **GPLv3**（`--enable-gpl`、`--enable-version3`），作为独立可执行文件被调用，不受 MITNC-1.1 约束；来源、源码获取与完整声明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。

### 免责声明

本软件按“现状”提供，不附带任何明示或暗示担保。请仅下载你有权保存的内容，并自行承担使用风险与合规责任。

<div align="center">
<sub>Made with Rust · egui · FFmpeg</sub>
</div>
