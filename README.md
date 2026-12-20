# 菁师帮 · JingshiDesk

使用 **Rust + Tauri v2** 构建的菁师帮（`jingshibang.com`）本地第三方跨端客户端，整体架构与交互理念参考 [MyXLF](https://github.com/xuanxuan1231/MyXLF)，界面遵循 **Apple Human Interface Guidelines（iOS 18 / macOS Sequoia）**，支持 **Windows** 与 **Android** 双端。

## 核心特性

- **Apple HIG 自适应“果味”界面**
  - `< 840px`（Android 手机 / 窄窗口）：iOS 风格悬浮毛玻璃底栏 + 侧滑详情面板，自动适配安全区（`safe-area-inset`）与 44px 触控热区。
  - `≥ 840px`（平板 / 桌面）：macOS 风格毛玻璃侧边栏（`840–1099px` 自动收起为图标栏，`≥ 1100px` 展开文字标签）。
  - `≥ 1140px`（宽桌面）：三栏 Master–Detail 分栏视图，右侧常驻试卷详情检查器，无需频繁跳转页面。
  - 完整浅色 / 深色 / 跟随系统三态外观（基于原生 `<meta name="color-scheme">` 与 CSS `light-dark()`，无首屏闪烁）。
- **便捷多维检索与免登录浏览**
  - 无需登录即可浏览与检索公开题库（支持 `/` 快捷键聚焦 Spotlight 风格搜索框，完整适配中文输入法 IME 防误提交）。
  - 支持按 **全部试卷 / 优选汇编**、**学段 / 年级**、**学科**、**类别**、**年份**、**城区**、**排序（综合 / 最新 / 下载 / 浏览）** 以及 **仅看可直接下载** 多维组合筛选。
  - 自动写入本地离线缓存，弱网或离线时自动回退至缓存快照并标注更新时间。
- **官方登录、多账号持久化与自动续登**
  - 支持 **手机号密码登录**（官方 `/api/login`，可勾选开启临期或遇 `410000/410001/410002` 时自动静默重登换取新 JWT，彻底告别 PC 网页端 12 小时强清登录态）、**微信扫码登录**（官方 `/api/getwxpic` + `/api/wechat/pcauth2` 自动轮询）、**手机短信验证码登录**（`/api/register/verify` + `/api/login/mobile`）与 **令牌导入**。
  - 本地多账号持久化保存，实时解析 JWT 剩余有效期，支持一键切换、手动续期与退出。
- **应用内自动更新与校验**
  - 启动时可自动静默检查更新（支持在「账户与设置」开关或手动检查），弹窗展示更新日志并支持忽略指定版本。
  - 支持应用内流式下载安装包、自动校验文件大小与 `SHA-256`，Android 端可直接调起系统安装器覆盖安装，Windows 端可一键运行或定位新版。
  - 公开源码默认从 GitHub Releases 检查更新；自建发布通道时，可在构建期通过环境变量 `JINGSHI_UPDATE_MANIFEST_URL`（及可选 `JINGSHI_UPDATE_CLIENT_KEY`）注入私有 Cloudflare R2 / Worker 加速清单，无需将私人域名写入代码库。
- **双通道附件下载与本地资料库**
  - **官方授权通道**（免费资源、已购资源或会员权益内资源）：`POST /api/store/setdownload` → `GET /api/product/updownload` → `GET /api/public/filedown`，PDF / Word 答案版与试卷版直连下载；未购买的付费试卷仍可一键跳转官网或加入资料篮。
  - **付费内容直取**（付费未购资源）：参考社区用户脚本「菁师帮 附件直下器 2.2.0」的实现思路，登录后按资源编号直接请求 `GET /api/public/filepreview?product_id=<id>&type=answer|paper`，携带单个 `Authori-zation: Bearer <JWT>` 请求头，流式拉取 PDF 答案版 / 试卷版并保存到本地，无需购买、不经过 `setdownload` 权限与配额校验。详情页「付费内容直取」区域提供一键下载，文件默认以服务端文件名（缺失时用资源名 + 版本后缀）.pdf 保存；若该版本不存在，接口会返回明确原因。
  - **免费 / 已购资源免次数直取**：官方免费账号存在每日下载次数限制，详情页的已授权资源同样会显示「特殊通道 · 免次数直取」面板，走同一预览接口按 `product_id` 直接拉取 PDF，不消耗官方下载次数与配额；同时保留原有官方授权下载按钮，可自由选择。
  - 内置本地资料库，支持离线检索已下载文件、直接打开、定位文件夹与清理，并同步云端收藏、已购资源、下载记录、资料篮与浏览足迹。

## 技术栈

- **Rust 核心 (`src-tauri/`)**：Tauri v2、`reqwest`（`rustls-tls`，无 OpenSSL 交叉编译依赖）、`tokio`、`serde`、`chrono`、`base64`
- **前端界面 (`src/`)**：React 19、TypeScript、Vite 6、Lucide 图标、原生 `<dialog>` + CSS `light-dark()` + Container Queries

## 本地构建

### 1. 运行测试与前端构建

```powershell
# 前端类型检查与构建
pnpm install
pnpm build

# Rust 单元测试
cd src-tauri
cargo test --lib
```

### 2. 构建 Windows 客户端

```powershell
pnpm tauri build
```

产物位于 `src-tauri/target/release/jingshi-client.exe` 及安装包目录 `src-tauri/target/release/bundle/`。

### 3. 构建 Android APK

确保已安装 Android SDK / NDK（如 NDK r27）以及 Rust `aarch64-linux-android` 目标：

```powershell
$env:JAVA_HOME = "<path-to-jdk-21>"
$env:ANDROID_HOME = "<path-to-android-sdk>"
$env:NDK_HOME = "<path-to-android-ndk>"

pnpm tauri android init --skip-targets-install
pnpm tauri android build --apk --target aarch64
```

APK 产物位于 `src-tauri/gen/android/app/build/outputs/apk/`。

## 免责声明与合规说明

- 本项目为非官方第三方开源客户端，与「菁师帮（北京）科技有限公司」无任何关联或官方授权关系。
- 本客户端提供两条下载通道：已授权资源走官方授权接口；付费未购资源走公开预览接口直取（`/api/public/filepreview`），该通道绕过了平台购买与配额校验，仅建议用于个人学习、技术研究及你本人已拥有合法访问权的资料。
- 请遵守目标平台的服务协议及相关法律法规，支持正版内容，因使用本工具产生的一切后果由使用者自行承担。
- 本项目基于 [MIT License](LICENSE) 开源。
