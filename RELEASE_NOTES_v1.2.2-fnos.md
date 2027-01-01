<div align="center">

<img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/v1.2.2-fnos/assets/icon.png" width="96" alt="BiliExtract">

# BiliExtract for fnOS · v1.2.2

**飞牛 fnOS 原生 Web 版 · 下载目录可自定义**

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-d94f6b.svg)](https://github.com/the-shop/mitnc)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
![fnOS](https://img.shields.io/badge/fnOS-x86_64%20fpk-00AEEC)
![Status](https://img.shields.io/badge/Status-unsigned%20pre--release-f4c86a)

</div>

> [!NOTE]
> 这是替代此前 v1.2.1-fnos 测试包的更新预发布包。fnOS 应用中心只允许用更高版本升级，因此 fnOS 包版本提升到 **1.2.2**；Windows 稳定版仍为 v1.2.1，本预发布不会改变它的 `latest` 状态。

> [!WARNING]
> 这是 **未签名（`fnpack build --nosign`）的预发布测试包**，且尚未在 fnOS 实机验证。请只在可信局域网内安装测试。

<p align="center">
  <img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/v1.2.2-fnos/docs/fnos-download-dir.png" alt="更改下载目录" width="760">
  <br><sub>在「保存位置 → 更改」中设置下载目录（演示数据）</sub>
</p>

## ✨ 本次新增

- **自定义下载目录**：点击侧栏「保存位置」右侧的「更改」，输入 NAS 上的绝对路径即可调整保存位置；不再只能使用固定共享目录。
- **写入权限校验**：保存前会创建不存在的目录并写入临时探测文件，真实确认当前运行用户有写入权限才保存；失败时在弹窗中显示具体原因。
- **fnOS 目录快捷填入**：自动读取 fnOS 的共享目录与管理员授权的目录（`TRIM_DATA_ACCESSIBLE_PATHS`），在弹窗「常用位置」中一键填入。
- **持久化**：自定义目录保存在 `${TRIM_PKGVAR}/server_settings.json`（0600 权限），重启应用后继续生效；启动时若目录已不可用，会回退到默认共享目录并写入日志。
- **一键恢复默认**：弹窗中的「恢复默认」可切回 fnOS 声明的 `biliextract/downloads` 共享目录。
- **任务隔离**：「保存位置」的修改只影响之后创建的下载任务；正在下载或解析中的任务仍使用创建时选定的目录。
- **界面提示**：自定义目录生效后，「保存位置」卡片显示「自定义」标签；当前路径可一键复制。

## 📦 下载

| 文件 | 说明 |
| --- | --- |
| `BiliExtract-v1.2.2-fnos-x86.fpk` | fnOS x86_64 原生应用包（约 72 MB，**未签名测试包**） |
| `SHA256SUMS.txt` | 校验值 |

```text
dd061523d246e3a6ef0e2241024914a1145b907ed6df8022b4afbdbf5c9fd7fc  BiliExtract-v1.2.2-fnos-x86.fpk
```

## ⬆️ 安装与升级

1. 下载 `BiliExtract-v1.2.2-fnos-x86.fpk`。
2. 在 fnOS 应用中心选择手动安装 / 本地安装，选中该文件。
3. **从 1.2.1-fnos 升级**：1.2.2 的版本号更高，可以按应用中心提示进行升级安装；已有的应用私有数据与共享下载目录不会被本包覆盖。
4. 未签名包通常会触发“未验证应用”或“本地调试”提示（不同系统版本文案可能不同）；确认来源可信后再继续。
5. 安装后在 fnOS 桌面打开 **BiliExtract**，或访问 `http://<NAS_IP>:18080/`。

升级或停止应用会中断正在进行的下载任务；升级后请按需重新下载。

### 设置权限

目标目录必须对 BiliExtract 的包运行用户可写。若希望下载到共享目录之外的位置，管理员可在 fnOS 应用设置的「授权目录」中添加目录；新增授权后若未出现在弹窗的「常用位置」里，请重启应用。也可以直接使用现有共享目录下的子文件夹。

## ✅ 验证状态

- **下载目录**：相对路径、空路径、文件路径均返回 400；可写但不存在的目录会自动创建；启动时恢复并校验已保存目录；实际通过 API 与浏览器下载的文件均写入新目录；恢复默认后重启仍为默认。
- **Web 界面**：无头 Edge 测试覆盖了下载目录弹窗的错误提示、快捷填入、保存、刷新保留、恢复默认和 Escape 关闭，以及解析、下载、历史、任务恢复等回归流程；无页面 JS 异常。
- **单元测试**：桌面 12 项、服务端 11 项通过（新增下载目录准备与写入探测清理测试）。
- **Linux 构建**：`cargo zigbuild --target x86_64-unknown-linux-musl --release` 成功；server 为 ELF64 x86_64，无解释器、无动态库依赖。
- **`.fpk`**：fnpack 1.3.4 打包成功，已核对包内 server、FFmpeg、图标与许可证。
- **仍未验证**：fnOS 实机安装、升级、启动与下载；真实扫码成功流程与有效 Cookie 登录。

## ⚠️ 已知限制

- 仅提供 **x86_64**，暂无 ARM64 包；没有 Docker 版。
- 未签名、未在 fnOS 实机验证；正式上架需要 fnOS 开发者证书。
- Web 服务使用 **HTTP**，没有应用级认证；能访问 18080 端口的人都可以修改下载目录（限于应用写入权限内）与清空历史。**请只在可信局域网使用，勿暴露到公网。**
- 下载目录必须是绝对路径且应用有写入权限；页面不提供 NAS 文件树浏览器，只提供路径输入与常用位置填入。
- 只有一份共享的 B 站登录态、历史与下载目录设置，不按 NAS 用户隔离。
- 停止应用会中断正在进行的下载，不支持自动续传。
- 内置 Linux FFmpeg 9.0.2 需要 glibc ≥ 2.28；BiliExtract server 本身为 musl 静态链接。

## 📚 更多

安装、数据目录、安全说明、从源码构建与签名步骤见 [FNOS.md](https://github.com/ZacharyWZH114514/BiliExtract/blob/v1.2.2-fnos/FNOS.md)。

如遇 bug，请到 [GitHub Issues](https://github.com/ZacharyWZH114514/BiliExtract/issues) 提交；请附 fnOS 版本、架构、复现步骤与 `${TRIM_PKGVAR}/info.log`（**请先删除 Cookie 与其他敏感信息**）。

> 非哔哩哔哩官方软件，仅用于下载你有权访问和保存的内容。
