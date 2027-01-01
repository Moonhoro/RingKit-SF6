# RingKit-SF6 发布手册

## 命名与版本

- 产品名 **RingKit**，仓库名 **RingKit-SF6**，内部包名 `ringkit`。保留应用标识 `cn.ringkit.sf6`、`RingKit.data` 和已保存的配置。
- 开源历史从 **0.1.0** 开始。修复递增补丁号，增加功能递增次版本号，兼容性有变化时在更新记录里写明迁移方法。构建渠道与版本号分开，不用功能名给程序编号。
- `npm run version:set -- X.Y.Z` 同步更新程序版本、锁文件和项目介绍标题。`npm run version:check` 检查一致性。候选版使用 `X.Y.Z-rc.N`；只有正式版本使用发布标签 `vX.Y.Z`。
- 公开程序固定为 `RingKit.exe`，签名为 `RingKit.exe.sig`。发布包用 `RingKit-vX.Y.Z-windows-x64.zip`，未注册的本地包另加 `-local` 后缀。个人版固定为 `RingKit-Personal.exe`，只用于自测或平台审核。

## 首次开源

1. **迁移自用版本**：如已关联 NXM，先在旧版解除关联，再退出旧版。把个人版放在原目录，启用后按需重新关联。不要公开分发个人测试包。
2. **推送源码**：在 GitHub 新建空仓库 RingKit-SF6。检查 `git ls-files` 和 `python scripts/pack-source.py --check`，只推送已审核的 main 分支。不要上传整个工作目录。启用分支保护、私密漏洞报告和受保护的 release 环境。发布源码不需要 Nexus 授权或签名密钥。
3. **申请 Nexus 应用标识**：参考 [官方使用规则](https://help.nexusmods.com/article/114-api-terms-of-use) 和 [SSO 示例](https://github.com/Nexus-Mods/sso-integration-demo)。将 [英文邮件](nexus-request.txt) 发到 support@nexusmods.com。附上仅供审核的测试包、源码和 [标志](images/ringkit.svg)。附件过大可换成对方认可的私密下载渠道。不要附个人密钥或数据目录。

## 本地构建和验收

具体测试命令见 [贡献指南](../CONTRIBUTING.md)。在干净的工作树执行 `python scripts/pack-source.py`，源码包输出到 `release/vX.Y.Z/`。不要把测试版复制到公开发布目录。

```powershell
npm ci
npm run build
cargo build --manifest-path src-tauri/Cargo.toml --release --locked
# 仅在自用或平台审核时启用下一条：
cargo build --manifest-path src-tauri/Cargo.toml --release --locked --features nexus-testing
```

两个命令复用同一个输出文件，按需单独执行。测试版使用旧版 nexus.key，注册版单独使用 nexus-sso.key。默认不启用个人 Key。注册后把官方标识设置为环境变量 RINGKIT_NEXUS_SLUG，重新构建（不带 nexus-testing）。不能用猜测的 slug 或其他工具的名称。

真实联调：在独立可写文件夹启动，确认浏览器显示 RingKit。测试拒绝、超时、授权成功、重启、断开和官网撤销；普通与 Premium 下载各测一次，验证官网确认没有被跳过。无正式标识时只验证本地版和模拟授权。确认上述步骤前不要打正式标签。

## 签名更新和 GitHub Actions

在安全的维护者电脑上运行一次 `node scripts/sign.mjs keygen`。它会写入用户目录的 .ringkit-signing，拒绝覆盖已有密钥。备份并限制该目录仅本人可读。不要把私钥放入仓库、对话或构建日志。

- 仓库变量 **RINGKIT_NEXUS_SLUG**：官方发放的公开标识。
- 仓库变量 **RINGKIT_UPDATE_PUBLIC_KEY**：public.txt 的 Base64 公钥。
- 受保护的 **release** 环境密钥 **RINGKIT_SIGNING_KEY**：private.pem 全文。限制环境仅允许可信版本标签并要求人工审批，保护标签创建权限。
- 仓库名由 Actions 从 github.repository 读取。自建或分叉项目切勿沿用他人的应用标识与签名。私钥丢失后必须通过可信渠道人工更新公钥。

工作流对 PR、main 和手动运行构建、测试。首次手动运行并核对 Windows 构建物。确认 package.json、package-lock.json、Cargo.toml、Cargo.lock 和 tauri.conf.json 版本一致。经维护者同意后才推送与版本一致的正式标签。标签任务要求应用标识和公钥，签名后只创建草稿。核对草稿附件与许可，干净 Windows 环境测试，确认升级备份可恢复，再由维护者手动公开。

更新仅面向配置了固定仓库和公钥的正式构建。签名绑定版本和 EXE 内容。使用受控测试仓库检查正常升级、篡改和降级拒绝；个人版不自动升级为公开版。此签名不代替 Windows 代码签名。

## 发布前清单

- 核对每项第三方许可和发行包内的 THIRD-PARTY.txt。仓库仅包含项目代码、合成界面样例、依赖锁文件、可再分发的模型与许可。禁止提交个人资料、测试版 EXE、游戏或模组文件。
- 在可写的非游戏目录测试第一次导入、切回原版、恢复模组、回收站和冲突保护。不要用正在运行的游戏目录做测试。
- 确认无个人 Key 入口，设置的版本和应用标识正确，用户可以拒绝或撤销授权。
- 检查发布说明是否诚实列出未兼容的游戏版本和外部工具限制。未通过真实 SSO、远程工作流或签名升级验证的包不要标为正式版。
