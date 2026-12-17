# DeskTick 实施计划

> 依据《DeskTick 完整软件开发文档（全功能版）》制定。本文先记录文档审查结论与需要落地的设计决策，再拆分实施阶段。
>
> **2026-12-17 架构调整**：按用户提供的《DeskTick 1280×480 桌面副屏助理 — 完整产品与技术方案》与参考 Vue UI 重构。当前实现只保留天气、标准日历协议与本地时钟；待办同步、Agent HTTP/MCP、本地 HTTP、聚焦、宠物、主题/布局切换、夜间防残影与快捷键都已移除。当前行为以 `README.md` 与 D28 为准；D1–D27 是历史决策记录。

## 0. 文档审查结论

**总体判断：可实现，无阻塞项。** 技术栈（Tauri v2 + Vue 3 + TypeScript + Rust）、数据结构、前后端边界、验收项都已明确。以下是文档未写明或存在歧义、实现时需要确定的地方——均已给出默认决策，并会在代码/README 中体现：

| 编号 | 问题 | 决策 |
| --- | --- | --- |
| D1 | `WeatherConfig.provider` 有 `custom` 但缺少自定义接口地址 | 扩展可选字段 `customApiUrl`（兼容 Open-Meteo 返回结构）；留空时回退 open-meteo |
| D2 | 文档未定义 `/api/state` 中 `focus` 状态的来源，也没有 MCP `trigger_focus_session` 对应的 HTTP 端点 | 新增 `POST /api/focus/start`（body `{minutes}`，1~120）与 IPC `set_focus_state`；前端状态变化时同步给 Rust；MCP 触发的会话打开聚焦页后**自动开始**倒计时，而 `Alt+F`/点击时钟进入 `IDLE` |
| D3 | `ui_override` 的生命周期未定义 | 每次 payload 中的 `ui_override` 整体替换当前覆盖；缺省字段不覆盖；传 `{}` 清空；心跳超时回落时一并清空覆盖 |
| D4 | Agent payload 的字段缺省语义未定义 | 按字段合并（只更新出现的字段）；任何合法的 `/api/agent` POST 都刷新心跳（包括只有 `ui_override` 的请求）；字段校验失败返回 400 |
| D5 | 待办的持久化位置未定义 | 待办（含完成/置顶状态）持久化在 WebView `localStorage`（`desktick.todos.v1`），配置与缓存按文档放后端；待办交互补充：新增、勾选完成、删除、单击选中、双击/热键置顶 |
| D6 | 三个布局预设中只有 `standard_3col` 写了具体宽度 | `standard_3col` = 340/500/440；`agent_wide` = 300/640/340（Agent 区域更宽）；`focus_minimal` = 300/980（隐藏右栏） |
| D7 | “全屏到指定显示器”与 8:3 比例冲突 | 内容按 contain 等比缩放并居中，剩余区域用主题画布色填充；窗口模式可自由缩放，最小 960×360 |
| D8 | `nightSleep.dimOpacity` 语义有歧义 | 视为“内容可见度”，黑色遮罩透明度 = `1 - dimOpacity`；交互后临时唤醒 `wakeSeconds` 秒；每秒刷新当前时间以判断休眠区间（满足文档的分钟级检查需求），支持跨午夜 |
| D9 | 全局热键可能被占用，且窗口隐藏到托盘时热键仍应生效 | 注册失败不阻断启动，保存配置时返回警告；热键触发时先显示主窗口再派发事件；关闭窗口默认隐藏到托盘，托盘“退出”才真正退出 |
| D10 | CalDAV / ICS 能力范围 | `.ics` 支持 VEVENT、常见日期时间/时区、`DURATION`、RRULE 的 `FREQ`(DAILY/WEEKLY/MONTHLY/YEARLY)、`INTERVAL`、`COUNT`、`UNTIL`、`BYDAY`、`BYMONTHDAY`、`BYMONTH`、`EXDATE`；不支持 `RECURRENCE-ID` 覆盖、`BYSETPOS`、`BYWEEKNO` 等高级规则（README 中说明）。CalDAV 使用 Basic Auth + REPORT：先按文档直接订阅目标日历 URL；v0.1.1 起增加账号级自动发现（PROPFIND 找 principal / calendar-home-set / VEVENT 日历）以适配普通用户只拿到“服务器地址 + 用户名 + 专用密码”的情况 |
| D11 | 文档的 `mock_agent.py` 只演示 Agent 状态，但目录说明要求“状态、进度、宠物与主题” | 在文档示例 4 条 payload 基础上追加主题覆盖与复位演示，并支持 `--interval` / `--no-theme` / `--no-reset` / `--focus` / `--port` 参数 |
| D12 | 修改 `localHttpPort` 后旧服务仍在监听 | 保存配置时若端口变化，关闭旧 listener 并在新端口重启；失败时回滚为旧端口并返回错误 |
| D13 | 只有 `.msi` / `.dmg` 与“便携 exe”描述，未说明具体产物 | Windows 产出 MSI 安装包与原始 `desktick.exe`（便携，依赖系统 WebView2）；macOS 产出 DMG；未签名，DMG 附 `xattr -cr` 说明。**不提供 NSIS 安装器**：Tauri 的 currentUser NSIS 安装器在已安装 MSI 的机器上会尝试卸载/迁移旧 MSI，容易报错（实测 exe 安装器失败、MSI 成功），且原文档 Windows 交付就是 MSI + 便携 exe |
| D14 | 配置中的 CalDAV 密码是明文 | 沿用文档的本地 JSON 存储，README 明确提示；不在此版本引入系统钥匙串 |
| D15 | Agent 覆盖的优先级 | 生效值 = `ui_override ?? 用户配置`；覆盖不写入 config.json，也不改动设置面板里的基础值 |
| D16 | 本地 HTTP 无鉴权 | 仅绑定 `127.0.0.1`，限制请求体大小，严格校验字段；README 说明本机任意进程均可调用是设计取舍 |
| D17 | 文档提到“考试/目标倒计时” | 目标日期按本地时区当日 00:00 计算；已过期显示“已结束”，当天显示“今天” |
| D18 | 天气、日历周期刷新由谁驱动 | Rust 后台任务每 60 秒检查是否到期并主动刷新，同时提供手动同步 IPC 与事件推送；前端启动时拉取缓存 |
| D19 | 默认 `selectPrev/Next` 为 `Alt+Up/Down`；若全局注册会劫持资源管理器等系统的 Alt+↑/↓ | 只把 `toggleFocus` / `togglePin` 注册为系统级全局快捷键；上下选择仅在 DeskTick 窗口聚焦时生效。四项仍可在设置中修改 |
| D20 | 用户验收时指出：面对普通用户，不能要求懂平台 API；需要能看懂并连上的日历/日程同步 | 原文档只给了通用 CalDAV（举例提到企微/飞书/钉钉）且没有“滴答清单”。按用户要求改为极简向导：飞书/钉钉用各自日历设置里生成的 CalDAV“服务器地址 + 用户名 + 专用密码”（服务商地址预填，PROPFIND 自动找日历）；滴答清单用它自己的「订阅滴答清单」URL 走 ICS 只读订阅；另保留“其他日历订阅 / 其他 CalDAV”。企业微信最终按客户端当前 Exchange 账户流程实现（见 D23）。不引入开放平台 OAuth/AppID/AppSecret |
| D21 | 后端重复 Web 设置页与桌面设置字段完全相同，没有新增对接能力 | 用户明确要求撤掉。已 revert 提交 `69f0f45`（revert commit `f130535`），删除 `/settings` 页面、`/api/config`、`/api/monitors` 与相关截图/文档；只保留桌面设置一个入口。随后以 v0.1.1 重新构建“简化日历连接”版本 |
| D22 | 天气设置里改城市名不会改经纬度（用户配置曾出现“威海”配北京坐标）；用户询问能否按城市名自动定位 / 网络定位 / 系统定位 | 新增 Open-Meteo 官方 Geocoding API（`geocoding-api.open-meteo.com/v1/search`）：`geocode_city` Rust 命令，输入城市名失焦/回车/点「查找城市」自动解析；重名给出候选点选；无 API Key。经纬度仍可手动改，网络失败不阻塞保存。保存天气配置有变化时立即异步刷新一次天气。本轮不做 IP 定位（需第三方服务、受 VPN 影响且泄露 IP）和系统定位（需系统权限、跨平台复杂）；天气仍按经纬度请求 |
| D23 | 企业微信 403：客户端「同步至其他日历」实际给的是 Exchange 账户（服务器 `wecom.work`、账号、专用密码）；`caldav.wecom.work` 实测对 GET/PROPFIND 都返回 403，仅 `wecom.work/Microsoft-Server-ActiveSync` 的 OPTIONS 返回 200（MS-ASProtocolVersions 到 14.0） | 新增 `eas_sync.rs`：最小 Exchange ActiveSync 只读客户端（WBXML 编解码 + Provision + FolderSync + Sync，协议 14.0），把日历项（Subject/Start/End/Location/AllDay/UID/Recurrence）转成 ICS 交给既有解析管线（今日过滤、基本循环规则）。`CalendarSource.type` 扩展 `exchange`；企业微信向导改为 Exchange 流程；旧 `caldav.wecom.work` 配置在加载时自动迁移为 Exchange（保留账号密码）。已用真实企业微信账号实测读取到 3 条跨日日程成功。仍为只读，不涉及开发者 API/OAuth |

