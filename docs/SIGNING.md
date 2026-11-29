# RepoPrism 代码签名与公证方案

> 本文是签名方案的**单一权威**。目标是消除安装警告（macOS「无法验证开发者」、Windows SmartScreen），
> 而不是改变只读语义或最低系统版本。所有需要 Apple / 证书颁发机构账号的操作**必须由本人完成**，
> AI 只能准备配置、workflow 与验证脚本，无法代替购买证书或创建 Developer ID。

## 0. 摘要与决策建议

| 平台 | 推荐方案 | 硬性前提 | 年成本（约） | 能否全自动 CI | 主要阻塞点 |
|---|---|---|---|---|---|
| macOS | Developer ID Application + 公证（App Store Connect API） | 付费 Apple Developer 账号；Account Holder 创建证书；一台 Mac 生成 CSR | $99/年 | 可以（证书导出 p12 + API 密钥） | 需要账号与证书；公证要求 hardened runtime |
| Windows | OV 代码签名证书 + Azure Key Vault（relic `signCommand`） | 代码签名证书（非 SSL）；Azure 订阅 | 证书 $200–600/年 + Azure 少量费用 | 可以（云 HSM，无硬件 token） | 新证书需积累 SmartScreen 信誉或提交人工审核 |
| 过渡（零成本） | macOS ad-hoc 签名 + Windows 提交微软人工审核 | 无 | $0 | 部分 | 只能减轻、不能消除警告 |

**结论**：真正的「无警告」必须付费买证书。当前项目处于 0.x，建议按 §6 分阶段推进：
先做零成本过渡（P0），拿到证书后接 CI（P1），最后把 draft 转正式发布并核验信誉（P2）。

## 1. 现状与不签名的实际后果

- 产物：3 类桌面安装包（macOS dmg / Windows exe+msi / Linux deb+rpm+AppImage）+ 4 CLI + 4 MCP，全部是 draft release。
- macOS 有两个构建腿：`aarch64-apple-darwin`（原生）与 `x86_64-apple-darwin`（在 arm64 runner 上交叉编译，锁 `MACOSX_DEPLOYMENT_TARGET=10.15`）。**两个腿都要签名与公证**，缺一个就有一半用户看到警告。
- 不签名的后果：
  - macOS Intel（10.15）：「无法验证开发者」，需在「系统偏好设置 → 安全性与隐私」里手动允许。
  - macOS Apple Silicon：Gatekeeper 更严格，未签名/未公证的应用可能被直接阻止。
  - Windows：SmartScreen「Windows 已保护你的电脑」，需点「更多信息 → 仍要运行」。
  - Windows 11 开启 Smart App Control 的机器会**直接拦截**未签名应用，且无法对单个应用放行。

> 签名与公证**不改变** `minimumSystemVersion=10.15`、Mach-O `minos` 或前端 `build.target=safari13`。
> 用新版 SDK 编译并签名时仍可用 `MACOSX_DEPLOYMENT_TARGET=10.15` 锁住最低版本，二者不冲突。

## 2. macOS 方案：Developer ID + 公证

### 2.1 前置条件（需本人操作）

