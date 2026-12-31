# BiliExtract 代码签名说明

发布版 `BiliExtract.exe` 使用本地自签名代码签名证书进行签名，签名者名称为 **ZacharyWZH**。

## 证书信息

| 项目 | 值 |
| --- | --- |
| Subject | `CN=ZacharyWZH` |
| Issuer | `CN=ZacharyWZH` |
| Friendly Name | ZacharyWZH Code Signing |
| 类型 | 自签名代码签名证书（EKU: Code Signing） |
| 密钥算法 | RSA 3072，SHA-256 |
| SHA-1 Thumbprint | `12117E2062B33E4F9CFD490AB72ED65C6EB26920` |
| 生效日期 | 2026-12-31 |
| 到期日期 | 2029-12-31 |
| 公钥证书文件 | `signing/ZacharyWZH-codesign.cer` |

签名时使用了 RFC 3161 时间戳（DigiCert），因此即使证书日后到期，已签名的二进制仍可保留时间戳证明。

## 验证签名

在当前用户已信任该证书的 Windows 电脑上：

```powershell
Get-AuthenticodeSignature .\BiliExtract.exe | Format-List Status,StatusMessage,SignerCertificate,TimeStamperCertificate
signtool verify /pa /v .\BiliExtract.exe
```

预期结果：

- `Status : Valid`
- `SignerCertificate.Subject : CN=ZacharyWZH`
- `SignerCertificate.Thumbprint : 12117E2062B33E4F9CFD490AB72ED65C6EB26920`
- 存在时间戳证书

## 在其他电脑上信任

这是自签名证书，Windows 不会自动信任。如果要在另一台电脑上把它视为可信签名，可以只在该电脑的**当前用户**存储中导入公钥证书（需要交互式桌面会话）：

```powershell
$cer = ".\signing\ZacharyWZH-codesign.cer"
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\CurrentUser\Root
Import-Certificate -FilePath $cer -CertStoreLocation Cert:\CurrentUser\TrustedPublisher
```

或者使用 certutil：

```powershell
certutil -user -f -addstore Root ".\signing\ZacharyWZH-codesign.cer"
certutil -user -f -addstore TrustedPublisher ".\signing\ZacharyWZH-codesign.cer"
```

> 自签名证书不会获得公开 CA 信任，也不会自动消除 SmartScreen 提示；SmartScreen 信誉需要公开受信任的 EV/OV 代码签名证书和分发积累。请只导入你确认来源的公钥证书。

## 移除本机信任与证书

在当前用户存储中移除（不会删除已签名的 exe 文件，但该电脑将不再把这个签名视为受信任）：

```powershell
Remove-Item "Cert:\CurrentUser\Root\12117E2062B33E4F9CFD490AB72ED65C6EB26920"
Remove-Item "Cert:\CurrentUser\TrustedPublisher\12117E2062B33E4F9CFD490AB72ED65C6EB26920"
```

删除签名私钥（删除后无法再用同一张证书重签；可重新生成证书并重签）：

```powershell
Remove-Item "Cert:\CurrentUser\My\12117E2062B33E4F9CFD490AB72ED65C6EB26920"
```

## 本机生成证书时使用的命令

供维护者参考；生成新证书会产生新的指纹与到期日期：

```powershell
$cert = New-SelfSignedCertificate -Type CodeSigningCert -Subject "CN=ZacharyWZH" `
  -FriendlyName "ZacharyWZH Code Signing" -KeyAlgorithm RSA -KeyLength 3072 `
  -HashAlgorithm SHA256 -KeyExportPolicy NonExportable `
  -CertStoreLocation "Cert:\CurrentUser\My" -NotAfter (Get-Date).AddYears(3)
```

签名命令：

```powershell
signtool sign /fd SHA256 /sha1 12117E2062B33E4F9CFD490AB72ED65C6EB26920 `
  /tr http://timestamp.digicert.com /td SHA256 .\BiliExtract.exe
```
