# BiliExtract 第三方组件与许可证声明

BiliExtract 的原创源代码采用 **MIT + No Capture License (MITNC-1.1)**（全文见 `LICENSE` 文件，亦可在软件「关于 → 开源许可」中查看）。它是**源码公开（Source-Available）许可证，不是 OSI 定义的开源许可证**：个人、普通企业和研究项目均可使用、修改、商用和再分发；限制仅针对符合 MITNC-1.1 第 2 条“Excluded Party”定义并从事相关行为的 AI 实体。

MITNC-1.1 许可证项目与原文：<https://github.com/the-shop/mitnc>

## 使用说明

- 本软件是非官方的个人工具，与哔哩哔哩（Bilibili）及其关联公司没有关系，也未获得其背书。
- 本软件仅用于下载你有权访问、保存的内容；请遵守哔哩哔哩服务协议与著作权相关规定。
- 本软件不提供付费内容破解或 DRM 绕过。可下载的画质取决于你的账号权限以及 B 站接口实际返回的内容。

## 内置的 FFmpeg（重要）

发布版内嵌了 FFmpeg 可执行文件，仅用于把已下载的视频流与音频流合并为 MP4（不重新编码）：

- 版本与构建：`ffmpeg 9.0.2-essentials_build-www.gyan.dev`
- 来源：<https://www.gyan.dev/ffmpeg/builds/>，项目主页：<https://ffmpeg.org/>
- 许可证：**GNU General Public License v3（GPLv3）**。该构建启用了 `--enable-gpl` 与 `--enable-version3`。
- 对应源码获取：<https://ffmpeg.org/download.html>、<https://www.gyan.dev/ffmpeg/builds/>
- 许可证全文：<https://www.gnu.org/licenses/gpl-3.0.html>

FFmpeg 是作为独立可执行文件被调用的，其许可证独立于 BiliExtract 的 MITNC-1.1 许可代码，仍单独适用 GPLv3。如果你重新分发包含该 FFmpeg 二进制的版本，请自行遵守 GPLv3 的相应义务（包括提供对应源码等）。

## Rust 依赖

以下为主要直接依赖；精确版本由 `Cargo.lock` 固定。传递依赖及其许可证文本可在对应的 crate 源码包中查看。

| 组件 | 版本 | 许可证 |
| --- | --- | --- |
| eframe / egui | 0.32.3 | MIT OR Apache-2.0 |
| reqwest | 0.12.28 | MIT OR Apache-2.0 |
| serde / serde_json | 1.0.230 / 1.0.158 | MIT OR Apache-2.0 |
| regex | 1.13.2 | MIT OR Apache-2.0 |
| md-5 | 0.10.6 | MIT OR Apache-2.0 |
| url / percent-encoding | 2.5.9 / 2.3.2 | MIT OR Apache-2.0 |
| dirs | 6.0.0 | MIT OR Apache-2.0 |
| chrono | 0.4.46 | MIT OR Apache-2.0 |
| image | 0.25.10 | MIT OR Apache-2.0 |
| qrcode | 0.14.1 | MIT OR Apache-2.0 |
| rfd | 0.15.4 | MIT |
| winresource（仅构建期） | 0.1.34 | MIT |

其余传递依赖（如 winit、glow、tokio、hyper、rustls/native-tls 等）的版权与许可证归各自作者所有。完整依赖树可通过在项目目录运行 `cargo metadata` 或查看 `Cargo.lock` 获得。

其中 `egui 0.32.3` 使用了 `vendor/egui` 下的本地最小补丁（命中测试改为按控件 ID 比较，避免坐标含 NaN 时触发 panic），许可证仍为 MIT OR Apache-2.0。

## 平台组件

程序调用了 Windows 系统自带的 `crypt32.dll`（DPAPI 数据保护）、`kernel32.dll`、`user32.dll` 与 `explorer.exe`，这些组件属于 Windows 操作系统。

## 服务接口

软件通过 HTTPS 访问哔哩哔哩的公开 Web 接口（`api.bilibili.com`、`passport.bilibili.com`）以完成扫码登录、视频信息解析与媒体流获取；哔哩哔哩及相关名称、服务归其权利人所有。
