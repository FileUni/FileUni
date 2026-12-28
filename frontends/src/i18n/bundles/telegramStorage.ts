import { defineLocaleBundle, type LocaleShape } from '@/i18n/core';
import type { FrontendResourceLocale } from '@/i18n/locale-adapter';
import { mergeLocale } from './_mergeLocale';

const telegramStorageEn = {
    "driver": "Telegram Saved Messages (telegram)",
    "root": "{RUNTIMEDIR}/telegram",
    "rootHint": "Directory for the Telegram session file and temporary uploads.",
    "fields": {
        "api_id": "API ID",
        "api_hash": "API Hash",
        "proxy_mode": "Connection Mode",
        "web_proxy_url": "Web Proxy URL",
        "web_proxy_secret": "Web Proxy Secret",
        "socks5_url": "SOCKS5 URL",
        "session_file": "Session File",
        "temp_dir": "Temporary Directory",
        "part_size_bytes": "Part Size (bytes)"
    },
    "hints": {
        "api_id": "From my.telegram.org. Stored only in config.toml on this device.",
        "api_hash": "From my.telegram.org. Stored only in config.toml on this device.",
        "proxy_mode": "web uses the WebSocket proxy, socks5 uses a normal SOCKS5 proxy, direct connects without a proxy.",
        "web_proxy_url": "For example wss://example.com/api/v1/ws",
        "web_proxy_secret": "Shared secret of the web proxy.",
        "socks5_url": "For example socks5://127.0.0.1:1080",
        "session_file": "Optional. Defaults to telegram.session.json under the root directory.",
        "temp_dir": "Optional. Large uploads land here before they are split.",
        "part_size_bytes": "Optional. At most 1950000000 bytes per part."
    },
    "login": {
        "title": "Telegram Account Sign-In",
        "desc": "Files are stored as documents in your own Telegram Saved Messages. Sign in once here; the session stays on this device.",
        "statusLoading": "Checking sign-in status...",
        "statusUnavailable": "Sign-in status is unavailable. Save the storage settings and restart FileUni first, then come back here.",
        "signedInAs": "Signed in as {{account}}",
        "notSignedIn": "Not signed in yet.",
        "stepPhone": "Step 1 of 3: Phone number",
        "stepCode": "Step 2 of 3: Login code",
        "stepPassword": "Step 3 of 3: Two-step verification password",
        "phoneLabel": "Phone number",
        "phonePlaceholder": "+86 138 0000 0000",
        "sendCode": "Send login code",
        "codeLabel": "Login code from Telegram",
        "codePlaceholder": "12345",
        "submitCode": "Sign in with code",
        "passwordLabel": "Two-step verification password",
        "passwordHint": "Hint: {{hint}}",
        "submitPassword": "Finish sign-in",
        "restart": "Start over",
        "rebuildIndex": "Rebuild index from Saved Messages",
        "rebuildDone": "Index rebuilt. {{count}} file(s) restored.",
        "working": "Working..."
    }
} as const;

const telegramStorageBundle = defineLocaleBundle({
    en: telegramStorageEn,
    'zh-CN': mergeLocale(telegramStorageEn, {
        "driver": "Telegram 收藏夹（telegram）",
        "rootHint": "存放 Telegram 会话文件和上传临时文件的目录。",
        "fields": {
            "api_id": "API ID",
            "api_hash": "API Hash",
            "proxy_mode": "连接方式",
            "web_proxy_url": "WEB 代理地址",
            "web_proxy_secret": "WEB 代理密钥",
            "socks5_url": "SOCKS5 地址",
            "session_file": "会话文件",
            "temp_dir": "临时目录",
            "part_size_bytes": "每份大小（字节）"
        },
        "hints": {
            "api_id": "在 my.telegram.org 申请，只保存在本机 config.toml 里。",
            "api_hash": "在 my.telegram.org 申请，只保存在本机 config.toml 里。",
            "proxy_mode": "web 走 WebSocket 代理，socks5 走普通 SOCKS5 代理，direct 直连不走代理。",
            "web_proxy_url": "例如 wss://example.com/api/v1/ws",
            "web_proxy_secret": "WEB 代理的共享密钥。",
            "socks5_url": "例如 socks5://127.0.0.1:1080",
            "session_file": "可选，默认是根目录下的 telegram.session.json。",
            "temp_dir": "可选，大文件先落到这里再分切上传。",
            "part_size_bytes": "可选，每份最多 1950000000 字节。"
        },
        "login": {
            "title": "Telegram 账号登录",
            "desc": "文件以文档形式存在你自己的 Telegram 收藏夹里。在这里登录一次，会话保存在本机。",
            "statusLoading": "正在检查登录状态...",
            "statusUnavailable": "暂时查不到登录状态。先保存存储设置并重启 FileUni，再回到这里。",
            "signedInAs": "已登录：{{account}}",
            "notSignedIn": "尚未登录。",
            "stepPhone": "第 1 步，共 3 步：手机号",
            "stepCode": "第 2 步，共 3 步：验证码",
            "stepPassword": "第 3 步，共 3 步：两步验证密码",
            "phoneLabel": "手机号",
            "phonePlaceholder": "+86 138 0000 0000",
            "sendCode": "发送验证码",
            "codeLabel": "Telegram 发来的验证码",
            "codePlaceholder": "12345",
            "submitCode": "用验证码登录",
            "passwordLabel": "两步验证密码",
            "passwordHint": "提示：{{hint}}",
            "submitPassword": "完成登录",
            "restart": "重新开始",
            "rebuildIndex": "扫描收藏夹重建索引",
            "rebuildDone": "索引重建完成，恢复了 {{count}} 个文件。",
            "working": "处理中..."
        }
    }),
    'zh-Hant': mergeLocale(telegramStorageEn, {}),
    es: mergeLocale(telegramStorageEn, {}),
    de: mergeLocale(telegramStorageEn, {}),
    fr: mergeLocale(telegramStorageEn, {}),
    ru: mergeLocale(telegramStorageEn, {}),
    ja: mergeLocale(telegramStorageEn, {}),
});

type TelegramStorageMessages = LocaleShape<(typeof telegramStorageBundle)['en']>;
export const telegramStorageByResourceLocale = {
    'zh-CN': telegramStorageBundle['zh-CN'],
    'zh-Hant': telegramStorageBundle['zh-Hant'],
    en: telegramStorageBundle.en,
    es: telegramStorageBundle.es,
    de: telegramStorageBundle.de,
    fr: telegramStorageBundle.fr,
    ru: telegramStorageBundle.ru,
    ja: telegramStorageBundle.ja,
} satisfies Record<FrontendResourceLocale, TelegramStorageMessages>;
