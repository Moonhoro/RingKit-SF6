# RingKit · Street Fighter 6

[English](README.en.md) · [使用手册](docs/guide.zh.md) · [开发与发布](docs/release.md) · [隐私与安全](SECURITY.md)

Windows 上的街霸 6 模组管理器。把服装拖进来，按角色和槽位穿搭。想玩原版时，一键撤下 RingKit 的部署；下次再把整套搭配切回来。

![衣柜示例，使用模拟数据](docs/images/wardrobe-zh.png)

## 第一次使用

1. 把程序放在游戏目录以外的可写文件夹，关闭旧版和游戏。升级时保留同目录的 `RingKit.data`，不要把资料库上传到 GitHub。
2. 打开 `RingKit.exe`，在「设置」核对游戏目录。需要英文时点 **English**。Windows x64 需要 WebView2；RAR 和 7Z 还需要 [7-Zip](https://www.7-zip.org/)。
3. 拖入 ZIP、RAR、7Z、PAK 或含 `natives` 的文件夹。检查前置与版本，再点「穿上」。首次启用散装资源时按提示配置 REFramework。只使用可信来源，建议离线测试。
4. 退出游戏后点「一键恢复原版」。同一个按钮会切换为「一键恢复模组」，按原优先级、槽位与文件覆盖规则恢复。只管理 RingKit 部署过的文件；其他工具的补丁请用原工具移除。

## 构建渠道

| 构建 | 使用范围 | Nexus Mods |
| --- | --- | --- |
| 本地版（默认） | 无需账号，管理本地文件 | 从官网自行下载后拖入 |
| 个人测试版 | 自用和平台审核，不公开分发 | 复用本机已保存的个人 Key，首次在官网复制后点「粘贴并连接」 |
| 注册版 | 获取官方应用标识并完成联调后发布 | 跳转系统浏览器授权，自动接收应用密钥 |

在线版提供搜索、可选中文翻译、版本检查、下载队列与断点续传。网站要求确认的文件仍须在官网确认。离线翻译不向翻译服务发送文本。

[批量选择和冲突处理](docs/guide.zh.md#先试这两个入口) · [下载管理](docs/guide.zh.md#下载暂停与恢复) · [排查与恢复](docs/guide.zh.md#游戏更新与撤销)

## 从源码运行

Windows x64 · Node.js 24 · Rust stable MSVC · Visual Studio C++ 生成工具 · WebView2。

```powershell
npm ci
npm run desktop
```

产物：`src-tauri/target/release/ringkit.exe`。默认构建不接受个人 API Key。

[更新记录](CHANGELOG.md) · [参与开发](CONTRIBUTING.md) · [构建与发布](docs/release.md)

[MIT](LICENSE) 适用于项目自有代码。离线模型、依赖和商标另见 [第三方说明](NOTICE.md)。项目独立开发，未获 Capcom 或 Nexus Mods 官方背书。