1. 加入 **Apple Developer Program**（付费，$99/年；免费账号无法公证）。
2. 在一台 Mac 上用「钥匙串访问 → 证书助理 → 从证书颁发机构请求证书」生成 CSR。
3. 在 [Certificates, IDs & Profiles](https://developer.apple.com/account/resources/certificates/list) 创建 **Developer ID Application** 证书并上传 CSR。
   - **只有 Account Holder 能创建 Developer ID Application 证书**；但可以用另一个邮箱生成 CSR 来关联不同 Apple ID。
4. 下载 `.cer` 并安装到 login 钥匙串，用 `security find-identity -v -p codesigning` 确认签名身份。
5. 为公证创建 **App Store Connect API 密钥**（推荐，比 Apple ID + app-specific password 更稳）：
   - App Store Connect → Users and Access → Integrations → Add → 选 Developer 权限；
   - 记下 `APPLE_API_ISSUER`（Issuer ID）与 `APPLE_API_KEY`（Key ID）；
   - 下载私钥 `.p8`（**只显示一次**，刷新后不可再取）。
6. 导出签名证书供 CI 使用：
   - 钥匙串 → My Certificates → 右键私钥 → Export → 存为 `.p12`，设置导出密码；
   - `openssl base64 -A -in certificate.p12 -out certificate-base64.txt`。

### 2.2 本地签名（验证用）

在 Mac 上把证书装进钥匙串后，两种写法等价：

- `tauri.conf.json` → `bundle.macOS.signingIdentity: "Developer ID Application: YOUR NAME (TEAMID)"`
- 或环境变量 `APPLE_SIGNING_IDENTITY`（CI 用这个，避免把身份写进仓库）

### 2.3 CI 签名（GitHub Actions）

需要的 Repository Secrets：

| Secret | 内容 |
|---|---|
| `APPLE_CERTIFICATE` | base64 编码的 `.p12`（即 `certificate-base64.txt` 内容） |
| `APPLE_CERTIFICATE_PASSWORD` | 导出 `.p12` 时设的密码 |
| `KEYCHAIN_PASSWORD` | CI 临时钥匙串密码（自定即可） |
| `APPLE_API_ISSUER` | App Store Connect API 的 Issuer ID |
| `APPLE_API_KEY` | App Store Connect API 的 Key ID |
| `APPLE_API_KEY_PATH` | 私钥 `.p8` 在 runner 上的路径（由 workflow 写入） |

在 `desktop` job 的**两个 macOS 腿**加导入步骤（官方 tauri-action 模板），核心是：

```
echo $APPLE_CERTIFICATE | base64 --decode > certificate.p12
security create-keychain -p "$KEYCHAIN_PASSWORD" build.keychain
security default-keychain -s build.keychain
security unlock-keychain -p "$KEYCHAIN_PASSWORD" build.keychain
security set-keychain-settings -t 3600 -u build.keychain
security import certificate.p12 -k build.keychain -P "$APPLE_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
security set-key-partition-list -S apple-tool:,apple:,codesign: -s -k "$KEYCHAIN_PASSWORD" build.keychain
```

`tauri-action` 的 env 增加：

```
APPLE_CERTIFICATE: ${{ secrets.APPLE_CERTIFICATE }}
APPLE_CERTIFICATE_PASSWORD: ${{ secrets.APPLE_CERTIFICATE_PASSWORD }}
APPLE_SIGNING_IDENTITY: <从 security find-identity 解析出的 CERT_ID>
APPLE_API_ISSUER: ${{ secrets.APPLE_API_ISSUER }}
APPLE_API_KEY: ${{ secrets.APPLE_API_KEY }}
APPLE_API_KEY_PATH: ${{ secrets.APPLE_API_KEY_PATH }}
```

> 注意：x86_64 腿是**交叉编译**，但 codesign / notarization 在 macOS runner 上对任何切片都有效；
> 两个 dmg 分别公证。若首次公证失败需要跳过 stapling，给 `tauri build` 加 `--skip-stapling` 再跑一次。

### 2.4 tauri.conf.json 变更

当前 `bundle.macOS` 只有 `minimumSystemVersion`。签名后增加：

```json
"macOS": {
  "minimumSystemVersion": "10.15",
  "hardenedRuntime": true,
  "signingIdentity": "Developer ID Application: YOUR NAME (TEAMID)"
}
```

- `hardenedRuntime`: 公证要求开启（Tauri 默认为 true，显式写出更清楚）。
- 一般不需要额外 entitlements；若运行时用到 JIT / 特殊权限，再用 `bundle.macOS.entitlements` 指向 ` entitlements.plist`。
- CI 里建议**不写死** `signingIdentity`，改用 `APPLE_SIGNING_IDENTITY` 环境变量，便于换证书不改仓库。

### 2.5 验证

```bash
# 本地（Mac）
codesign --verify --deep --strict --verbose=2 repoprism-app.app
spctl -a -vv -t install repoprism-app_0.7.0_x64.dmg
xcrun stapler validate repoprism-app_0.7.0_x64.dmg       # 公证 stapler 回订
# 确认最低版本仍是 10.15（签名不应改变 minos）
bash scripts/check-macos-minos.sh <binary> 10.15
```

- 两个架构（x64 / aarch64）的 dmg 都要验证。
- 在**另一台未装过本应用**的 Mac 上双击 dmg，确认无「无法验证开发者」；Apple Silicon 机器上额外确认无 Gatekeeper 拦截。

## 3. Windows 方案：OV 证书 + Azure Key Vault（推荐）

### 3.1 证书类型选择（重要：2024 年后的现实）

- **EV 证书不再带来 SmartScreen 即时信任**：Microsoft 在 2024 年移除了 EV 证书在 SmartScreen 的特权，EV 与 OV 一样需要积累信誉。因此**不必为了「立即无警告」而买更贵的 EV**。
- EV 通常需要 USB token / HSM，纯云端 CI 难以接入（除非用支持云签名的 CA）。
- **推荐 OV 代码签名证书**：便宜、个人可购、可导出 pfx 或放 Azure Key Vault。
- 无论 OV/EV：新证书签名的文件初期仍可能弹 SmartScreen，需积累下载量，或提交 [Microsoft Defender 文件提交门户](https://www.microsoft.com/en-us/wdsi/filesubmission/) 申请人工审核。

### 3.2 方案 A：pfx 文件 + certutil（简单，适合 OV）

前置：把 `.cer` 与私钥合成 `.pfx`（`openssl pkcs12 -export -in cert.cer -inkey private.key -out certificate.pfx`），记住密码。

需要的 Repository Secrets：

| Secret | 内容 |
|---|---|
| `WINDOWS_CERTIFICATE` | `certutil -encode certificate.pfx base64cert.txt` 的结果 |
| `WINDOWS_CERTIFICATE_PASSWORD` | pfx 导出密码 |

在 `desktop` job 的 Windows 腿、`tauri-action` 之前加导入步骤（PowerShell）：

```
New-Item -ItemType Directory -Path certificate
Set-Content -Path certificate/tempCert.txt -Value $env:WINDOWS_CERTIFICATE
certutil -decode certificate/tempCert.txt certificate/certificate.pfx
Remove-Item -Path certificate/tempCert.txt
Import-PfxCertificate -FilePath certificate/certificate.pfx `
  -CertStoreLocation Cert:\CurrentUser\My `
  -Password (ConvertTo-SecureString -String $env:WINDOWS_CERTIFICATE_PASSWORD -Force -AsPlainText)
```

### 3.3 方案 B：Azure Key Vault + relic（推荐，云 HSM，无需分发 pfx）

适合不想把私钥落到 runner 的情况：

1.  Azure 创建 Key Vault → Certificates → Generate/Import，记下证书名与 vault 名。
2.  安装 [relic](https://github.com/sassoftware/relic)（`go install github.com/sassoftware/relic/v8@latest`），在 `src-tauri/relic.conf` 配置：

```
tokens:
  azure:
    type: azure
keys:
  azure:
    token: azure
    id: https://<KEY_VAULT_NAME>.vault.azure.net/certificates/<CERT_NAME>
```

3.  Microsoft Entra ID 创建 App registration，得到 `AZURE_CLIENT_ID` / `AZURE_TENANT_ID`，在 Certificates & secrets 建 client secret 作为 `AZURE_CLIENT_SECRET`。
4.  Key Vault → Access control (IAM) 给该应用分配 **Key Vault Certificate User** 与 **Key Vault Crypto User**。

### 3.4 tauri.conf.json 变更

方案 A（证书已导入 runner 的 Cert store）：

```json
"windows": {
  "certificateThumbprint": "A1B1A2B2...（证书指纹）",
  "digestAlgorithm": "sha256",
  "timestampUrl": "http://timestamp.comodoca.com"
}
```

方案 B（云签名，用 `signCommand` 覆盖）：

```json
"windows": {
  "signCommand": "relic sign --file %1 --key azure --config relic.conf"
}
```

- `certificateThumbprint` 从证书 Details 页的 Thumbprint 获取（去掉空格）。
- `timestampUrl` 用 CA 提供的时间戳服务；时间戳让签名在证书过期后仍有效，务必配置。
- 两个 Windows 安装包（`.exe` / `.msi`）都会经过签名。

### 3.5 验证

```
signtool verify /pa /v repoprism-app_0.7.0_x64-setup.exe
```

- 在干净 Windows（未装过本应用）双击 exe，确认无 SmartScreen「已保护你的电脑」；若仍出现，提交微软人工审核。
- 确认数字签名属性里 Timestamp 存在。

## 4. CI 改造清单（汇总）

| 改动点 | 文件 | 说明 |
|---|---|---|
| 新增 secrets | GitHub 仓库设置 | macOS 6 个 + Windows 2 个（方案 A）或 Azure 3 个（方案 B） |
| 证书导入步骤 | `.github/workflows/release.yml` `desktop` job | 仅对应平台腿执行，`if` 守卫 |
| tauri-action env | 同上 | 注入签名身份与公证 API 变量 |
| tauri.conf 配置 | `src-tauri/tauri.conf.json` | `bundle.macOS` / `bundle.windows` 签名键 |
| 验证步骤 | release workflow / 本地 | codesign/spctl/stapler、signtool、minos 复核 |
| 文档 | `README.md` / `docs/RELEASE.md` | 去掉「不做代码签名」声明，改为「已签名/公证」 |

**安全约束**：secrets 只通过 env 注入，绝不写进仓库；`.p12` / `.pfx` / `.p8` / `relic.conf` 加入 `.gitignore`。
现有只读守卫（`scripts/read-only-guard.sh`）扫描 core 的 Git 调用，与签名改动无关，不受影响。

## 5. 零成本过渡措施（证书到位前可做）

1. **macOS ad-hoc 签名**：`bundle.macOS.signingIdentity: "-"`。能让 Apple Silicon 上「从互联网下载」的应用带上签名结构，但**不会**消除「无法验证开发者」，用户仍需右键打开。作为过渡聊胜于无。
2. **Windows 提交微软人工审核**：把未签名或自签名的安装包提交到 Microsoft Defender 文件提交门户，审核通过后对该文件免除 SmartScreen 警告（对新版本需重新提交）。
3. **分发说明**：在 README 与 release body 里明确写「未签名，如何手动放行」，降低用户困惑（当前已有类似说明，可补全截图步骤）。
4. **避免 Smart App Control 阻断**：在文档里提示 Windows 11 用户若启用 Smart App Control，需临时关闭或换设备。

## 6. 分阶段落地路线图

| 阶段 | 动作 | 依赖 | 产出 |
|---|---|---|---|
| P0（现在可做，零成本） | 补全安装放行文档；macOS ad-hoc 签名；Windows 提交微软审核 | 无 | 警告说明清晰，部分场景可打开 |
| P1a（macOS 正式签名） | 购买 Apple Developer → 创建 Developer ID → 配置 secrets → 改 workflow + tauri.conf → 两腿签名公证 | $99 + 一台 Mac + 本人操作 | macOS 无「无法验证开发者」 |
| P1b（Windows 正式签名） | 购买 OV 证书 → 选方案 A/B → 配置 secrets + tauri.conf → CI 签名 | 证书费用 + Azure（若选 B） | exe/msi 带有效数字签名 |
| P2（收尾） | draft 转正式发布；提交微软人工审核；验证干净机器；更新 README/RELEASE.md | P1 完成 | 全平台无警告的正式 0.7.0（或后续版本） |

> 建议顺序：先 P1a 再 P1b —— macOS 的公证验证链更明确，且 impact 最大的 Apple Silicon 用户优先覆盖。

## 7. 阻塞点（需本人提供，AI 无法代做）

- Apple Developer Program 账号（Account Holder 权限）与已创建的 Developer ID Application 证书。
- 从钥匙串导出的 `.p12`（base64）、导出密码、App Store Connect API 的 Issuer/Key ID 与 `.p8` 私钥。
- Windows 代码签名证书（含私钥）、pfx 密码或 Azure Key Vault + Entra 应用凭据。
- 一台可用于生成 CSR / 导出证书的 Mac（Apple 条款要求签名在某台 Apple 设备上完成）。

## 8. 验收清单

- [ ] 两个 macOS dmg 均 `codesign --verify` 通过、`spctl` 通过、`stapler validate` 通过。
- [ ] 两个 macOS dmg 的 minos 仍 ≤ 10.15，前端 bundle 仍是 safari13 语法（回归 `check-versions.mjs`）。
- [ ] 在干净 Mac（Intel 10.15 与 Apple Silicon 各一）双击安装，无「无法验证开发者」。
- [ ] Windows exe/msi `signtool verify /pa` 通过且带时间戳。
- [ ] 在干净 Windows 双击 exe，无 SmartScreen 阻断。
- [ ] CI 7/7 全绿、release 13/13 全绿，README/RELEASE.md 去掉「未签名」声明。