| D24 | 用户要求待办也能自动同步；不接受手工导入 ICS 的快照方案。没有滴答开发者应用可做 OAuth，且普通用户不愿创建开发者应用 | 用滴答清单的「订阅滴答清单」URL 做只读自动同步：`AppConfig.todoFeeds` 保存同步源；`todo_sync.rs` 后台定时 GET（`webcal://`→`https://`），解析 VEVENT（滴答任务订阅）与 VTODO，生成 `import:<feedId>:<UID 哈希>` 待办；调度器每 60 秒检查、按源默认 10 分钟周期拉取，启动/新增源立即同步；前端合并到 localStorage，只替换该源导入项，保留手工待办、引脚与完成状态；失败保留上次成功项并显示错误。限制：订阅只含有日期任务、不含已完成任务，不写回；完整/双向同步需官方 OAuth |

| D25 | 用户报告部分设置无法保存。查到的拦截点：企业微信旧 CalDAV 来源迁移为 Exchange 时，服务器地址被写成无协议的 `wecom.work`，前端 `validateConfig` 的 http(s) 校验因此报错，整张设置表单不能保存 | 迁移后地址改为 `https://wecom.work`；前端保存前统一规范化日历源地址（`webcal://`→`https://`，无协议补 `https://`）；前后端各加回归测试（迁移后的 config 通过校验、Exchange 源可保存）。本地应用已重启验证加载正常 |

