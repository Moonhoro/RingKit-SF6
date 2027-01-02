// Browser component tests of the production React bundle. Desktop IPC is replaced by an isolated fixture.
const { chromium } = require('playwright');
const fs = require('node:fs');
const path = require('node:path');
const assert = require('node:assert/strict');
(async () => {
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1120, height: 770 } });
    const errors = [];
    page.on('pageerror', (e) => errors.push(e.message));
    await page.route('http://localhost/**', (route) => {
      const url = new URL(route.request().url());
      const p = path.resolve('dist', '.' + (url.pathname === '/' ? '/index.html' : url.pathname));
      if (p.startsWith(path.resolve('dist') + path.sep) && fs.existsSync(p))
        return route.fulfill({
          path: p,
          headers: {
            'content-security-policy': JSON.parse(fs.readFileSync('src-tauri/tauri.conf.json', 'utf8'))
              .app.security.csp,
          },
        });
      return route.abort();
    });
    const appVersion = require('../package.json').version;
    const updateVersion = appVersion.replace(/(\d+)(?:-rc\.\d+)?$/, (_, n) => Number(n) + 1);
    await page.addInitScript(({ appVersion, updateVersion }) => {
      const scenario = sessionStorage.getItem('engineTest');
      let callbacks = [],
        listeners = [];
      const onProgress = (e) => listeners.forEach((f) => f(e));
      let destination = 'F:\\RingKit.data\\downloads';
      const removed = [];
      let profile = null;
      if (scenario === 'account')
        Object.defineProperty(navigator, 'clipboard', {
          value: {
            readText: async () => {
              window.pastes = (window.pastes || 0) + 1;
              return 'mock-clipboard-for-test-only';
            },
          },
        });
      if (scenario === 'account' || scenario === 'delete' || scenario === 'restore')
        localStorage.removeItem('ringkit.downloads.v1');
      let mods = [],
        ready = false;
      if (scenario === 'showcase') {
        ready = true;
        mods = [
          'Jade Circuit',
          'Night Shift',
          'Coral Bloom',
          'Coastal Blue',
          'Neon Guard',
          'Rally Sport',
          'Scarlet Wave',
          'Moonrise',
          'After Hours',
          'Night Market',
          'Desert Wind',
          'King of the Ring',
        ].map((name, i) => ({
          id: String(500 + i),
          name,
          group:
            (i < 6 ? '春丽' : ['嘉米', '蛛俐', '不知火舞', '隆', '特瑞', '肯'][i - 6]) +
            '  /  服装 0' +
            (i < 3 ? 1 : 2),
          priority: i + 1,
          author: 'RingKit Studio',
          on: [0, 4, 6].includes(i),
          nexus: 0,
          version: '1.' + i,
          size: 12096000 + i * 352190,
          files: ['body.mesh.1'],
        }));
      }
      if (scenario === 'studio') {
        ready = true;
        mods = ['春丽 · 夏装', '春丽 · 银发'].map((name, i) => ({
          id: String(i + 1),
          priority: i + 1,
          name,
          cover: i
            ? 'data:image/svg+xml,' +
              encodeURIComponent(
                '<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><circle cx="50" cy="50" r="35" fill="silver"/></svg>',
              )
            : '',
          group: '春丽  /  服装 01',
          author: 'Example',
          on: false,
          version: '1.0',
          nexus: 0,
          size: 850000,
          files: ['natives\\stm\\esf001\\001\\body.mesh.1', 'natives\\stm\\esf001\\001\\hair.tex.1'],
          requires: i ? ['春丽 · 夏装'] : [],
        }));
      }
      if (scenario === 'delete' || scenario === 'restore') {
        ready = true;
        mods = [
          {
            name: '不知火舞 · 选人界面服装',
            author: 'Example',
            on: true,
            id: 'test-one',
            version: '2',
            priority: 1,
            group: '不知火舞  /  服装 01',
            size: 22852080,
            nexus: 0,
            files: ['body.mesh.123'],
          },
        ];
      }
      if (scenario === 'upgrade') {
        ready = true;
        mods = [1, 2].map((n) => ({
          id: String(n),
          priority: n,
          name: '春丽 · 套装 ' + n,
          group: '春丽  /  服装 0' + n,
          on: true,
          author: 'test',
          nexus: n,
          version: '1.0',
          origin: 'old' + n + '.zip',
          size: 100,
          files: ['body' + n],
        }));
        window.waitingFiles = {};
        window.swapped = [];
      }
      window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
      window.__TAURI_INTERNALS__ = {
        transformCallback: (f) => callbacks.push(f) - 1,
        metadata: { currentWebview: { label: 'main' }, currentWindow: { label: 'main' } },
        invoke: async (cmd, p) => {
          if (cmd === 'plugin:event|listen' && p.event === 'ringkit-progress')
            listeners.push(callbacks[p.handler]);
          if (cmd.startsWith('plugin:')) return 1;
          if (cmd !== 'run') throw Error(cmd);
          const { op, args } = p;
          if (scenario === 'restore' && op === 'pure') {
            window.restores = (window.restores || 0) + 1;
            const disabled = mods.filter((m) => m.on).length;
            if (disabled) window.historyPlan = mods.filter((m) => m.on).map((m) => ({ id: m.id }));
            mods.forEach((m) => (m.on = false));
            const loader = ready;
            ready = false;
            return { disabled, loader, external: window.foreign ? ['dinput8.dll'] : [] };
          }
          if (scenario === 'restore' && op === 'modded') {
            if (window.failSwitch) throw Error('上次配置中的模组已移除，请先到回收站还原。');
            window.switches = (window.switches || 0) + 1;
            for (const m of mods) m.on = window.historyPlan.some((x) => x.id === m.id);
            ready = true;
            return window.historyPlan.length;
          }
          if (scenario === 'restore' && op === 'snapshots')
            return {
              history: window.historyPlan ? [{ time: Date.now(), plan: window.historyPlan }] : [],
              removed: [],
            };
          if (op === 'account') return profile;
          if (scenario === 'sso') {
            if (op === 'appCheck') return updateVersion;
            if (op === 'appInstall') {
              window.updateVersion = args.version;
              return null;
            }
            if (op === 'sso')
              return new Promise(
                (resolve) =>
                  (window.approve = () => {
                    ready = true;
                    profile = {
                      id: '42',
                      name: 'TestPlayer',
                      premium: false,
                      adult: false,
                      allowed: true,
                      blur: true,
                    };
                    resolve(profile);
                  }),
              );
            if (op === 'token' || op === 'nexusLogin') throw Error('No personal credentials in release');
          }
          if (scenario === 'account') {
            if (op === 'nexusLogin') {
              window.opened = true;
              return null;
            }
            if (op === 'token') {
              if (args.key !== 'mock-clipboard-for-test-only') throw Error('模拟无效密钥');
              ready = true;
              return (profile = {
                id: '555',
                name: 'StreetPlayer',
                premium: true,
                adult: false,
                blur: false,
                allowed: true,
              });
            }
            if (op === 'disconnect') {
              profile = null;
              ready = false;
              return null;
            }
            if (op === 'adult') {
              return (profile = { ...profile, adult: args.enabled });
            }
            if (op === 'files') return [{ name: 'mai-2417.zip', id: 12938, kind: 'MAIN' }];
            if (op === 'download') {
              window.sent = args;
              if (window.forcePortal) throw Error('N 网要求网页确认，请选择网页下载。');
              return { ids: ['mai'], errors: [] };
            }
            if (op === 'toggle') {
              window.installed = args.id;
              return null;
            }
          }
          if (scenario === 'mai' || scenario === 'account') {
            if (op === 'search')
              return [
                {
                  modId: 2417,
                  name: 'Mai - Select Screen Outfit',
                  version: '1',
                  author: 'Example',
                  summary: 'More Mai',
                  downloads: 1000,
                },
              ];
            if (op === 'details')
              return {
                needs: [],
                images: [],
                files: [
                  { fileId: 7331, name: 'Old version', uri: 'old.zip', category: 'OLD_VERSION' },
                  {
                    fileId: 12936,
                    sqid: 'mc9wEIA7Z',
                    size: 11142,
                    uri: '59/1b/f5/591bf57b-3185-4aa2-a91e-2a4c7173589a',
                    name: 'Mai - Select Screen Outfit Over C1 Barefoot',
                    category: 'MAIN',
                    version: '2',
                  },
                  {
                    fileId: 12938,
                    sqid: 'MdICabzQG',
                    size: 9770,
                    uri: 'f1/be/63/f1be63d3-cc0c-41b1-9ca3-57e7a55575a6',
                    name: 'Mai - Select Screen suit Over C1',
                    category: 'MAIN',
                    version: '2',
                  },
                  {
                    fileId: 12940,
                    sqid: 'sb7TqQSwY',
                    size: 9770,
                    uri: '88/33/39/883339d4-d293-48c5-9d6e-5dfa63deadda',
                    name: 'Mai - Select Screen Outfit Over C2',
                    category: 'MAIN',
                    version: '2',
                  },
                ],
              };
            if (op === 'portal') {
              window.chosenFile = args;
              window.downloadCount = (window.downloadCount || 0) + 1;
              return {
                ids: [],
                saved: 'Mai 2417 2 2026-08-04T13-46Z MdICabzQG.zip',
                errors: ['无法读取 ZIP 文件'],
              };
            }
            if (op === 'installSaved') {
              window.retryArgs = args;
              return { ids: ['mai'], errors: [] };
            }
          }
          if (scenario === 'upgrade') {
            if (op === 'updates')
              return [1, 2].map((n) => ({ modId: n, version: '3', name: 'test' + n }));
            if (op === 'details')
              return {
                files: [
                  {
                    uri: 'old' + args.nexus + '.zip',
                    category: 'ARCHIVED',
                    groupId: 123,
                    version: '1.0',
                    fileId: 10,
                  },
                  {
                    uri: 'updated' + args.nexus + '.zip',
                    category: 'MAIN',
                    groupId: 123,
                    version: '2.0',
                    fileId: args.nexus + 15,
                    changelogText: args.nexus === 1 ? [] : ['调整袖口', '修复贴图', null],
                  },
                  { uri: 'unrelated.zip', category: 'MAIN', groupId: 125, version: '3.0', fileId: 100 },
                ],
                images: [],
                needs: [],
              };
            if (op === 'download')
              return new Promise((resolve) => {
                window.waitingFiles[args.name] = () =>
                  resolve({ ids: ['new' + args.nexus], errors: [] });
              });
            if (op === 'upgrade') {
              window.swapped.push(args);
              return null;
            }
          }
          if (op === 'inbox' || op === 'rate') return null;
          if (op === 'audit') return { total: 2, issues: [], count: 0, changed: false, opaque: 0 };
          if (op === 'archives')
            return [
              {
                name: 'Mai - Select Screen suit Over C1 2417 2 2026-08-04T14-13Z MdICabzQG.rar',
                nexus: 2417,
                size: 10005261,
                modified: '54321',
              },
            ];
          if (op === 'deleteArchive') {
            window.erased = args.item.name;
            return [];
          }
          if (op === 'trash') {
            const entry = mods.find((m) => m.id === args.id);
            if (entry.on && !args.deactivate) throw Error('请先关闭');
            mods = mods.filter((m) => m !== entry);
            removed.push({ ...entry, on: false });
            return null;
          }
          if (op === 'snapshots') return { history: [], removed: structuredClone(removed) };
          if (op === 'restore') {
            mods.push(
              ...removed.splice(
                removed.findIndex((m) => m.id === args.id),
                1,
              ),
            );
            return null;
          }
          if (op === 'purge') {
            for (const id of args.ids)
              removed.splice(
                removed.findIndex((m) => m.id === id),
                1,
              );
            return null;
          }
          if (op === 'details') return { files: [], images: [], needs: [] };
          if (op === 'apply') {
            window.chosen = args.plan;
            for (const m of mods) {
              const p = args.plan.find((x) => x.id === m.id);
              m.on = !!p;
              m.pins = p?.pins || [];
            }
            return null;
          }
          if (op === 'outfitScene') return null;
          if (op === 'meshPreview') {
            window.modelRequest = args;
            if (args.items[0][0] === '2') throw Error('unsupported mesh');
            return (
              window.testShape ||
              'data:image/svg+xml,' +
                encodeURIComponent(
                  '<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><path fill="#b6cbd4" d="M72 28Q100 58 128 28L182 52 160 90 138 78V172H62V78L40 90 18 52Z"/></svg>',
                )
            );
          }
          if (op === 'recipe') {
            window.sources = args.sources;
            mods.push({ ...mods[0], id: '3', name: args.name, on: false, recipe: true });
            return '3';
          }
          if (op === 'state')
            return {
              game: 'F:\\SteamLibrary\\steamapps\\common\\Street Fighter 6',
              valid: true,
              folder: 'Downloads',
              destination,
              ready,
              owned: ready,
              integration: scenario === 'local' ? 'local' : scenario === 'sso' ? 'sso' : 'testing',
              version: appVersion,
              appUpdates: scenario === 'sso',
              lastMods: !ready && scenario === 'restore' ? window.historyPlan?.length : 0,
              token: ready,
              mods: structuredClone(mods),
            };
          if (['maintenance', 'discard', 'resume'].includes(op)) return null;
          if (op === 'pause') {
            if (window.rejectActive) window.rejectActive(Error('下载已暂停'));
            return null;
          }
          if (op === 'description')
            return '[b]Installation[/b]\nUse the mod manager.\nSF6.exe\n[img]https://example.com/cover.png[/img]';
          if (op === 'translation_config')
            return { deepl: scenario !== 'noKeys', azure: scenario !== 'noKeys' };
          if (op === 'translate') {
            (window.providers ??= []).push([args.provider, args.summary]);
            if (scenario) {
              if (args.provider === 'memory') throw Error('翻译额度已用完');
              if (scenario === 'cloud' && args.provider === 'deepl') return '夏日服装测试\n服装安装说明';
              throw Error('unconfigured service');
            }
            if (args.summary === 'New version') {
              if (args.provider === 'memory') throw Error('翻译额度已用完');
              if (args.provider === 'deepl') throw Error('翻译接口限流');
              if (args.provider === 'azure') throw Error('翻译连接失败');
              throw Error('Unexpected provider');
            }
            (window.translations ??= []).push(args.summary);
            const map = {
              'Cyborg 达尔西姆': '机械达尔西姆',
              'Midnight Bliss 隆': '午夜狂欢 隆',
              '阿鬼 TKA Force Outfit C1': '阿鬼 TKA 战斗服 C1',
              'Example summary': '示例简介',
              Installation: '安装说明',
              'Use the mod manager.': '使用模组管理器。',
            };

            return args.summary
              .split('\n')
              .map((t) => map[t] || t)
              .join('\n');
          }
          if (op === 'updates')
            return [
              {
                modId: 1,
                version: '1.10',
                downloads: 2200,
                name: '示例新版',
                summary: 'New version',
                author: 'Test',
              },
            ];
          if (op === 'edit') {
            Object.assign(mods[0], args);
            return null;
          }
          if (op === 'search')
            return [
              ...(scenario
                ? ['New summer clothing for Chun-Li C2', 'A guide to installing this costume.']
                : ['Cyborg Dhalsim', 'Midnight Bliss Ryu', 'AKI TKA Force Outfit C1', 'Outfit Pack']),
            ].map((name, i) => ({
              name,
              modId: i + 1,
              author: 'Test',
              version: '1',
              summary: 'Example summary',
              downloads: 25,
              thumbnailUrl: '',
              pictureUrl: '',
            }));
          if (op === 'background') {
            window.inBackground = args.active;
            return null;
          }
          if (op === 'cancel') {
            window.rejectActive?.(Error('已取消下载'));
            return null;
          }
          if (op === 'web') return null;
          if (op === 'destination') {
            destination = 'F:\\街霸资源\\下载';
            return null;
          }
          if (op === 'portal') {
            onProgress({
              payload: {
                task: args.task,
                phase: '下载中',
                name: 'Chun-Li-1-1-555.zip',
                done: 39 * 1024 * 1024,
                total: 64 * 1024 * 1024,
              },
            });
            await new Promise((resolve) => (window.finishDownload = resolve));
            onProgress({
              payload: {
                task: args.task,
                phase: '解压中',
                name: 'Chun-Li-1-1-555.zip',
                done: 0,
                total: 0,
              },
            });
            await new Promise((resolve) => (window.finishExtract = resolve));
            return { ids: ['1'], errors: [] };
          }
          if (op === 'watch') return { path: 'Downloads/skin-1-1-123.zip', size: 1200 };
          if (op === 'files') return [{ name: 'skin.zip', id: 33 }];
          if (op === 'download') {
            if (args.nexus === 4) {
              onProgress({
                payload: { task: args.task, phase: '下载中', name: 'small.zip', done: 10, total: 100 },
              });
              return new Promise((_, reject) => {
                window.rejectActive = reject;
              });
            }
            if (args.nexus === 1) throw Error('N 网要求网页确认，请选择网页下载。');
            if (args.nexus === 2) {
              return { ids: ['2', '3'], errors: [] };
            }
            throw Error('unexpected queued download');
          }
          if (op === 'pick' || op === 'import') {
            mods = [
              {
                name: '春丽测试',
                author: 'Example',
                id: '1',
                version: '1.9',
                nexus: 1,
                group: '春丽  /  服装 01',
                size: 820004,
                files: ['abc'],
                on: false,
              },
            ];
            return { ids: ['1'], errors: [] };
          }
          if (op === 'loader') {
            ready = args.install;
            return null;
          }
          if (op === 'toggle') {
            mods[0].on = !mods[0].on;
            return null;
          }
          throw Error(op);
        },
      };
    }, { appVersion, updateVersion });
    await page.goto('http://localhost/');
    page.setDefaultTimeout(5000);
    const click = async (name) => page.getByRole('button', { name, exact: true }).click();
    if (process.env.RINGKIT_SCREENSHOTS === '1') {
      fs.mkdirSync('docs/images', { recursive: true });
      for (const code of ['zh', 'en']) {
        await page.evaluate((code) => {
          sessionStorage.setItem('engineTest', 'showcase');
          localStorage.setItem('ringkit.interface', code);
        }, code);
        await page.reload();
        await page.getByText('Jade Circuit', { exact: true }).waitFor();
        await page.screenshot({ path: 'docs/images/library-' + code + '.png' });
        await click(code === 'zh' ? '衣柜' : 'Wardrobe');
        await page.getByRole('button', { name: code === 'zh' ? /春丽.*6/ : /Chun-Li.*6/ }).click();
        await page.getByText('Jade Circuit', { exact: true }).waitFor();
        await page.mouse.move(4, 4);
        await page.screenshot({ path: 'docs/images/wardrobe-' + code + '.png' });
      }
      assert.deepEqual(errors, []);
      return;
    }
    await page.locator('.card').first().waitFor();
    await page.getByText('机械达尔西姆').waitFor();
    await page.getByText('服装包').waitFor();
    await page.screenshot({ path: 'checks/home.png' });
    await page.reload();
    await page.getByText('机械达尔西姆').waitFor();
    assert.equal(await page.evaluate(() => window.translations?.length || 0), 0);
    await click('发现');
    await click('中文');
    await page.getByText('Cyborg Dhalsim').waitFor();
    await click('原文');
    await page.getByText('机械达尔西姆').waitFor();
    await click('春丽');
    await page.locator('.card').first().click();
    await page.getByRole('dialog').waitFor();
    await page.getByText('示例简介').waitFor();
    await click('查看完整说明');
    await page.getByText(/使用模组管理器/).waitFor();
    assert.match(await page.getByRole('dialog').innerText(), /SF6\.exe/);
    assert.equal(
      await page.evaluate(() => window.translations.some((t) => t.includes('SF6.exe'))),
      false,
    );
    await page.screenshot({ path: 'checks/chinese.png' });
    await click('查看原文');
    await page.getByRole('dialog').getByText('Cyborg Dhalsim').waitFor();
    await page.getByText('Example summary').waitFor();
    await click('翻译成中文');
    await page.getByText('示例简介').waitFor();
    await page.getByRole('dialog').getByText('收藏', { exact: true }).click();
    await click('取消');
    await click('收藏');
    await page.waitForFunction(() => document.querySelectorAll('.card').length === 1);

    await click('设置');
    await page.getByText('模组下载目录').waitFor();
    await page.getByRole('switch', { name: 'N 网自动翻译' }).click();
    await click('发现');
    await page.getByText('Cyborg Dhalsim').waitFor();
    await page.screenshot({ path: 'checks/language.png' });
    await click('原文');
    await click('设置');
    await page.locator('.option').filter({ hasText: '模组下载目录' }).getByText('更改').click();
    await page.getByText('F:\\街霸资源\\下载').waitFor();
    await click('我的模组');
    await click('导入模组');
    await click('立即启用');
    await click('配置并启用');
    await page.locator('[role=switch][aria-checked=true]').waitFor();
    await page.setViewportSize({ width: 840, height: 620 });
    await page.screenshot({ path: 'checks/active.png' });
    assert.equal(
      await page.evaluate(
        () => document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth,
      ),
      true,
    );
    await click('衣柜');
    await page.getByText('服装 01', { exact: true }).waitFor();
    await page.screenshot({ path: 'checks/wardrobe.png' });
    await page.getByTitle('编辑分类与来源').click();
    await page.getByLabel('原服装槽').fill('2');
    await click('保存');
    await page.getByText('服装 02', { exact: true }).waitFor();
    await click('更新');
    await click('可更新');
    await page.getByText('示例新版').waitFor();
    await page.getByRole('dialog').getByText('新版本', { exact: true }).waitFor({ timeout: 30000 });
    assert.deepEqual(
      await page.evaluate(() => window.providers.filter((a) => a[1] === 'New version').map((a) => a[0])),
      ['memory', 'deepl', 'azure'],
    );
    await page.screenshot({ path: 'checks/offline.png' });
    await click('取消');
    await click('设置');
    await page.getByRole('button', { name: /最近使用 Mozilla 离线/ }).click();
    await page.getByText('额度已用完', { exact: true }).waitFor();
    await page.getByText('请求受限', { exact: true }).waitFor();
    await page.getByText('连接失败', { exact: true }).waitFor();
    await page.screenshot({ path: 'checks/sources.png' });
    await click('仅离线');
    await click('更新');
    await click('可更新');
    await page.getByRole('dialog').getByText('新版本', { exact: true }).waitFor();
    await click('取消');
    await click('我的模组');
    await click('预设与排序');
    await page.getByPlaceholder('新预设名称').fill('训练');
    await click('保存当前');
    await page.getByText('训练', { exact: true }).waitFor();
    await click('我的模组');
    await page.getByRole('switch').click();
    await page.locator('[role=switch][aria-checked=false]').waitFor();
    await click('发现');
    await page.locator('.card').first().click();
    await click('选择文件安装');
    await page.locator('.fileChoice').filter({ hasText: 'skin.zip' }).click();
    const queue = async () => page.locator('nav button').filter({ hasText: '下载' }).click();
    await queue();
    await click('前往确认');
    await page.getByText('下载中 60%').waitFor();
    await click('一键恢复原版');
    await page.getByText('请先等待下载和安装结束，或取消任务').waitFor();
    await click('暂停');
    await page.getByText('已暂停 60%').waitFor();
    await click('继续');
    await page.getByText('下载中 60%').waitFor();
    await page.getByText('39.0 MB / 64.0 MB').waitFor();
    assert.equal(await page.locator('.taskBody small').innerText(), 'F:\\街霸资源\\下载');
    await click('发现');
    await page.locator('.miniTransfer').getByText('60%').waitFor();
    assert.equal(await page.locator('.blocking').count(), 0);
    assert.equal(await page.evaluate(() => window.inBackground), true);
    for (const i of [1, 2]) {
      await page.locator('.card').nth(i).click();
      await click('选择文件安装');
      await page.locator('.fileChoice').filter({ hasText: 'skin.zip' }).click();
    }
    await page.screenshot({ path: 'checks/background.png' });
    await queue();
    assert.equal(await page.locator('.queued').count(), 2);
    await page.screenshot({ path: 'checks/transfer.png' });
    await page.locator('.queued').last().getByTitle('取消下载').click();
    await page.getByText('已取消').waitFor();
    await page.evaluate(() => window.finishDownload());
    await page.getByText('解压中').waitFor();
    assert.equal(await page.locator('progress').getAttribute('value'), null);
    await page.evaluate(() => window.finishExtract());
    await page.getByText('已安装', { exact: true }).waitFor();
    await page.getByText('请选择要启用的版本').waitFor();
    await page.waitForFunction(() => window.inBackground === false);
    await click('我的模组');
    await page.locator('[role=switch][aria-checked=true]').waitFor();
    await click('发现');
    await page.locator('.card').last().click();
    await click('选择文件安装');
    await page.locator('.fileChoice').filter({ hasText: 'skin.zip' }).click();
    await page.locator('.miniTransfer').getByText('10%').waitFor();
    await page.locator('.miniTransfer').click();
    await click('暂停');
    await page.getByText('已暂停 10%').waitFor();
    await page.reload();
    await queue();
    await page.getByText('已暂停 10%').waitFor();
    await click('继续');
    await page.getByText('下载中 10%').waitFor();
    await page.locator('.queueRow.active').getByTitle('取消下载').click();
    await page.waitForFunction(() => window.inBackground === false);
    assert.equal(await page.locator('.queueRow.canceled').count(), 2);
    await click('清除已结束');
    await page.getByText('请选择要启用的版本').waitFor();
    async function scenario(name) {
      await page.evaluate((s) => {
        sessionStorage.setItem('engineTest', s);
        localStorage.removeItem('ringkit.zh.cache.v1');
        localStorage.removeItem('ringkit.offlineOnly');
        localStorage.removeItem('ringkit.translation.status');
      }, name);
      await page.reload();
    }
    await scenario('noKeys');
    await page.waitForFunction(
      () => document.querySelectorAll('.card b')[1]?.innerText.match(/[\u4e00-\u9fa5]/),
      null,
      { timeout: 30000 },
    );
    console.log('Offline: ', await page.locator('.card b').allTextContents());
    const name = await page.locator('.card b').first().innerText();
    assert.match(name, /春丽/);
    assert.match(name, /C2/);
    assert.doesNotMatch(name, /clothing/i);
    assert.deepEqual(await page.evaluate(() => window.providers.map((x) => x[0])), ['memory']);
    await page.evaluate(() => localStorage.removeItem('ringkit.zh.cache.v1'));
    await page.reload();
    await page.waitForFunction(
      () => document.querySelectorAll('.card b')[1]?.innerText.match(/[\u4e00-\u9fa5]/),
      null,
      { timeout: 30000 },
    );
    assert.equal(await page.evaluate(() => window.providers?.length || 0), 0);
    await scenario('cloud');
    await page.getByText('夏日服装测试').first().waitFor();
    assert.deepEqual(await page.evaluate(() => window.providers.map((x) => x[0])), ['memory', 'deepl']);
    if (process.env.RINGKIT_TEST_IMAGES) {
      await page.addInitScript(
        (src) => {
          window.testShape = src;
        },
        'data:image/png;base64,' +
          fs
            .readFileSync(path.join(process.env.RINGKIT_TEST_IMAGES, 'test-model.png'))
            .toString('base64'),
      );
    }
    await scenario('studio');
    await click('我的模组');
    await click('批量与冲突');
    await page.locator('.ingredient input').nth(1).check();
    await click('加入前置');
    await page.locator('.rule select').nth(1).selectOption('2');
    await page.screenshot({ path: 'checks/studio.png' });
    await page.getByText('应用选择 · 2').click();
    await page.waitForFunction(() => window.chosen?.[1]?.pins[0]?.endsWith('hair.tex.1'));
    await click('衣柜');
    await click('自由搭配');
    await page.setViewportSize({ width: 1120, height: 770 });
    await page.getByPlaceholder('搭配名称').fill('夏日银发');
    assert.equal(await page.locator('.rule').count(), 0);
    await page.getByLabel('发型', { exact: true }).selectOption('-');
    await page.getByLabel('发型', { exact: true }).selectOption('2');
    await page.locator('.fitShape').waitFor();
    assert.equal(await page.evaluate(() => window.modelRequest.items[0][0]), '1');
    await page.getByTitle('放大预览').click();
    await page.locator('dialog[open] .fitNext').click();
    await page.waitForFunction(() => window.modelRequest.angle === 1);
    await page.keyboard.press('Escape');
    await page.locator('dialog[open]').waitFor({ state: 'hidden' });
    // The native dialog closes before React removes its duplicate preview controls.
    await page.locator('.fitPreview dialog .fitStage').waitFor({ state: 'detached' });
    await page.locator('.fitPreview > .fitStage .fitPrev').click();
    await page.locator('.fitShape').waitFor();
    await page.screenshot({ path: 'checks/mix.png' });
    await click('看原图');
    await page.locator('.fitPhoto').waitFor();
    await click('看模型');
    await click('高级文件');
    assert.equal(await page.locator('.rule select').nth(1).inputValue(), '2');
    await page.locator('.rule select').first().selectOption('2');
    await page.waitForFunction(() => window.modelRequest.items[0][0] === '2');
    await page.locator('.fitPhoto').waitFor();
    await page.locator('.rule select').first().selectOption('-');
    await page.locator('.fitPhoto').waitFor();
    await page.locator('.rule select').nth(1).selectOption('-');
    assert.equal(await page.locator('.fitPreview').count(), 0);
    await page.locator('.rule select').nth(1).selectOption('2');
    await page.locator('.rule select').first().selectOption('1');
    await page.locator('.fitShape').waitFor();
    await page.setViewportSize({ width: 840, height: 620 });
    await click('按部件搭配');
    await page.screenshot({ path: 'checks/mix-small.png' });
    await page.setViewportSize({ width: 1120, height: 770 });
    await page.getByText('保存到衣柜 · 2').click();
    await page.getByText('已保存搭配').waitFor();
    assert.equal(
      await page.evaluate(
        () =>
          window.sources['1'][0].endsWith('body.mesh.1') &&
          window.sources['2'][0].endsWith('hair.tex.1'),
      ),
      true,
    );
    await click('取消');
    await click('我的模组');
    await click('预设与排序');
    await page.getByPlaceholder('新预设名称').fill('测试套装');
    await click('保存当前');
    await page.getByTitle('导出预设').last().waitFor();
    await page.screenshot({ path: 'checks/profiles.png' });
    await click('我的模组');
    await click('维护与恢复');
    await click('部署检查');
    await click('核对托管文件');
    await page.getByText('2 个文件 · 0 个异常').waitFor();
    await scenario('upgrade');
    await page.locator('nav button').filter({ hasText: '更新' }).click();
    await page.getByText('更新已启用 · 2').waitFor();
    assert.equal(await page.locator('.updateLog').count(), 1);
    await page.getByText('变更', { exact: true }).click();
    await page.getByText(/调整袖口/).waitFor();
    await page.screenshot({ path: 'checks/update-fixed.png' });
    await click('检查更新');
    await page.getByText('检查更新', { exact: true }).waitFor();
    await click('我的模组');
    await click('更新');
    await page.getByText('更新已启用 · 2').click();
    await page.getByLabel('每个直连任务限速').selectOption('512');
    await page.getByLabel('直连并发数').selectOption('2');
    await page.waitForFunction(() => Object.keys(window.waitingFiles).length === 2);
    await page.evaluate(() => {
      window.waitingFiles['updated2.zip']();
      window.waitingFiles['updated1.zip']();
    });
    await page.waitForFunction(() => window.swapped.length === 2);
    assert.deepEqual(await page.evaluate(() => window.swapped.map((x) => x.old + ':' + x.id).sort()), [
      '1:new1',
      '2:new2',
    ]);
    await page.evaluate(() =>
      localStorage.setItem(
        'ringkit.downloads.v1',
        JSON.stringify([
          {
            id: 88,
            op: 'portal',
            nexus: 2417,
            title: 'Mai - Select Screen Outfit',
            destination: 'Downloads',
            since: Date.now(),
            status: 'error',
            detail: '未识别为所选模组的压缩包，请改用外部浏览器下载。',
          },
        ]),
      ),
    );
    await scenario('mai');
    await page.setViewportSize({ width: 840, height: 620 });
    await page.locator('.card').first().click();
    await click('下载并安装');
    await page.locator('.fileChoice.preferred').waitFor();
    assert.equal(await page.locator('.fileChoice').count(), 3);
    assert.match(await page.locator('.fileChoice').first().innerText(), /suit Over C1/);
    await page.screenshot({ path: 'checks/mai.png' });
    await click('关闭');
    await queue();
    await click('重新选文件');
    await page.locator('.fileChoice.preferred').click();
    await page.getByText('安装失败', { exact: true }).waitFor();
    assert.deepEqual(
      await page.evaluate(() => [
        window.chosenFile.file,
        window.chosenFile.slug,
        window.chosenFile.nexus,
      ]),
      [12938, 'MdICabzQG', 2417],
    );
    await click('重试安装');
    await page.getByText('需要配置加载器', { exact: true }).waitFor();
    assert.equal(await page.evaluate(() => window.downloadCount), 1);
    assert.match(await page.evaluate(() => window.retryArgs.saved), /MdICabzQG/);
    await scenario('delete');
    await click('我的模组');
    await page.getByRole('switch', { checked: true }).waitFor();
    await page.screenshot({ path: 'checks/delete.png' });
    await click('删除');
    await click('取消');
    await click('衣柜');
    await click('删除模组');
    await page.screenshot({ path: 'checks/confirm-delete.png' });
    await click('停用并删除');
    await page.getByText('还没有服装', { exact: false }).waitFor();
    await click('我的模组');
    await click('回收站');
    await page.getByRole('button', { name: '还原', exact: true }).waitFor();
    await page.screenshot({ path: 'checks/bin.png' });
    await click('还原');
    await page.getByText('回收站为空').waitFor();
    await click('我的模组');
    await page.getByRole('switch', { checked: false }).waitFor();
    await click('删除');
    await click('移入回收站');
    await page.getByText('将模组拖到这里').waitFor();
    await click('回收站');
    await click('彻底删除');
    await click('取消');
    await click('清空回收站');
    await click('确认彻底删除');
    await page.getByText('回收站为空').waitFor();
    await queue();
    await click('管理安装包');
    await click('删除');
    await click('删除安装包');
    await page.getByText('当前下载目录没有可识别的 N 网安装包').waitFor();
    assert.match(await page.evaluate(() => window.erased), /MdICabzQG/);
    await scenario('account');
    await click('设置');
    await click('登录 N 网');
    await page.waitForFunction(() => window.opened);
    await page.screenshot({ path: 'checks/login.png' });
    const keyField = page.getByPlaceholder('粘贴个人 API Key');
    await keyField.fill('wrong');
    await click('验证并连接');
    await page.getByText('模拟无效密钥').waitFor();
    assert.equal(await page.evaluate(() => window.pastes), undefined);
    await keyField.fill('');
    await click('粘贴并连接');
    assert.equal(await page.evaluate(() => window.pastes), 1);
    await page.getByText('StreetPlayer').waitFor();
    const adult = page.getByRole('switch', { name: '显示成人内容' });
    const auto = page.getByRole('switch', { name: '自动下载并安装' });
    assert.equal(await adult.isChecked(), false);
    assert.equal(await auto.isChecked(), true);
    await adult.click();
    await page.getByRole('switch', { name: '显示成人内容', checked: true }).waitFor();
    await page.waitForTimeout(220);
    await page.screenshot({ path: 'checks/account.png' });
    assert.equal(
      await page.evaluate(
        () => document.querySelector('main').scrollWidth <= document.querySelector('main').clientWidth,
      ),
      true,
    );
    assert.equal(
      await page.evaluate(() => JSON.stringify(localStorage).includes('mock-clipboard-for-test-only')),
      false,
    );
    await click('发现');
    await page.locator('.card').first().click();
    await click('下载并安装');
    await page.waitForFunction(() => window.installed === 'mai');
    assert.deepEqual(
      await page.evaluate(() => [
        window.sent.file,
        window.sent.slug,
        window.sent.nexus,
        !!window.chosenFile,
      ]),
      [12938, 'MdICabzQG', 2417, false],
    );
    assert.equal(await page.evaluate(() => window.sent.reuse), true);
    assert.equal(await page.evaluate(() => window.sent.kib), 9770);
    await page.evaluate(() => (window.forcePortal = true));
    await page.locator('.card').first().click();
    await click('下载并安装');
    await page.waitForFunction(() => window.chosenFile?.file === 12938);
    assert.equal(await page.evaluate(() => window.downloadCount), 1);
    await click('设置');
    await auto.click();
    await click('发现');
    await page.locator('.card').first().click();
    await click('选择文件安装');
    await page.locator('.fileChoice.preferred').waitFor();
    await click('关闭');
    await click('设置');
    await click('断开连接');
    await page.getByRole('button', { name: '登录 N 网' }).waitFor();
    await scenario('restore');
    await click('我的模组');
    await page.getByRole('switch', { checked: true }).waitFor();
    for (const width of [840, 1001, 1120, 1131, 1280]) {
      await page.setViewportSize({ width, height: 700 });
      assert.ok(
        await page.evaluate(
          () =>
            document.querySelector('header').scrollWidth <= innerWidth &&
            document.querySelector('.play').getBoundingClientRect().right <= innerWidth,
        ),
        'header overflow at ' + width,
      );
    }
    await page.setViewportSize({ width: 840, height: 620 });
    await click('一键恢复原版');
    await page.getByText('已停用 1 个模组并移除加载器，已保存配置快照').waitFor();
    await page.getByRole('switch', { checked: false }).waitFor();
    await page.getByText('加载器未配置').waitFor();
    assert.equal(await page.evaluate(() => window.restores), 1);
    await page.getByRole('button', { name: '一键恢复模组' }).waitFor();
    await page.mouse.move(10, 10);
    await page.screenshot({ path: 'checks/restore.png' });
    await page.evaluate(() => (window.failSwitch = true));
    await click('一键恢复模组');
    await page.getByText(/上次配置中的模组已移除/).waitFor();
    await click('关闭');
    await page.getByRole('switch', { checked: false }).waitFor();
    await page.evaluate(() => (window.failSwitch = false));
    await click('一键恢复模组');
    await page.getByText('已恢复上次配置，共启用 1 个模组').waitFor();
    await page.getByRole('switch', { checked: true }).waitFor();
    await page.getByText('加载器已就绪').waitFor();
    assert.equal(await page.evaluate(() => window.switches), 1);
    await page.screenshot({ path: 'checks/modded.png' });
    await click('一键恢复原版');
    await page.getByRole('switch', { checked: false }).waitFor();
    await click('维护与恢复');
    await click('恢复配置');
    await click('确认应用');
    await click('我的模组');
    await page.getByRole('switch', { checked: true }).waitFor();
    await page.evaluate(() => (window.foreign = true));
    await click('一键恢复原版');
    await page.getByText('仍有外部组件').waitFor();
    await page.getByText(/检测到 dinput8.dll/).waitFor();
    await click('关闭');
    await scenario('local');
    await click('设置');
    assert.equal(await page.getByRole('button', { name: '登录 N 网' }).count(), 0);
    await click('发现');
    await page.getByText('打开 Nexus Mods').waitFor();
    await scenario('sso');
    await click('设置');
    await click('登录 N 网');
    await page.getByText('请在浏览器中确认授权').waitFor();
    assert.equal(await page.locator('input[type=password]').count(), 0);
    await page.evaluate(() => window.approve());
    await page.getByText('TestPlayer').waitFor();
    await click('更新至 ' + updateVersion);
    await click('安装更新');
    await page.waitForFunction((v) => window.updateVersion === v, updateVersion);
    await scenario('restore');
    await click('设置');
    await click('English');
    await page.getByText('Street Fighter 6 folder', { exact: true }).waitFor();
    await page.screenshot({ path: 'checks/en-settings.png' });
    await click('My mods');
    await page.getByText('Go vanilla').waitFor();
    await page.screenshot({ path: 'checks/en-library.png' });
    await click('Go vanilla');
    await page.getByRole('button', { name: 'Restore mods' }).waitFor();
    await click('Restore mods');
    await page.getByRole('switch', { checked: true }).waitFor();
    await page.reload();
    await click('Settings');
    await click('简体中文');
    await click('我的模组');
    assert.deepEqual(errors, []);
    console.log('React UI checks OK');
  } finally {
    await browser.close();
  }
})().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
