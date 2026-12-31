<div align="center">

<img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/main/assets/icon.png" width="96" alt="BiliExtract">

# BiliExtract v1.2.1

**修复文件夹定位 · 新增问题反馈入口**

[![License: MITNC-1.1](https://img.shields.io/badge/License-MITNC--1.1-d94f6b.svg)](https://github.com/the-shop/mitnc)
[![Rust](https://img.shields.io/badge/Rust-2021-orange?logo=rust&logoColor=white)](https://www.rust-lang.org/)
![Windows](https://img.shields.io/badge/Windows-10%20%7C%2011%20x64-0078D4?logo=windows)

</div>

<p align="center">
  <img src="https://github.com/ZacharyWZH114514/BiliExtract/raw/main/docs/screenshot-main.png" alt="BiliExtract 主界面" width="820">
</p>

## 🐞 修复

- **「所在位置」/「打开文件夹」打开上次选择的文件夹**
  - 原因：路径包含空格时，Rust 自动给整个 `/select,<路径>` 参数加上了引号，Explorer 无法识别 `/select` 开关，于是回退到上次打开的目录；含逗号的路径更容易触发。
  - 修复：改用 Explorer 原生命令行参数格式 `/select,"<路径>"`，并新增单元测试固定该格式。
  - 现在无论路径包含空格、中文还是逗号，都会打开文件所在目录并选中该文件。
  - 涉及入口：下载历史「所在位置」、下载完成后「打开文件夹」、右下角完成卡片「打开文件夹」。

## 💬 新增问题反馈入口

- 应用页脚新增 **「如遇 bug 请提交 Issue」**，点击直达 GitHub Issues。
- 错误提示弹窗新增 **「提交 Issue」** 按钮。
- 「关于」界面新增「问题反馈」区块与提交按钮。
- 仓库新增 Bug 报告 / 功能建议 Issue 模板，README 增加「问题反馈」章节。

## 📦 下载

| 文件 | 说明 |
| --- | --- |
| `BiliExtract-v1.2.1-setup.exe` | **安装版**：按当前用户安装，完成后可勾选启动，创建开始菜单/桌面快捷方式与卸载程序 |
| `BiliExtract-v1.2.1-portable.zip` | **便携版**：解压即用，数据写入程序旁 `BiliExtractData\` |
| `SHA256SUMS.txt` | 校验值 |

## 🔐 校验与签名

| 文件 | SHA-256 |
| --- | --- |
| `BiliExtract-v1.2.1-setup.exe` | `28ef326218f48bf7f27d6256bcb88aabff08622ac51b800d4533123383116256` |
| `BiliExtract-v1.2.1-portable.zip` | `6eba2c05677ee320f4f9a9c0a1a5d7655c4ff65da34a92579a3b6b82abfd8a9f` |

- 主程序与安装包均由 `CN=ZacharyWZH` 本地自签名代码签名证书签名，含 DigiCert 时间戳。
- 签名指纹：`12117E2062B33E4F9CFD490AB72ED65C6EB26920`；详细验证方式见 `SIGNING.md`。

## 📄 许可证

- 原创代码采用 **MIT + No Capture License (MITNC-1.1)**，Source-Available，非 OSI 开源。
- 普通个人、企业可商用与再分发；限制仅针对 MITNC-1.1 定义的被排除 AI 实体。
- 内置 FFmpeg 9.0.2 单独适用 **GPLv3**，详见 `THIRD_PARTY_NOTICES.md`。

## 🐞 反馈

如遇任何 bug，欢迎到 [GitHub Issues](https://github.com/ZacharyWZH114514/BiliExtract/issues) 提交反馈；请勿在 Issue 中粘贴 Cookie、令牌或其他敏感信息。

> 非哔哩哔哩官方软件，仅用于下载你有权访问和保存的内容。