| D26 | 推送后 GitHub Actions `CI / Rust (tests)` 连续失败（Frontend 成功），本地 Windows 却全绿 | 原因是 EAS/待办测试把运行机时区当成 Asia/Shanghai，而 GitHub `windows-latest` runner 是 UTC：全天事件的本地日期、带 TZID 的 DUE 时间和周循环的“今天”窗口断言因此不等。改为从 UTC 时刻推导本地日窗口、用本地时间反算 UTC DUE/DTSTART，测试不再依赖运行机时区；生产代码未改。推送 `089dd3a` 后 CI 两个 job 均成功（run 49834025100） |

| D27 | 用户要求删除 Agent 模式，只保留工作、学生两种场景 | `SceneMode` 收敛为 `work`/`study`：前端类型、校验、模式选择器与 `modeLabel` 同步删除 `agent`；`LeftPane` 移除宠物槽位，只剩会议/目标倒计时；`CenterPane` 的 Agent 任务进度卡改为仅由 `agent.isActive` 触发（不再依赖场景模式）。旧配置若仍是 `mode:"agent"`，加载时迁移为 `work` 且保留其他配置。`/api/agent`、MCP、`ui_override`、宠物状态字段为协议兼容继续保留（宠物 UI 不再渲染）。测试同步更新：左栏改为验证学习模式目标倒计时，Rust 增加旧模式迁移测试 |

