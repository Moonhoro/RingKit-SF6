# Security & privacy / 隐私与安全

Please use GitHub **Security → Report a vulnerability** when enabled. If unavailable, open a minimal issue asking for private contact. Do not post exploit details, API keys, credentials, logs with URLs, NXM links, personal directories, or game/mod archives. If a secret was disclosed, revoke it at its provider.

发现安全问题时请通过仓库的私密漏洞报告联系维护者。如入口不可用，只提交请求私下联系的简短 Issue。不要上传 RingKit.data、下载链接、密钥、账号截图或未经授权的资源。

- The portable library, receipts, translation preferences, snapshots and encrypted credentials live beside the executable or in that Windows user's WebView2 storage. Keep both private. Windows DPAPI protects stored account and translation credentials, not files from software running as the same Windows user.
- Only the personal testing build accepts a pasted personal Nexus key. Clipboard access is requested only on the explicit paste action. The registered channel exchanges an authorization request with Nexus SSO over TLS. Application keys and personal keys use separate files. Disconnecting removes that channel's local credential, not the browser session. Revoke at Nexus to invalidate a key.
- Online builds query Nexus for listings, images, file metadata, account verification and downloads. Automatic translation may send mod text to MyMemory and configured providers (DeepL or Microsoft). Select offline-only to translate locally. This does not disable Nexus network activity.
- Optional components and releases contact GitHub. Configured builds can check for updates once a day; disable in Settings. Installation requires confirmation and an Ed25519 signature. This is not Windows Authenticode signing. Never execute an update received from a comment, issue or private message.
- NXM registration is opt-in and affects the current Windows user across games. Only SF6 links are handled. Unregister before moving the executable.
- Use trusted archives only. RingKit does not execute installer scripts from mod packages. Native plugins and PAK content cannot be fully audited by this manager. Back up your data before upgrading and use mods offline.

Security fixes target the latest public release. No RingKit account server or analytics service is required.
