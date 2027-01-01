# FileUni 客户端 APP 规划

日期：2027-01-02

## 现状

- 现在没有单独的客户端。apps/gui 是 Tauri 界面，里面内嵌了 FileUni 服务端，打开界面就是在本机启动服务。界面标题 FileUni Launcher，包名 com.fileuni.server。
- frontends 是网页前端，服务端和 Tauri 界面共用同一份。前端调后端接口用相对路径（frontends/src/lib/api.ts 里 BASE_URL 是空字符串），没有可配置的后端地址。前端已有运行环境判断（frontends/src/platform/runtime.ts）。
- 登录走网页慢哈希：前端把密码算成 64 位值再发给后端，后端强制要求 64 位。登录成功后拿到 access_token 和 refresh_token，存在前端并持久化，支持多账号切换。
- Tauri 配置已有三份：桌面、安卓（最低 SDK 24）、iOS（最低 14.0）。发布流程已有 gui 三组构建矩阵。
- 路由器上已部署新版服务端，端口 18080，局域网可访问。

## 目标

- 单独做一个客户端 APP，支持安卓、Windows、Linux、macOS、iOS 五个平台，用 Tauri 做，复用现在的前端界面，不重写一套。
- 类似 Nextcloud 客户端：打开先填后端地址、用户名、密码，登录后用这个后端的文件。
- 客户端和内嵌服务端版是两个不同的东西，只是共用前端界面，分开做，不合并。
- 需要离线缓存和自动同步，包括客户端和服务器端的文件同步。
- 应用商店暂时不上架，上架要用的资料和配置先准备好。

## 已定事项

- 后端接口地址可以修改、可以配置。所有拼接口地址的地方都走同一个配置，包括下载、预览、分享链接、插件接口。配置按钮和功能实现参考 lot-aio 前端：登录页有服务器设置入口，弹窗填地址、探测后端先探活、保存后下次打开还在。
- 切换服务器后端的按钮点了弹出模态框：模态框里能输入后端地址，也能列出已保存的多个服务器来回切换。
- 配置按钮只在单独客户端 APP 里显示。服务端自带网页、APP 作为服务端时、内嵌服务端版界面里都隐藏。按运行场景判断，不按平台。
- 跨域用 Rust 转发：请求统一走 Tauri 的 Rust 侧转发，不走后端跨域放行，用户不用改后端配置。下载、预览也要走转发并带登录凭证。
- 登录慢哈希在前端做，和网页版一样，不改后端。Tauri 里 WebCrypto 不可用时走现有的纯 JS 回退。
- 登录系统支持 JWT。后端地址、账号、JWT 全部由前端记在客户端缓存里，和现在外部 UI 存浏览器缓存一样，不用系统钥匙串，不归 Rust 侧保存。
- 支持多后端多账号：可以保存多个后端和多个账号并切换，不是同时登录，同一时间只用当前选中的一个。多个后端、多个账号都已登录时来回切换不用重新登录；token 过期或被拒绝时才重新登录那一个账号。退出登录只清当前账号。
- 离线缓存和自动同步需要：文件缓存到本机，没网能看；有网自动同步，本地改了传上去、服务器改了拉下来。切换后端或账号时，各份缓存和同步状态分开。
- 包名按域名 fileuni.com 倒写，定为 com.fileuni.app，和内嵌服务端版 com.fileuni.server 分开。安卓 applicationId、iOS bundle id、桌面标识统一用 com.fileuni.app。全小写、域名倒写、与备案主体域名一致，符合应用商店和备案规则。
- 签名私钥公钥先生成。私钥绝不上传仓库，只放本机和 L 自己的保管处；仓库只放公钥和签名说明。开发者账号、隐私清单和隐私政策、商店介绍和截图、演示账号等上架资料一并备齐。

## 目录设计

客户端目录定为 apps/client，和 apps/gui 平级。apps/ 放能单独运行的应用，crates/ 放库，客户端不是库。客户端不引入 fileuni-lib 和服务端 crates，包小，移动端编译不背服务端依赖。

apps/client 里放：

- Cargo.toml：包名 fileuni-client，库类型照 apps/gui（staticlib、cdylib、rlib）。
- build.rs、三份 Tauri 配置（桌面、安卓、iOS）、Info.ios.plist，写法照 apps/gui 改。
- src/：Rust 侧代码。commands/ 下放请求转发、文件同步和离线缓存。运行场景判断由 Rust 侧告诉前端，靠这个显示或隐藏切换后端按钮。后端地址、账号、JWT 不归 Rust 侧保存。
- icons/：应用图标，和内嵌服务端版能一眼分开。
- gen/：Tauri 生成的安卓和 iOS 工程，生成后提交，商店和签名配置要改里面；不许放私钥。
- store/：应用商店资料，介绍文字、截图、隐私政策和隐私清单、演示账号说明。
- signing/：签名公钥和说明。.gitignore 挡住私钥文件，防止误提交。
- LICENSE：和 apps/gui 一样放一份。

前端不复制：tauri.conf.json 里 frontendDist 指向 ../../frontends/dist，和 apps/gui 一样，同一份产物。

构建接入：

- 根目录 Cargo.toml 的 workspace 成员加 "apps/client"，排在 "apps/gui" 后面。
- script/build.sh 加客户端目标，现有用法不变：./script/build.sh client、./script/build.sh client android、./script/build.sh client ios。Rust 锁定 nightly-2027-01-01 并校验，前端只编一次。客户端安装包用 Tauri 打包，不走 zig 交叉编译；zig 继续只用于服务端。
- 发布流程加 client 选项，构建矩阵照 gui 分组加 client.tauri、client.android、client.ios。先出安卓和 Linux 验证，再补其余平台。
- 包名 com.fileuni.app 写在 tauri.conf.json 的 identifier；安卓 applicationId 和 iOS bundle id 由它生成，落在 gen/ 工程配置里，生成后核对。Windows、macOS 用同一标识。

## 实施步骤

1. 前端接口地址可配置：抽出统一的后端地址配置，网页版默认相对路径不变，客户端用用户填的地址。逐处排查拼地址的地方。
2. 客户端登录流程：填后端地址，先探活确认是 FileUni 且版本可用，再走现有登录页。
3. 会话保存：后端地址、账号、JWT 由前端记在客户端缓存里，按后端和账号分开存，支持切换，退出只清当前账号。切换后端按钮点开模态框。
4. Rust 转发落地，在路由器后端上实测登录、列文件、上传、下载、预览。注意安卓和 iOS 默认禁止 http，局域网 http 地址和自签名证书要实测能连。
5. 建 apps/client 工程，复用 frontends/，不带内嵌服务端。先出安卓和 Linux 验证，再补 Windows、macOS、iOS。iOS 构建需要 macOS 环境。
6. 离线缓存和自动同步：先做文件缓存和手动触发同步，验证后再做自动同步，客户端和服务器端文件同步随这一步一起做。
7. 构建发布接入现有 release 流程，五平台产物齐全后发版。包名、签名、上架资料按已定事项备齐，暂不上架。