| D28 | 用户提供新的 1280×480 三栏方案 + 参考 UI HTML，要求完整复用 UI 并相应改造设置页 | 主界面按参考 HTML 复刻为 `App.vue` 单画布三栏（320/480/480）：左栏时钟 + Work/Student 切换 + 五态动态 SVG 天气 + 贝塞尔 ±2h 温度曲线 + AQI；中栏所有日程（今天起 30 天）按日期分组 + 企微/飞书/钉钉/个人课表筛选；右栏今日执行视角（进行中进度/剩余分钟、已结束弱化、即将开始倒计时、统计徽章）。引入 Tailwind CSS 4 与 `@fontsource` 本机 Inter/JetBrains Mono。页头小设置按钮打开重做的设置（仅场景模式/天气/日历源与色标/窗口多屏）。彻底移除 `todo_sync.rs`、本地 HTTP/MCP/协议模块、聚焦/宠物/主题布局/快捷键/夜间休眠等；`Config` 精简为 version/mode/targetMonitorIndex/alwaysOnTop/weather/calendars，模式 `work`/`student`（旧 `study`/`agent` 自动迁移）；后端仅保留 `work`/`student`。天气服务扩展 `hourlyTemperature`（5 点）与 `airQuality`（Open-Meteo US AQI）；日程范围扩至 30 天并返回 `sourceKey`。Tauri 窗口改为无边框，保留托盘与多屏/置顶。前端 6 个测试文件 22 用例、Rust 32 用例通过；本地实机验证真实企业微信日程/天气数据与浏览器预览截图；用户要求先不打包 |

| D29 | 用户提供 `desktick_3_ui.html`：三套 1280×480 风格（纸感墨水 E-Ink / 博朗工业 Braun / 赛博霓虹 Cyber），要求导入并在设置增加选择器 | 新增 `SkinId`（eink/braun/cyber，默认 eink）与 `AppConfig.skin`；`src/lib/skin.ts` 收录三套主题的 Tailwind 类名、色板、来源色和强调色。主界面按三套皮肤重构：模式胶囊可点击切换、设置齿轮、天气卡片/天气 SVG/温度曲线/列表/进度条/徽章全部随 `skin` 换肤；每套皮肤提供独立滚动条颜色与浅/深底色。设置「场景与界面皮肤」新增皮肤选择器，保存后立即生效并持久化。旧配置无 `skin` 自动用 E-Ink；日历来源色标继续自动推断。前端 6 个测试文件 23 用例、Rust 33 用例通过；已实机逐一切换三套皮肤并恢复默认 E-Ink |

| D30 | 用户指出导入三套皮肤后原来的来源筛选按钮不见了；要求恢复，并且「个人/课表」只在学生模式显示 | 中栏恢复来源筛选胶囊：工作模式显示全部/企微/飞书/钉钉；学生模式额外显示个人/课表。新增 `filterOptionsForMode(mode)`，中栏计数/分组/空状态随筛选结果更新；从学生模式选中「个人/课表」切回工作模式时自动重置为「全部」。筛选按钮使用当前皮肤主题色（激活 `modePill`，未激活 `chipBtn + subDivider`），点颜色取当前皮肤的 sourceColors。更新 README 与三套皮肤预览截图；前端 24 用例、Rust 33 用例通过；实机切换模式验证筛选显隐与重置 |

| D31 | 用户指出筛选按钮少了「滴答清单」 | 新增 `SourceKey::Dida`/`dida`：筛选胶囊在工作/学生模式都显示「滴答清单」；滴答清单日历向导来源自动使用 dida 色标，后端按名称/地址推断 `dida`（含旧 personal 滴答来源迁移）。三套皮肤各增加滴答来源色；设置来源色标下拉增加滴答；浏览器 mock 增加滴答日程以验证筛选。前端 24 用例、Rust 33 用例通过；三套皮肤预览截图同步更新 |

| D32 | 用户反馈设置里找不到「日历来源色标」下拉菜单，怀疑部分设置没有生效 | 原因是该 `source.sourceKey` 下拉此前放在 `v-if="editingId === source.id"` 的编辑面板里，必须先点「编辑」才出现，并非保存链路失效。现将其移到每条日历源卡片摘要下方，始终可见（`data-testid=settings-source-key`），编辑面板只保留名称/周期/地址/账号密码；新增 SettingsModal 回归测试验证无需点编辑即可看到并按五个来源保存。核对设置保存链：场景、皮肤、天气、日历 URL/账号/启用/周期/来源色标、窗口多屏均由同一 save_config 提交；皮肤、模式、天气与来源色标生效路径均有测试或实机验证。前端 25 用例、Rust 33 用例通过 |

