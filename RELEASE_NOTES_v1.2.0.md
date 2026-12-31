<div align="center">

<img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/main/assets/icon.png" width="96" alt="BiliExtract">

# BiliExtract v1.2.0

**原生 Rust 哔哩视频提取器 · 安装版 + 便携版**

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-d94f6b.svg)](https://github.com/the-shop/mitnc)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?logo=windows)

</div>

<p align="center">
  <img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/main/docs/screenshot-main.png" alt="BiliExtract 主界面" width="820">
</p>

## ✨ 本次更新

- **安装版 + 便携版双形态**
  - 安装版：NSIS 向导，按当前用户安装（无需管理员），自动创建开始菜单 / 桌面快捷方式与卸载程序，完成后勾选即可启动。
  - 便携版：解压即用；检测到 `portable.flag` 时，登录态、设置、历史、日志与 FFmpeg 全部写入程序旁的 `BiliExtractData` 目录。
- **下载完成提醒**
  - 应用右下角弹出完成卡片：显示文件名、画质与大小，可打开文件 / 打开文件夹 / 关闭，8 秒后自动消失，悬停暂停计时。
  - 应用处于后台或最小化时，下载线程直接发送 Windows 右下角系统通知，不依赖界面刷新。
- **全新的 20 px 左右分隔布局**：主内容区与侧栏之间保持 20 px 间距，通知卡片左右内边距 20 px。
- **许可证更新为 MITNC-1.1**：MIT + No Capture License，允许普通用户、企业商用与再分发，限制特定被排除 AI 实体的抓取与训练（Source-Available，非 OSI 开源）。
- **关于与开源许可界面**：内置 MITNC-1.1 全文、第三方组件声明与 FFmpeg GPLv3 说明。
- **修复与打磨**：修复 egui 命中测试崩溃（vendored patch）；扫码登录、下载进度、取消下载、历史记录与默认文件夹管理均已实测。

## 📦 下载

| 文件 | 说明 |
| --- | --- |
| `BiliExtract-v1.2.0-setup.exe` | **安装版**：双击安装，完成后自动出现“启动 BiliExtract”选项 |
| `BiliExtract-v1.2.0-portable.zip` | **便携版**：解压后运行 `BiliExtract.exe` |
| `SHA256SUMS.txt` | 上述文件的 SHA-256 校验值 |

### 安装版

1. 运行安装程序（按当前用户安装到 `%LOCALAPPDATA%\Programs\BiliExtract`，不需要管理员权限）。
2. 按向导完成安装。
3. 在完成页保持 **“启动 BiliExtract”** 勾选，点击“完成”启动。
4. 卸载不会删除 `%LOCALAPPDATA%\BiliExtract` 中的登录态、设置与下载历史。

### 便携版

1. 将 zip 解压到可写目录。
2. 双击 `BiliExtract.exe`。
3. 数据写入同目录 `BiliExtractData\`；请勿将 `portable.flag` 删除或与 exe 分离。

## 🔐 校验与签名

| 文件 | SHA-256 |
| --- | --- |
| `BiliExtract-v1.2.0-setup.exe` | `c259040381370b9d9ec9d3d0a5152d4132b3829a23b78c2e581c865cdac40f98` |
| `BiliExtract-v1.2.0-portable.zip` | `26f05930245b5e16a3a7540925d4340b8ce5efb576f8e63829c3fde5507bf7d8` |

- 安装包与其中的 `BiliExtract.exe` 均使用 `CN=ZacharyWZH` 本地代码签名证书签名（含 DigiCert RFC 3161 时间戳）。
- 证书 SHA-1 指纹：`12117E2062B33E4F9CFD490AB72ED65C6EB26920`。
- 这是自签名证书，本机已信任；其他电脑默认不会信任，验证与导入方法见 `SIGNING.md`。

```powershell
# 核对校验值
Get-FileHash .\BiliExtract-v1.2.0-setup.exe -Algorithm SHA256
Get-FileHash .\BiliExtract-v1.2.0-portable.zip -Algorithm SHA256

# 验证签名
Get-AuthenticodeSignature .\BiliExtract-v1.2.0-setup.exe | Format-List Status, SignerCertificate
```

## 🚀 特性速览

- `BV` / `av` / `ep` / `ss` / `b23.tv` 链接解析，多 P 与番剧剧集选择
- 手机扫码登录 / `cookies.txt` 导入，登录态 DPAPI 加密保存
- 按账号权限展示分辨率、编码、码率与预估大小
- 4 MB 分块 Range 下载、备用 CDN 线路、进度 / 速度 / 剩余时间、取消下载
- 内置 FFmpeg 9.0.2 无损合并 MP4（`-c copy`）
- 下载历史、文件夹管理、默认下载文件夹、下载完成通知

## 🧾 许可证

原创代码采用 **MIT + No Capture License (MITNC-1.1)**，属于 **Source-Available（非 OSI 开源）** 许可证。

- 普通个人、独立开发者、公司、科研项目可自由使用、修改、商用与再分发。
- 限制仅针对符合 MITNC-1.1 定义的特定 AI 实体（Excluded Party）的抓取、训练等行为。
- 完整文本见仓库 [LICENSE](https://github.com/ZacharyWZH114514/BiliExtract/blob/main/LICENSE)，许可证项目：<https://github.com/the-shop/mitnc>。
- 内置 FFmpeg 9.0.2 构建单独采用 **GPLv3**，作为独立可执行文件被调用，不受 MITNC-1.1 约束；来源与源码获取见 [THIRD_PARTY_NOTICES.md](https://github.com/ZacharyWZH114514/BiliExtract/blob/main/THIRD_PARTY_NOTICES.md)。

> 非哔哩哔哩官方软件，仅用于下载你有权访问和保存的内容。请遵守平台服务协议与著作权规定；本软件不提供付费内容破解或 DRM 绕过。

<div align="center">
<sub>Made with Rust · egui · FFmpeg</sub>
</div>
