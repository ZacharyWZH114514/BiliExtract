<div align="center">

<img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/main/assets/icon.png" width="96" alt="BiliExtract">

# BiliExtract for fnOS · v1.2.1

**飞牛 fnOS 原生 Web 版 · x86_64 `.fpk`**

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-d94f6b.svg)](https://github.com/the-shop/mitnc)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
![fnOS](https://img.shields.io/badge/fnOS-x86_64%20fpk-00AEEC)
![Status](https://img.shields.io/badge/Status-unsigned%20pre--release-f4c86a)

</div>

> [!WARNING]
> 这是 **未签名（`fnpack build --nosign`）的预发布测试包**，且尚未在 fnOS 实机验证。请只在可信局域网内安装测试。单独的 `v1.2.1` 稳定发布继续提供 Windows 桌面版，本预发布不会影响它的 `latest` 状态。

<p align="center">
  <img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/main/docs/fnos-web.png" alt="fnOS Web 界面预览" width="820">
  <br><sub>Web 界面预览（演示数据；实际保存路径以 NAS 环境为准）</sub>
</p>

## ✨ 本次内容

- **Native fnOS 应用**：复用 BiliExtract 的 Rust 解析、下载与合并引擎，增加内嵌 Web 前端与 HTTP 服务，以 `.fpk` 部署，不需要 Docker。
- **浏览器界面**：解析 BV / av / ep / 短链，选择分 P 与画质，实时进度/速度/ETA，取消下载，查看最近 30 条历史。
- **登录**：页面内扫码登录，或导入 `cookies.txt` / Cookie JSON。fnOS 版登录态保存为 `${TRIM_PKGVAR}/server_session.json`（0600 权限；不使用 Windows DPAPI）。
- **共享目录**：默认写入 `biliextract/downloads` 共享目录，页面「保存位置」显示实际路径，可在飞牛「文件管理」中查看。
- **内置 FFmpeg**：Linux x86_64 FFmpeg 9.0.2，用于无损合并音频与视频；Rust server 为 `x86_64-unknown-linux-musl` 静态构建。

## 📦 下载

| 文件 | 说明 |
| --- | --- |
| `BiliExtract-v1.2.1-fnos-x86.fpk` | fnOS x86_64 原生应用包（约 72 MB，**未签名测试包**） |
| `SHA256SUMS.txt` | 校验值 |

```text
b2002698510b7ebe7d0841655ca200c834077bd8320676735bfe403c44ec46b8  BiliExtract-v1.2.1-fnos-x86.fpk
```

## 🛠 安装

1. 将 `.fpk` 复制到能访问 NAS 的位置。
2. 在 fnOS 应用中心选择手动安装 / 本地安装，选中该文件。
3. 未签名包通常会触发“未验证应用”或“本地调试”提示（不同系统版本文案可能不同）；确认来源可信后再继续。
4. 安装后在 fnOS 桌面打开 **BiliExtract**，或直接访问 `http://<NAS_IP>:18080/`。

默认端口为 **18080**；桌面入口默认仅管理员可见。如果图标没有出现，请先在应用中心确认应用已启动。

## ✅ 验证状态

- Windows 构建的同源代码服务端通过了真实 B 站解析、真实下载合并与 API 测试；下载样本经 FFmpeg 确认为 MP4（H.264 + AAC）。
- 无头 Edge 测试覆盖解析、多 P 切换（4 个分 P）、画质选择、下载、历史、刷新后任务恢复与移动端布局。
- Linux server 交叉编译成功（musl 静态链接）；`.fpk` 经 fnpack 1.3.4 打包并检查了包内二进制、图标与许可证。
- **未在真实 fnOS 设备或虚拟机上安装启动**；真实扫码成功流程与有效 Cookie 登录也尚未实测。首次使用请查看 `${TRIM_PKGVAR}/info.log`。

## ⚠️ 已知限制

- 仅支持 **x86_64**，暂无 ARM64 包；没有 Docker 版。
- 未签名，不能作为正式应用上架；上架需要 fnOS 开发者证书。
- Web 服务使用 **HTTP**，没有应用级密码/登录校验。桌面入口默认仅管理员可见，但端口可直接访问，**请勿将 18080 暴露到公网**。
- 内置 Linux FFmpeg 需要 glibc ≥ 2.28；BiliExtract server 本身为 musl 静态链接。
- 登录态以 0600 明文 JSON 保存，请保护好 NAS 管理员权限。
- 只有一份共享的 B 站登录态与历史记录，不按 NAS 用户隔离。

## 📚 更多

安装、数据目录、安全说明、从源码构建与签名步骤见 [FNOS.md](https://github.com/ZacharyWZH114514/BiliExtract/blob/main/FNOS.md)。

如遇 bug，请到 [GitHub Issues](https://github.com/ZacharyWZH114514/BiliExtract/issues) 提交；请附 fnOS 版本、架构、复现步骤与 `${TRIM_PKGVAR}/info.log`（**请先删除 Cookie 与其他敏感信息**）。

> 非哔哩哔哩官方软件，仅用于下载你有权访问和保存的内容。