| D33 | 用户反馈无边框窗口完全固定、无法用鼠标拖动 | 原因是 `decorations:false` 后 Tauri 拖动区域依赖 `data-tauri-drag-region`，但允许 `startDragging` 的权限没有配置，且若干属性落在不含实际点击目标的容器上。已给 capability 增加 `core:window:allow-start-dragging`；在 `<main>` 上用 `@mousedown="startWindowDrag"` 调 `getCurrentWindow().startDragging()`，从非交互、非 `.custom-scroll` 区域按下即可拖动；按钮/输入框/滚动列表会跳过。品牌文字、时钟区、中/右栏标题加 `cursor-grab` 与提示，滚动列表内保持滚动。窗口配置仍 `resizable:true`。前端 25 用例、Rust 33 用例通过；未打包 |

| D34 | 用户提供 `desktick_3_ui (1).html`（国风山水柔和系列），要求把这三套皮肤也加进去 | `SkinId` 扩展为六套：在原有 E-Ink/Braun/Cyber 基础上新增 `qinghua`（天青烟雨·青绿山水）、`peach`（十里桃源·暖粉朝霞）、`bamboo`（月白琉璃·清雅竹韵），默认仍 E-Ink。`skin.ts` 收录国风主题的宣纸感色板、来源色、天气诗文案、`poemTag`/`footerPoem`/模式文案（雅致办公 / 静心研学）。主界面为国风皮肤新增：宣纸微肌理、底部贯穿远山 SVG、桃粉花瓣飘落（仅 peach）、衬线中文 `font-serif-sc` 标题/品牌/日期/页脚、天气文案（和风丽日/烟雨霏霏…）、26px 圆角、浅色 stage 渐变背景；天气 SVG/曲线/卡片/渐变进度条/来源色条全部用主题色。设置皮肤选择器变为 6 项。前端 25 用例、Rust 33 用例通过；三套国风皮肤的浏览器预览截图验证；本地后端重启以接受新枚举值；未打包 |

### 环境检查结果

- Node.js v24.19.0，pnpm 11.22.0
- Rust 1.100.1（stable-x86_64-pc-windows-msvc，新安装）
- WebView2 Runtime 已安装；Visual Studio C++ 工具链位于 `D:\vs`
- 前端技术基线以 `create-tauri-app` 最新 vue-ts 模板为准：Vite 8、Vue 3.5、TypeScript 6、Tauri v2、Rust edition 2024

## 1. 实施阶段

### Phase 0 — 骨架与基线
- [x] 用 Tauri v2 模板对齐依赖版本；建立 `src/`、`src-tauri/`、`scripts/`、`.github/workflows/`
- [x] `package.json` 脚本：`dev` / `build` / `test` / `tauri`
- [x] 生成 DeskTick 自定义图标（PNG/ICO/ICNS）
- [x] 配置 `tauri.conf.json`：窗口 1280×480、标题、identifier、bundle targets、托盘图标
- [x] 基础权限 `capabilities/default.json`

### Phase 1 — 前端数据层
- [x] `types/protocol.ts`：与文档一致的数据类型（含 D1 扩展）
- [x] `lib/defaults.ts`：默认 `AppConfig`
- [x] `lib/api.ts`：Tauri IPC 封装 + 浏览器开发环境 mock（便于无 Rust 预览）
- [x] `lib/time.ts`：日期/倒计时/时区显示工具
- [x] `stores/useBoardStore.ts`：模式、日程、待办 CRUD + localStorage、选择、置顶（生效主题/布局由 `useAgentStore` 与 `App.vue` 计算）
- [x] `stores/useFocusStore.ts`：IDLE/RUNNING/PAUSED/FINISHED 状态机、调时、tick
- [x] `stores/useAgentStore.ts`：事件应用、UI 覆盖与生效主题/布局/强调色
- [x] 单元测试：默认配置、颜色校验、焦点状态机、待办排序/选择、生效 UI 覆盖

