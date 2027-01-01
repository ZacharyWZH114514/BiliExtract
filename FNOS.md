<div align="center">

# BiliExtract for fnOS

**飞牛 fnOS 原生 Web 版 · x86_64 `.fpk`**

</div>

BiliExtract 的 fnOS 适配不是把 Windows 桌面界面搬过去，而是复用同一个 Rust 解析、下载与合并引擎，增加内嵌 Web 前端和 HTTP 服务，再由 fnOS 作为 Native 应用托管。安装后从飞牛桌面点击 BiliExtract 图标，即可在 fnOS 窗口内打开界面；也可以直接在浏览器访问 `http://<NAS_IP>:18080/`。

<p align="center">
  <img src="docs/fnos-web.png" alt="fnOS Web 界面预览" width="860">
  <br><sub>Web 界面预览（演示数据；实际保存路径以 NAS 环境为准）</sub>
</p>

> [!IMPORTANT]
> 当前产物是 **未签名（`fnpack build --nosign`）的本地测试包**。本次构建环境没有 fnOS 实机，因此尚未完成 fnOS 上的安装与启动验证。请只在可信局域网内安装测试，详见[验证状态](#-验证状态)。

## ✨ 功能

- **浏览器操作**：粘贴 B 站链接（支持 BV / av / ep / 短链），解析后选择分 P、画质并下载。
- **下载与合并**：复用桌面版的 Rust 下载器（4 MB 分块 Range、备用 CDN），内嵌 Linux x86_64 FFmpeg 9.0.2 无损合并为 MP4（`-c copy`）。
- **登录方式**：页面内展示二维码，用哔哩哔哩手机 App 扫码；或导入 Netscape 格式 `cookies.txt` / Cookie JSON。
- **任务与历史**：后台任务、实时进度、速度、ETA、取消下载；最近 30 条历史记录；刷新页面后任务与历史仍会保留。
- **下载目录**：默认保存到 fnOS 共享目录 `biliextract/downloads`（可在飞牛「文件管理」中访问）；页面「保存位置 → 更改」可设置其他可写绝对路径，支持 fnOS 共享/授权目录快捷填入、写入权限校验、重启后保留与一键恢复默认。
- **响应式界面**：桌面浏览器、fnOS 内嵌窗口和手机浏览器均可使用，无外部 CDN 依赖。

## 📦 产物

本地构建产物为：

```text
dist/BiliExtract-v1.2.2-fnos-x86.fpk
```

已发布为 GitHub 预发布：[v1.2.2-fnos](https://github.com/ZacharyWZH114514/BiliExtract/releases/tag/v1.2.2-fnos)

- 下载：[`BiliExtract-v1.2.2-fnos-x86.fpk`](https://github.com/ZacharyWZH114514/BiliExtract/releases/download/v1.2.2-fnos/BiliExtract-v1.2.2-fnos-x86.fpk)
- 校验：[`SHA256SUMS.txt`](https://github.com/ZacharyWZH114514/BiliExtract/releases/download/v1.2.2-fnos/SHA256SUMS.txt)
- SHA-256：`dd061523d246e3a6ef0e2241024914a1145b907ed6df8022b4afbdbf5c9fd7fc`

> 版本说明：fnOS 包版本为 1.2.2（高于之前的 1.2.1-fnos，可用于应用中心升级）；Windows 稳定版仍为 1.2.1。

包内包含：

- `biliextract-server`：`x86_64-unknown-linux-musl` 静态链接的 Rust 后端（同时内嵌 Web 前端、图标）。
- `ffmpeg`：Linux x86_64 FFmpeg 9.0.2，用于无损合并。
- `licenses/`：MITNC-1.1、第三方组件声明、GPLv3 与 imageio-ffmpeg 的 BSD-2-Clause 许可文本。
- fnOS 清单、桌面入口、共享目录声明与 `cmd/main` 生命周期脚本。

> 这是一份**未签名测试包**，只适合本地安装调试；正式上架应用中心需要使用 fnOS 开发者证书签名，并先在真机上完成验证。

## 🛠 安装

1. 将 `BiliExtract-v1.2.2-fnos-x86.fpk` 复制到能访问 NAS 的位置。
2. 在 fnOS 应用中心选择手动安装 / 本地安装，选中这个 `.fpk`。
3. 未签名包通常会触发“未验证应用”或“本地调试”提示（不同 fnOS 版本文案可能不同）；确认来源可信后再继续。
4. 安装完成后，在 fnOS 桌面打开 **BiliExtract** 图标。首次启动会准备运行文件并监听端口。
5. 如果桌面图标没有出现，可直接访问 `http://<NAS_IP>:18080/`，或在应用中心检查应用是否已启动。

如果已经安装过 1.2.1-fnos，可在应用中心手动安装 1.2.2 包进行升级；数据、历史与共享目录会保留。

### 端口

默认端口为 **18080**（清单 `service_port` 与入口配置一致）。如果该端口已被其他服务占用，应用会启动失败，可查看应用日志中的 `ERROR: BiliExtract stopped during startup`。

如确需更换端口，请同时修改以下两处并重新打包：

- `fnos/biliextract/manifest` 的 `service_port`
- `fnos/biliextract/app/ui/config` 的 `port`

`cmd/main` 会优先使用 fnOS 提供的 `TRIM_SERVICE_PORT`，无需再改；其中的 `18080` 只是回退默认值。

### 权限与可见性

- 运行用户：fnOS 包用户（`config/privilege` 中 `run-as: package`）。
- 桌面入口：`allUsers: false`，默认限制为管理员可见。该设置**只控制 fnOS 桌面入口**，不保护直接端口访问。
- Web 服务没有额外的应用层登录或密码，请阅读[安全说明](#-安全说明)。

## 🚀 使用

1. 打开 BiliExtract 页面，在输入框粘贴链接或 BV 号，点击「解析视频」。
2. 在结果卡片中选择分 P 和画质，点击「下载视频」。
3. 在「下载任务」中查看进度，可取消进行中的任务；完成后任务会显示文件路径并带有复制按钮。
4. 在页面「保存位置」查看当前下载目录并打开对应的飞牛共享目录查看 MP4；如需保存到其他位置，点击「更改」设置（见[更改下载目录](#更改下载目录)）。
5. 需要更高画质时，在「账号」卡片中「扫码登录」，或「导入 Cookies」。

浏览器无法像 Windows 桌面版一样直接唤起资源管理器或飞牛文件管理器，因此 Web 版提供「复制路径」，再在文件管理器中打开对应目录。

### 登录与画质

- **未登录**：B 站通常最高只返回 480P 公开流。
- **登录后**：列出账号权限内的可用画质（以接口实际返回为准）；不绕过付费墙。
- 扫码登录：点击「扫码登录」，用哔哩哔哩手机 App 扫码并确认。
- 导入 Cookies：粘贴 `cookies.txt`，或在弹窗中选择文件。支持 Netscape 格式、Cookie JSON 数组/对象，以及 `cookies.txt` 的常见变体。

### 更改下载目录

<p align="center">
  <img src="docs/fnos-download-dir.png" alt="更改下载目录" width="680">
  <br><sub>更改下载目录（演示数据）</sub>
</p>

1. 在右侧「保存位置」卡片点击「更改」。
2. 输入 NAS 上的**绝对路径**（例如 `/vol1/1000/BiliExtract/Favorites`），或点击「常用位置」中的默认目录 / 已授权目录填入。
3. 点击「保存」。服务端会创建不存在的目录，并实际写入一个临时探测文件验证写入权限；只有成功后才保存设置。
4. 新目录对**之后创建**的下载任务生效；正在下载或解析中的任务仍使用创建时的目录。页面「保存位置」会显示当前路径，自定义时带「自定义」标签。
5. 点击「恢复默认」可切回 fnOS 声明的共享目录。

权限说明：写入权限由应用运行用户（`run-as: package`）决定。管理员可在 fnOS 的应用设置中给 BiliExtract 添加「授权目录」；已授权的路径会通过 `TRIM_DATA_ACCESSIBLE_PATHS` 出现在「常用位置」中。如果新增授权后没有出现，请重启应用。新目录若不在共享/授权目录内，保存时的写入探测失败会返回错误。

自定义目录保存在 `${TRIM_PKGVAR}/server_settings.json`（0600 权限）。如果服务启动时该目录已经不存在或不可写，会回退到默认共享目录并在日志中记录。

## 🗂 数据与目录

| 内容 | 位置 |
| --- | --- |
| 登录态 | `${TRIM_PKGVAR}/server_session.json`（权限 0600，明文 JSON） |
| 下载历史 | `${TRIM_PKGVAR}/server_history.json`（权限 0600，最近 30 条） |
| 下载目录设置 | `${TRIM_PKGVAR}/server_settings.json`（权限 0600；保存自定义目录，恢复默认后值为 `null`） |
| 日志 / PID | `${TRIM_PKGVAR}/info.log`、`app.pid` |
| 下载文件 | 默认共享目录 `biliextract/downloads`（`TRIM_DATA_SHARE_PATHS` 第一项）或页面中保存的自定义可写目录；以「保存位置」显示的路径为准 |
| 回退下载目录 | `${TRIM_PKGVAR}/downloads`（仅在共享目录不可用时） |

- `TRIM_PKGVAR` 是 fnOS 分配给应用的私有数据目录，不是 Windows 的 `%LOCALAPPDATA%`。
- 登录态在 fnOS/Linux 版中使用 **0600 权限的明文 JSON**，不使用 Windows DPAPI；拥有 NAS 管理员或 root 权限的人可能读取它。
- 自定义下载目录在服务启动时会重新验证；不可用时回退到默认共享目录并在日志中记录。修改下载目录只影响之后创建的任务。
- 如果安装包来自 Windows 构建、Unix 可执行位丢失，`cmd/main` 会把二进制复制到 `${TRIM_PKGVAR}/bin/` 并赋予可执行权限；如果已安装目录可写，则优先直接 `chmod` 后使用。
- 本应用不会主动删除下载目录中的 MP4。卸载应用时系统对私有数据目录的处理以 fnOS 的行为为准，建议卸载前自行备份登录态、历史与设置。

## 🔐 安全说明

- Web 服务监听 `0.0.0.0:18080`，使用 **HTTP**，没有应用级密码或账号体系。**请只在可信局域网或 VPN 内使用，不要把 18080 端口映射到公网。**
- 桌面入口默认仅管理员可见，但任何能访问该端口的人都可以直接使用页面（包括查看/清空历史、替换 B 站 Cookie、创建下载任务、修改下载目录）。
- B 站 Cookie 以 0600 权限保存，但未加密；请保护好 NAS 管理员账户与备份。
- 本应用没有遥测、统计或向其他服务器上传 Cookie 的功能。

## ✅ 验证状态

本次开发在 Windows 机器上完成，实际验证情况如下：

| 项目 | 结果 |
| --- | --- |
| 单元测试 | `cargo test`：桌面 12 项、服务端 11 项（含下载目录准备与写入探测清理）通过 |
| Windows 构建的同源代码 server | 启动成功；`/api/health`、`/api/me`、`/api/history`、静态页面/图标正常 |
| 真实 B 站解析 | 成功解析 `BV1GJ411x7h7`（6 个画质、封面、标题、UP 主） |
| 真实下载合并 | 360P H.264 约 14.1 MB，约 7 秒完成；FFmpeg 确认 MP4 含 H.264 视频与 AAC 音频 |
| 下载目录设置 | 相对路径、空路径、文件路径均返回 400；不存在的可写目录会自动创建；保存前执行写入探测；`/api/me` 返回建议目录；设置写入 `server_settings.json` 并在重启后保持；实际下载文件落在新目录；恢复默认后重启仍为默认 |
| Web 界面（Edge 无头浏览器） | 解析、画质选择、下载、进度、历史、刷新后任务恢复、移动端布局及下载目录弹窗（错误提示、快捷填入、保存、恢复默认、刷新保留）均通过；无页面 JS 异常 |
| 登录 | 二维码生成与轮询返回 `waiting` 正常；Cookie 导入错误提示正常；未用真实账号完成扫码成功流程 |
| Linux 构建 | `cargo zigbuild --target x86_64-unknown-linux-musl --release` 成功；ELF64 x86_64、无解释器与动态库依赖 |
| `.fpk` 打包 | fnpack 1.3.4 `build --nosign` 成功；包结构与内嵌二进制/图标检查通过 |
| fnOS 实机 | **未验证**：本次环境没有 fnOS 设备或虚拟机，未实际安装/启动/下载 |

Linux server 已在目标架构上完成静态链接，但本次未在 Linux 用户态执行它；因此首次真机使用时请先检查应用日志（`${TRIM_PKGVAR}/info.log`）。内嵌 Linux FFmpeg 由 glibc 动态链接，构建要求 glibc ≥ 2.28；若使用的是更旧的基础系统，需要替换为兼容的 FFmpeg 构建。

## 🔨 从源码构建

### 环境

- Rust stable，已安装目标 `x86_64-unknown-linux-musl`
- [`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild) 与 Zig 0.13.x（用于交叉编译）
- [fnpack](https://developer.fnnas.com/docs/cli/fnpack/) 1.3.x
- Windows PowerShell 5.1+（仓库内脚本按 Windows 环境编写；Linux/macOS 可手动执行等价命令）

### 一键脚本（Windows）

将 `cargo-zigbuild`、`zig`、`fnpack` 放到 PATH 后，在仓库根目录运行：

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-fnos.ps1
```

脚本会依次：

1. 执行 `cargo zigbuild --no-default-features --bin biliextract-server --target x86_64-unknown-linux-musl --release`；
2. 把 `target\x86_64-unknown-linux-musl\release\biliextract-server` 复制到 `fnos\biliextract\app\`；
3. 如果缺少 `fnos\biliextract\app\ffmpeg`，调用 `scripts\fetch-ffmpeg-linux.ps1` 下载并校验 Linux FFmpeg；
4. 在 `dist\` 中执行 `fnpack build --nosign`，输出 `dist\BiliExtract-v<version>-fnos-x86.fpk`。

已有交叉编译产物时可以只打包：`powershell -File scripts\build-fnos.ps1 -SkipBuild`；已有 FFmpeg 时添加 `-SkipFfmpeg`。

### 手动步骤（等价）

```powershell
# 1) Linux 静态 server
cargo zigbuild --no-default-features --bin biliextract-server --target x86_64-unknown-linux-musl --release
Copy-Item target\x86_64-unknown-linux-musl\release\biliextract-server fnos\biliextract\app\biliextract-server -Force

# 2) Linux FFmpeg 9.0.2（从 imageio-ffmpeg 0.8.2 wheel 提取，会校验 SHA-256）
powershell -ExecutionPolicy Bypass -File scripts\fetch-ffmpeg-linux.ps1

# 3) 打包（未签名，仅本地安装）
fnpack build --nosign --directory fnos\biliextract
```

`fnpack build` 会在当前目录生成 `biliextract.fpk`。构建脚本会把它移动到 `dist\BiliExtract-v<version>-fnos-x86.fpk`。

### 签名

正式上架不能使用未签名包。准备好 fnOS 开发者证书与私钥后，按官方“应用签名”文档导入，然后不带 `--nosign` 执行构建。`fnpack cert` 支持：

```bash
fnpack cert import -key ./developer.key -crt ./developer.crt
fnpack build --directory fnos/biliextract
```

当前仓库不包含任何 fnOS 开发者私钥。应用上架流程请参考飞牛官方文档：<https://developer.fnnas.com/>。

### 直接运行 server 调试

Linux 上可以不经过 fnOS 直接启动（需自行指定数据目录、下载目录和 FFmpeg）：

```bash
BILIEXTRACT_DATA_DIR=/tmp/biliextract-data \
BILIEXTRACT_DOWNLOAD_DIR=/tmp/biliextract-downloads \
BILIEXTRACT_HOST=127.0.0.1 \
BILIEXTRACT_PORT=18080 \
BILIEXTRACT_VERSION=1.2.2 \
FFMPEG_PATH=/path/to/ffmpeg \
./biliextract-server
```

Windows 上可以用同一份源码构建调试版：

```powershell
cargo run --no-default-features --bin biliextract-server
```

`BILIEXTRACT_VERSION` 会覆盖页面与 API 中显示的版本号；通过 fnOS 启动时，`cmd/main` 会自动将 `TRIM_APPVER` 作为该变量传入。直接运行调试版时可以不设置，此时显示源码包版本。

注意：Windows 调试版会在 `BILIEXTRACT_DATA_DIR`（未设置时为 `%LOCALAPPDATA%\BiliExtract`）中写入 `server_session.json`、`server_history.json` 与 `server_settings.json`，测试时请设置独立目录，避免碰到桌面版数据。

## 🧱 源码结构

```text
BiliExtract/
├─ src/
│  ├─ bin/biliextract-server.rs  # fnOS/Web 版 HTTP 服务（tiny_http），复用共享模块
│  ├─ server_storage.rs          # Linux 端登录态、历史与设置（0600 JSON）
│  ├─ api.rs                     # B 站接口、扫码、画质（桌面/服务端共用）
│  ├─ download.rs                # 下载、合并、取消（桌面/服务端共用）
│  ├─ ffmpeg.rs                  # Windows 内嵌 exe / Unix 外部 ffmpeg 查找
│  └─ ...
├─ web/index.html                # 内嵌到 server 的单文件 Web UI
├─ fnos/biliextract/
│  ├─ manifest
│  ├─ app/ui/config
│  ├─ app/ui/images/
│  ├─ cmd/main                   # 启停/状态/日志/二进制权限处理
│  ├─ config/privilege
│  ├─ config/resource            # 声明 biliextract/downloads 共享目录
│  └─ wizard/
├─ scripts/fetch-ffmpeg-linux.ps1
├─ scripts/build-fnos.ps1
├─ FNOS.md
└─ ...
```

`src/bin/biliextract-server.rs` 通过 `#[path = "..."]` 直接复用 `api`、`download`、`models`、`ffmpeg`、`util` 模块，不导入桌面专用模块（egui、DPAPI 存储、Windows 通知、CLI）。前端通过 `/api/...` 与后端通信；`include_str!("../../web/index.html")` 使前端随二进制一起部署。

## ⚠️ 已知限制

- 仅提供 **x86_64**；ARM 设备需要重新交叉编译并准备 ARM64 Linux FFmpeg。
- 未签名，未在 fnOS 实机验证；上架需 fnOS 开发者证书。
- Web 服务为 HTTP，无应用级认证；不适合公网暴露。
- 单一的 B 站登录态与历史记录，不按 NAS 用户隔离。
- 没有桌面系统通知（只有页面内 Toast）；没有“打开文件/打开所在文件夹”按钮（提供复制路径）。
- 下载目录必须是应用运行用户可写的绝对路径；超出共享目录的路径需要先在 fnOS 中授权。页面不提供 NAS 文件树浏览器，只提供路径输入与 fnOS 共享/授权目录快捷填入。
- 停止应用会中断正在进行的下载，不会自动续传。
- 目前提供的是 Native 应用，不是 Docker Compose 版；x86_64 以外平台暂无预编译包。

## 🐞 反馈

如遇 fnOS 安装、启动或使用问题，请到 [GitHub Issues](https://github.com/ZacharyWZH114514/BiliExtract/issues) 提交。请附上：

- fnOS 版本与设备架构（x86_64 / ARM）；
- 是否是安装版/手动安装、是否签名；
- 复现步骤；
- 相关日志：`${TRIM_PKGVAR}/info.log`（**请先删除其中的 Cookie、路径中的敏感信息**）。

请勿在 Issue 中粘贴 Cookie、SESSDATA、令牌或 NAS 公网地址。

## 🧾 许可证

原创代码采用 **MIT + No Capture License (MITNC-1.1)**（见 [LICENSE](LICENSE)，Source-Available，非 OSI 开源）。内置 FFmpeg 9.0.2 单独适用 **GPLv3**；Windows 与 Linux 构建的来源和许可证说明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。