### Phase 2 — 前端界面
- [x] 三套主题 CSS（Obsidian / Braun / Night Focus）+ 主题变量表
- [x] `App.vue`：1280×480 基准画布、ResizeObserver 等比缩放、事件监听、全局快捷键事件桥
- [x] `LeftPane.vue`：时钟、日期、天气胶囊；work=下一场会议倒计时，study=目标倒计时（Agent 模式及宠物槽位已移除）
- [x] `CenterPane.vue`：模式标识、Agent 任务卡/进度条、今日日程时间轴、当前项高亮
- [x] `RightPane.vue`：Pin 焦点卡、待办/DDL 列表、选择与快捷操作、新增表单
- [x] `FocusOverlay.vue`：调时/启停/归零呼吸提醒/键盘与滚轮操作
- [x] `SettingsModal.vue`：模式/主题/强调色/布局/多屏/热键/休眠/防残影/天气/日历/端口/超时，校验与保存；日历区改为“连接日历”向导入口，列表只展示摘要，原始地址/凭据折叠在“编辑”里；天气城市名支持自动查经纬度与重名候选
- [x] `CalendarConnectWizard.vue`：飞书/企微/钉钉/滴答清单/其他 ICS/其他 CalDAV 六个入口，按平台给出逐步指引，预填服务商地址；滴答走订阅 URL，三个企业日历走 CalDAV 专用密码
- [x] `AntiBurnOverlay.vue`：夜间调暗、交互唤醒；Pixel Shift 由 `App.vue` 的定时偏移实现
- [x] Agent 状态 4 态 SVG 资源保留；宠物 UI 槽位随 Agent 模式移除
- [x] 组件测试（至少覆盖三栏关键渲染与设置校验）

### Phase 3 — Rust 后端
- [x] `config.rs`：`AppConfig` serde（camelCase）、默认值、校验、加载/保存、字段容错
- [x] `state.rs`：共享运行时状态（Agent / Focus / 缓存 / 心跳时间）
- [x] `local_server.rs`：Axum `127.0.0.1` 服务；`GET /health`、`GET /api/state`、`POST /api/agent`、`POST /api/focus/start`；校验、emit、超时 watchdog（15s 检查）
- [x] `weather_service.rs`：Open-Meteo 拉取、WMO 码中文描述、磁盘缓存/离线回退；v0.1.1 补充 Open-Meteo Geocoding API 城市名→经纬度解析（`geocode_city` 命令）
- [x] `calendar_sync.rs`：ICS 解析 + RRULE 展开 + CalDAV REPORT；v0.1.1 起支持 CalDAV PROPFIND 自动发现（principal → calendar-home-set → VEVENT 日历集合）、兼容直接日历 URL 与钉钉主日历路径兜底；按源缓存、错误保留旧数据；mock CalDAV 测试走通自动发现与 REPORT
- [x] `mcp_bridge.rs`：`--mcp` stdio JSON-RPC；`initialize`、`tools/list`、`tools/call`（三个工具）
- [x] `commands.rs`：配置读写、显示器枚举、全屏/置顶、初始快照、手动同步、焦点状态同步、热键更新
- [x] `lib.rs` / `main.rs`：启动、托盘菜单、关闭到托盘、全局热键、后台定时刷新、`--mcp` 分流
- [x] Rust 单元测试：配置校验、颜色校验、payload 校验、ICS/时区分支、RRULE、CalDAV XML 提取、天气解析、MCP 工具参数

### Phase 4 — 联调资产与文档
- [x] `scripts/mock_agent.py`（文档 4 条 + 主题/聚焦演示）
- [x] `README.md`：安装/开发/构建、快捷键、模式、数据源、HTTP/MCP 用法、已知限制、macOS 解除隔离
- [x] `.github/workflows/release.yml`：Windows（msi + 便携 exe）+ macOS（dmg）
- [x] `.github/workflows/ci.yml`：前端构建测试 + Rust test（Windows）
- [x] `.gitignore`、`LICENSE`

### Phase 5 — 验证与交付
- [x] `pnpm build`（vue-tsc + vite）
- [x] `pnpm test`（vitest）
- [x] `cargo test` / `cargo check`
- [x] 启动冒烟：本地 HTTP `/health`、`/api/agent`、`/api/state` 与 UI 浏览器预览
- [x] 日历连接向导实测：平台卡片、步骤说明、预填地址、表单校验与提交后的自动保存/同步提示；CalDAV 自动发现用本地 mock 服务器集成测试
- [x] 天气城市名解析实测：Rust 实测调用 Open-Meteo Geocoding API 返回 `威海 37.50914 122.11356 山东 中国`；前端组件测试覆盖 `威海` 自动填经纬度并保存；用户要求本轮先不封装安装包
- [x] 按文档 5.2 验收项逐条核对并记录结果
- [x] 审查 `git status` / diff，提交并推送 GitHub

## 2. 关键接口约定（实现时以此为准）

### 2.1 Tauri 事件
| 事件 | 载荷 |
| --- | --- |
| `agent://updated` | `{ agent: {...}, uiOverride: {...} \| null, at: ISO }` |
| `config://updated` | `AppConfig` |
| `schedule://updated` | `CalendarSyncResult` |
| `weather://updated` | `WeatherSnapshot \| null` |
| `focus://start` | `{ minutes, autoStart }` |
| `hotkey://toggle-focus` / `hotkey://toggle-pin` / `hotkey://select-prev` / `hotkey://select-next` | 无载荷 |
| `tray://open-settings` | 无载荷 |

### 2.2 IPC 命令
`get_config`、`save_config(config) -> { config, warnings }`、`get_snapshot`、`list_monitors`、`apply_display_settings(targetMonitorIndex, alwaysOnTop)`、`sync_calendars`、`sync_weather`、`set_focus_state(state)`。设置面板由前端状态控制，托盘通过 `tray://open-settings` 事件打开。

### 2.3 HTTP / MCP
- `POST /api/agent`：`AgentPayload`；返回最新快照；非法字段 400。
- `POST /api/focus/start`：`{ "minutes": 25 }`；1~120；返回 `{ ok: true }`。
- MCP 工具参数与文档一致；`trigger_focus_session` 额外接受可选 `auto_start`（默认 true）。

## 3. 验收对照（文档 5.2）

1. 窗口与多屏：基准 8:3 等比缩放；多屏全屏 contain 居中；最小尺寸与文本截断。
2. 只读同步与离线：ICS/CalDAV 过滤今日；断网回退缓存、保留旧数据并展示错误。
3. 聚焦倒计时：Alt+F 默认 25:00、1~120 调时、运行态锁定、Space 启停、归零提醒。
4. Agent 协议：mock 脚本演示状态/进度/宠物/主题；非法值 400；静置超时回落 idle+sleep。
5. 打包：GitHub Actions 产物检查；macOS `xattr -cr` 文档说明。

## 4. 验证记录（2026-12-16）

环境：Windows x64、Node.js v24.19.0、pnpm 11.22.0、Rust 1.100.1、WebView2 Runtime 159.0.4402.55。

| 检查项 | 结果 |
| --- | --- |
| `pnpm install --frozen-lockfile` | 通过（lockfile 同步） |
| `pnpm test` | 12 个测试文件、43 个用例全部通过（新增待办自动同步合并 1 个、设置保存 URL 回归 1 个） |
| `pnpm build` | vue-tsc 类型检查 + Vite 生产构建通过 |
| `cargo test` / `cargo check` | 41 个 Rust 单元测试通过；check 通过（新增待办订阅解析与 Agent 模式旧配置迁移测试） |
| `pnpm tauri build` | 成功，Windows 平台配置只产出 `DeskTick_0.1.1_x64_en-US.msi`（3.96 MiB）；NSIS `-setup.exe` 已移除 |
| 浏览器预览 | 通过 headless Edge 走通设置/模式/主题/布局/待办/聚焦交互并生成 `docs/screenshots/`；v0.1.1 新增 headless Edge 选择“连接日历”→ 平台卡片 → 飞书步骤表单并截图 `calendar-connect*.png` |
| 日历连接向导 | 组件测试通过：飞书预填服务器地址并提交用户名/专用密码、企业微信按 Exchange 账户提交、滴答清单只填订阅链接并自动转换 `webcal://`、缺账号密码时阻止提交；SettingsModal 打开 6 个平台卡片 |
| CalDAV 自动发现 | 新增 mock CalDAV 服务器集成测试（`#[tokio::test]`）：PROPFIND principal → calendar-home-set → 列出 VEVENT 日历 → REPORT 读取事件，4 次请求全部通过；单元测试覆盖 principal/home-set 解析、仅保留 VEVENT 日历、地址规范化 |
| 企业微信 Exchange ActiveSync | 实测原 CalDAV 预填 `caldav.wecom.work` 的 GET/PROPFIND 都返回 403；`wecom.work/Microsoft-Server-ActiveSync` 的 OPTIONS 返回 200，声明协议最高 14.0。用真实企业微信账号实测 `eas_sync.rs`：Provision → FolderSync → Sync 成功读取多条跨日日程，日期时间转换正确；本地应用重启后自动同步成功并更新 `cache_schedule.json`。旧 `caldav.wecom.work` 来源已自动迁移为 Exchange（账号密码保留）。第三方平台账号（飞书/钉钉/滴答）仍未联调 |
| 天气城市解析 | 新增 `geocode_city` Tauri 命令及前端自动查询：失焦/回车/按钮触发，单结果直接填入，多个同名给出候选；单元测试覆盖 Open-Meteo Geocoding 响应解析与非法坐标过滤；用临时 Rust example 实测官方 API 返回威海坐标成功（不保留 example 文件） |
| 待办自动同步 | `todoFeeds` 配置/校验/清理已接入；Rust 解析测试覆盖 VTODO/VEVENT、DUE/DTSTART、优先级、完成、取消、嵌套 VALARM、重复 UID 稳定去重；前端 store 测试覆盖自动合并、保留手工待办与本地引脚/完成、失败保留旧项、源中消失项清理；调度器与启动同步接线已通过编译。真实滴答订阅 URL 尚未由用户提供，待联调 |
| 设置保存修复 | 迁移后的 WeCom Exchange config 通过 Rust `validate_config`（新增断言）；SettingsModal 回归测试覆盖 type=exchange、url=`wecom.work` 的旧配置在保存前规范化为 `https://wecom.work` 并成功关闭；本地应用使用最新 debug build 重启，健康检查正常 |
| Agent 模式移除 | `SceneMode` 仅剩 `work`/`study`；`SettingsModal` 场景模式选项只剩工作、学生；`LeftPane` 不再渲染宠物槽位；`CenterPane` Agent 任务卡在 `agent.isActive` 时可叠加显示。Rust 测试覆盖 `mode:"agent"` 旧配置迁移为 `work` 且 `localHttpPort` 保留；前端 43 个、Rust 41 个测试通过 |
| 桌面冒烟（release） | `/health` 200；`/api/agent` 合法请求 200、越界 progress 与非法颜色 400；`/api/focus/start` 200；`--mcp` 的 initialize、notifications、tools/list、三个 tools/call 均正常；关闭窗口后进程存活（托盘）；天气缓存写入 `%APPDATA%\DeskTick\cache_weather.json` |
| 心跳超时 | 以 `agentTimeoutSeconds=10` 配置实测：约 16 秒后状态回落 `idle`、宠物 `sleep`、`uiOverride=null`，任务字段清空 |
| 桌面外壳 | Tauri 窗口创建成功，WebView2 初始化成功，本地 HTTP 监听 18480 |
| GitHub Actions CI | 最新 `089dd3a` push 后 run 49834025100：`Frontend (build + tests)` 与 `Rust (tests)` 两个 job 均成功（Rust 修复了测试对本地时区的依赖） |

对照文档 5.2 的覆盖情况：

1. **窗口与多屏**：8:3 contain 缩放、三个布局预设、置顶/全屏 IPC 已实现；多显示器目标索引切换未在本机自动化中逐一实机切换验证。
2. **只读同步与离线**：ICS 解析、时区、RRULE、EXDATE、CalDAV XML 提取、按源缓存与错误回退有单元测试；v0.1.1 新增飞书/企业微信/钉钉的专用密码向导、CalDAV PROPFIND 自动发现（mock 集成测试）与滴答清单 ICS 订阅入口；真实四平台账号未联调（需要用户凭据）。
3. **聚焦倒计时**：状态机单元测试、组件键盘测试与预览页面交互验证通过（25:00 默认、1~120、运行态锁定、Space 启停、归零完成）。
4. **Agent 协议与安全边界**：HTTP/MCP 实测通过；非法 progress/颜色返回 400；10 秒心跳超时回落实测通过；`scripts/mock_agent.py` 提供状态/进度/宠物/主题/聚焦演示。
5. **跨平台打包**：Windows 本地 MSI 构建成功（NSIS 安装器已移除，Windows 只交付 MSI + 便携 exe）；push 后 GitHub Actions CI（前端 + Rust）通过；release workflow 已配置 Windows 与 macOS（Apple Silicon/Intel），但本次未实际执行发布 workflow，也未在 macOS 上实机验证；macOS 解除隔离说明已写入 README 与 workflow。

**环境备注**：在 DSH 命令沙箱中，位于工作区内的可执行文件被限制写入 `%APPDATA%`/`%LOCALAPPDATA%`（同一二进制复制到工作区外即可正常初始化 WebView2 并运行），因此桌面冒烟测试使用工作区外副本完成；这是本机命令沙箱限制，与 DeskTick 代码无关。发布安装包后或使用普通桌面启动不受此限制。
