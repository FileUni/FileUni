import { useState, useEffect, useMemo } from 'react';
import {
  Terminal,
  Monitor,
  Smartphone,
  Server,
  Box,
  HardDrive,
  ChevronRight,
  Copy,
  Check,
  ExternalLink,
  Download,
  Cpu,
  LayoutGrid,
  Apple,
  Bot,
  Info,
  ChevronDown
} from 'lucide-react';
import { cn } from '../lib/utils';
import type { PublicReleaseCatalog, ReleaseSummary } from '../lib/github-releases';
import type { Lang } from '../i18n/routing';
import { getDocsUrl } from '../i18n/routing';
import { getDownloadTabsMessages, type DownloadTabsMessages } from '../i18n/download-tabs';

interface DownloadTabsProps {
  lang: Lang;
  catalog: PublicReleaseCatalog;
}


const InstallCommandBlock = ({ title, command, copyLabel, copiedLabel }: { title: string; command: string; copyLabel: string; copiedLabel: string }) => {
  const [copied, setCopied] = useState(false);


  const handleCopy = () => {
    navigator.clipboard.writeText(command);
    setCopied(true);
    setTimeout(() => setCopied(false), 2000);
  };

  return (
    <div className="relative overflow-hidden rounded-xl border border-border bg-muted/30">
      <div className="flex items-center justify-between border-b border-border/50 bg-muted/50 px-4 py-2.5">
        <span className="text-sm font-bold tracking-wider text-muted-foreground">{title}</span>
        <button
          type="button"
          onClick={handleCopy}
          className="flex items-center gap-1.5 rounded-md bg-background/50 px-2 py-1 text-sm font-medium text-muted-foreground hover:bg-background hover:text-foreground transition-colors"
        >
          {copied ? <Check className="h-3.5 w-3.5 text-emerald-500" /> : <Copy className="h-3.5 w-3.5" />}
          {copied ? copiedLabel : copyLabel}
        </button>
      </div>
      <div className="p-4 font-mono text-sm text-foreground/90 overflow-x-auto whitespace-pre-wrap break-all">
        {command}
      </div>
    </div>
  );
};


const DownloadSplitButton = ({
  release,
  targetId,
  channel,
  t
}: {
  release: ReleaseSummary | null;
  targetId: string;
  channel: 'stable' | 'prerelease';
  t: DownloadTabsMessages
}) => {
  const [isOpen, setIsOpen] = useState(false);
  const assets = release?.targetAssets[targetId] || [];

  if (!release || assets.length === 0) {
    return (
      <div className="flex h-11 flex-1 items-center justify-center rounded-xl border border-dashed border-border px-4 text-sm font-black uppercase tracking-widest text-muted-foreground/40 bg-muted/5">
        {t.noAsset}
      </div>
    );
  }

  const isStable = channel === 'stable';
  const colorClass = isStable
    ? "bg-emerald-600 hover:bg-emerald-700 shadow-emerald-500/20"
    : "bg-amber-600 hover:bg-amber-700 shadow-amber-500/20";

  const formats = [
    { label: 'DEB', ext: '.deb', desc: 'Debian / Ubuntu' },
    { label: 'RPM', ext: '.rpm', desc: 'RedHat / CentOS' },
    { label: 'APK', ext: '.apk', desc: 'Alpine Linux' },
    { label: 'IPK', ext: '.ipk', desc: 'OpenWrt / Entware' },
    { label: 'IPKG', ext: '.ipkg', desc: 'iKuai App Store' },
    { label: 'PKG', ext: '.pkg.tar.zst', desc: 'Arch Linux' },
    { label: 'ZIP', ext: '.zip', desc: 'Archive', filter: (n: string) => !n.includes('.upx.') && !n.endsWith('.exe.zip') },
    { label: 'UPX', ext: '.upx.zip', desc: 'Compressed', filter: (n: string) => !n.endsWith('.upx.exe.zip') },
    { label: 'EXE', ext: '.exe.zip', desc: 'Windows', filter: (n: string) => !n.includes('.upx.') },
    { label: 'UPX-EXE', ext: '.upx.exe.zip', desc: 'Windows UPX' },
    { label: 'DMG', ext: '.dmg', desc: 'macOS' },
  ];

  const availableFormats = formats.map(f => {
    const asset = f.filter
      ? assets.find(a => a.name.endsWith(f.ext) && f.filter!(a.name))
      : assets.find(a => a.name.endsWith(f.ext));
    return { ...f, asset };
  }).filter(f => !!f.asset);


  const mainAsset = release.targets[targetId] || availableFormats[0]?.asset;


  const sortedFormats = [...availableFormats].sort((a, b) => {
    if (a.asset?.name === mainAsset?.name) return -1;
    if (b.asset?.name === mainAsset?.name) return 1;
    return 0;
  });

  return (
    <div className="relative flex flex-1 flex-col gap-1.5">
      <div className="flex w-full items-stretch overflow-hidden rounded-xl shadow-lg">
        <a
          href={mainAsset?.browserDownloadUrl}
          target="_blank"
          rel="noopener noreferrer"
          title={mainAsset?.name}
          className={cn(
            "flex flex-1 items-center justify-center gap-2 px-3 py-3.5 text-sm font-black text-white transition-all active:scale-95",
            colorClass
          )}
        >
          <Download size={18} strokeWidth={3} className="shrink-0" />
          <span className="whitespace-nowrap">{isStable ? t.stable : t.pre}</span>
        </a>

        {sortedFormats.length > 1 && (
          <button
            type="button"
            onClick={(e) => {
              e.stopPropagation();
              setIsOpen(!isOpen);
            }}
            className={cn(
              "flex items-center border-l border-white/10 px-2.5 transition-all active:bg-black/10 shrink-0",
              colorClass,
              isOpen ? "bg-black/20" : ""
            )}
          >
            <ChevronDown size={20} strokeWidth={3} className={cn("text-white transition-transform duration-200", isOpen ? "rotate-180" : "")} />
          </button>
        )}
      </div>

      {isOpen && sortedFormats.length > 1 && (
        <>
          <button type="button" aria-label={t.closeMenu} className="fixed inset-0 z-40" onClick={() => setIsOpen(false)}></button>
          <div className="absolute right-0 top-14 z-50 w-64 overflow-hidden rounded-xl border border-border bg-card shadow-2xl animate-in fade-in zoom-in-95 duration-100">
            <div className="flex flex-col p-2">
              {sortedFormats.map((f) => {
                const isDefault = f.asset?.name === mainAsset?.name;
                return (
                  <a
                    key={f.ext}
                    href={f.asset?.browserDownloadUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    onClick={() => setIsOpen(false)}
                    className={cn(
                      "flex items-center justify-between rounded-lg px-4 py-3 transition-colors",
                      isDefault ? "bg-primary/10 text-primary" : "hover:bg-muted"
                    )}
                  >
                    <div className="flex flex-col items-start">
                      <span className="text-sm font-black">{f.label}</span>
                      <span className="text-sm font-bold opacity-60 uppercase">{f.desc}</span>
                    </div>
                    {isDefault && (
                      <span className="text-sm font-black bg-primary text-primary-foreground px-2 py-0.5 rounded uppercase">
                        {t.defaultLabel}
                      </span>
                    )}
                  </a>
                );
              })}
            </div>
          </div>
        </>
      )}
    </div>
  );
};


const ReleaseCard = ({
  title,
  note,
  targetId,
  catalog,
  isRecommended,
  t
}: {
  title: string;
  note: string;
  targetId: string;
  catalog: PublicReleaseCatalog;
  isRecommended?: boolean;
  t: DownloadTabsMessages
}) => {
  return (
    <div className={cn(
      "group relative flex flex-col justify-between rounded-3xl border bg-card p-8 transition-all hover:shadow-xl",
      isRecommended ? "border-primary/50 ring-1 ring-primary/20 shadow-lg shadow-primary/5" : "border-border hover:border-primary/30 shadow-primary/5"
    )}>
      {isRecommended && (
        <div className="absolute -top-4 left-8 flex items-center gap-2 rounded-full bg-primary px-4 py-2 text-sm font-black uppercase tracking-wider text-primary-foreground shadow-md">
          <Info size={16} strokeWidth={3} />
          {t.recommendedLabel}
        </div>
      )}

      <div>
        <div className="flex items-start justify-between gap-4">
          <h3 className="font-bold text-xl tracking-tight leading-snug">{title}</h3>
          <span className="shrink-0 rounded-lg bg-muted px-3 py-1.5 text-sm font-black text-muted-foreground uppercase tracking-widest leading-none">{note}</span>
        </div>
      </div>

      <div className="mt-8 flex flex-col gap-4 sm:flex-row">
        <DownloadSplitButton
          release={catalog.stable}
          targetId={targetId}
          channel="stable"
          t={t}
        />
        <DownloadSplitButton
          release={catalog.prerelease}
          targetId={targetId}
          channel="prerelease"
          t={t}
        />
      </div>
    </div>
  );
};


export default function DownloadTabs({ lang, catalog }: DownloadTabsProps) {
  const [activeTab, setActiveTab] = useState('desktop');
  const [activeCliOs, setActiveCliOs] = useState('linux');
  const [dockerComposeType, setDockerComposeType] = useState<'standalone' | 'fullstack'>('standalone');
  const t = useMemo(() => getDownloadTabsMessages(lang), [lang]);
  const serviceGuideUrl = getDocsUrl('install-service/', lang);

  const tabs = useMemo(() => [
    { id: 'desktop', icon: Monitor, label: t.tabs.desktop.label, sub: t.tabs.desktop.sub },
    { id: 'cli', icon: Server, label: t.tabs.cli.label, sub: t.tabs.cli.sub, featured: true },
    { id: 'docker', icon: Box, label: t.tabs.docker.label, sub: t.tabs.docker.sub },
    { id: 'online', icon: Terminal, label: t.tabs.online.label, sub: t.tabs.online.sub },
    { id: 'app', icon: Smartphone, label: t.tabs.app.label, sub: t.tabs.app.sub },
    { id: 'pve', icon: HardDrive, label: t.tabs.pve.label, sub: t.tabs.pve.sub },
  ], [t]);

  const cliOsTabs = useMemo(() => [
    { id: 'linux', label: t.cliOsTabs.linux, icon: Cpu },
    { id: 'windows', label: t.cliOsTabs.windows, icon: LayoutGrid },
    { id: 'macos', label: t.cliOsTabs.macos, icon: Apple },
    { id: 'freebsd', label: t.cliOsTabs.freebsd, icon: Server },
    { id: 'openwrt', label: t.cliOsTabs.openwrt, icon: HardDrive },
    { id: 'ikuai', label: t.cliOsTabs.ikuai, icon: Box },
    { id: 'android', label: t.cliOsTabs.android, icon: Bot },
  ], [t]);


  useEffect(() => {
    const handleHashChange = () => {
      const hash = window.location.hash.replace('#', '');
      if (!hash) return;

      const params = new URLSearchParams(hash.includes('&') ? hash : hash.includes('=') ? hash : `tab=${hash}`);

      const tabId = params.get('tab');
      const subtabId = params.get('subtab') || params.get('sub');

      if (tabId) {
        const validTab = tabs.find(t => t.id === tabId);
        if (validTab) setActiveTab(validTab.id);
      }

      if (subtabId) {
        const validSub = cliOsTabs.find(s => s.id === subtabId);
        if (validSub) setActiveCliOs(validSub.id);
      }
    };

    handleHashChange();
    window.addEventListener('hashchange', handleHashChange);
    return () => window.removeEventListener('hashchange', handleHashChange);
  }, [cliOsTabs, tabs]);


  const updateHash = (tab: string, sub?: string) => {
    let newHash = `#tab=${tab}`;
    if (tab === 'cli' && sub) {
      newHash += `&subtab=${sub}`;
    }
    window.history.replaceState(null, '', newHash);
  };


  const handleTabClick = (id: string) => {
    setActiveTab(id);
    updateHash(id, id === 'cli' ? activeCliOs : undefined);
  };


  const handleSubTabClick = (id: string) => {
    setActiveCliOs(id);
    updateHash('cli', id);
  };

  const dockerRunCommand = `docker run -d --name fileuni -p 19000:19000 \\
  -v ./runtime:/var/lib/fileuni \\
  fileuni/fileuni:alpine --runtime-dir /var/lib/fileuni`;

  const composeStandalone = `# FileUni Single Container Deployment
# --------------------------------------
# This setup can use built-in SQLite or connect to your external DB/KV.
# --------------------------------------
services:
  fileuni:
    image: fileuni/fileuni:alpine
    container_name: fileuni
    restart: always
    ports:
      - "19000:19000"
    volumes:
      # Map local runtime folder into the container
      - ./runtime:/var/lib/fileuni
    # Command to specify the runtime directory
    command: ["--runtime-dir", "/var/lib/fileuni"]`;

  const composeFullStack = `# FileUni Full Stack Deployment (Valkey + PostgreSQL)
# -----------------------------------------------------
# Note: You need to configure DB/KV connection in your config.toml:
# DB: postgres://postgres:YOUR_DB_PASSWORD@db:5432/fileuni
# KV: redis://default:YOUR_KV_PASSWORD@kv:6379
# -----------------------------------------------------
services:
  fileuni:
    image: fileuni/fileuni:debian
    container_name: fileuni
    restart: always
    ports:
      - "19000:19000"
    volumes:
      - ./runtime:/var/lib/fileuni
    command: ["--runtime-dir", "/var/lib/fileuni"]
    depends_on:
      db:
        condition: service_healthy
      kv:
        condition: service_healthy
    networks:
      - fileuni-net

  db:
    image: postgres:16-alpine
    container_name: fileuni-database.db
    restart: always
    environment:
      POSTGRES_DB: fileuni
      POSTGRES_USER: postgres
      # REQUIRED: Set your database password here
      POSTGRES_PASSWORD: YOUR_DB_PASSWORD
    volumes:
      - ./db-data:/var/lib/postgresql/data
    healthcheck:
      test: ["CMD-SHELL", "pg_isready -U postgres"]
      interval: 5s
      timeout: 5s
      retries: 5
    networks:
      - fileuni-net

  kv:
    image: valkey/valkey:8-alpine
    container_name: fileuni-kv
    restart: always
    # Set your Valkey password after --requirepass
    command: ["valkey-server", "--requirepass", "YOUR_KV_PASSWORD"]
    volumes:
      - ./kv-data:/data
    healthcheck:
      test: ["CMD", "valkey-cli", "ping"]
      interval: 5s
      timeout: 5s
      retries: 5
    networks:
      - fileuni-net

networks:
  fileuni-net:
    driver: bridge`;

  const installScriptUrl = 'https://fileuni.com/install.sh';
  const installPowerShellUrl = 'https://fileuni.com/install.ps1';
  const unixInstallCommand = `curl -fsSL ${installScriptUrl} | sh`;
  const unixPreInstallCommand = `curl -fsSL ${installScriptUrl} | sh -s -- --channel pre`;
  const openwrtCliInstallCommand = `curl -fsSL ${installScriptUrl} | sh -s -- --without-luci`;
  const openwrtLuciInstallCommand = `curl -fsSL ${installScriptUrl} | sh -s -- --with-luci`;
  const windowsInstallCommand = `powershell -NoProfile -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create((Invoke-WebRequest '${installPowerShellUrl}' -UseBasicParsing).Content))"`;
  const windowsPreInstallCommand = `powershell -NoProfile -ExecutionPolicy Bypass -Command "& ([scriptblock]::Create((Invoke-WebRequest '${installPowerShellUrl}' -UseBasicParsing).Content)) -Channel pre"`;

  const npmInstallCommand = 'npx fileuni';
  const npmGlobalInstallCommand = 'npm install -g fileuni && fileuni';
  const npmGuiInstallCommand = 'npx fileuni-gui';
  const npmGuiGlobalInstallCommand = 'npm install -g fileuni-gui && fileuni-gui';
  const homebrewInstallCommand = 'brew tap FileUni/fileuni && brew install fileuni';
  const homebrewGuiInstallCommand = 'brew tap FileUni/fileuni && brew install --cask fileuni-gui';
  const scoopInstallCommand = 'scoop bucket add fileuni https://github.com/FileUni/scoop-fileuni && scoop install fileuni/fileuni';
  const scoopGuiInstallCommand = 'scoop bucket add fileuni https://github.com/FileUni/scoop-fileuni && scoop install fileuni/fileuni-gui';
  const nixInstallCommand = 'nix profile install github:FileUni/nixpkgs-fileuni#fileuni';
  const nixRunCommand = 'nix run --refresh github:FileUni/nixpkgs-fileuni#fileuni -- --help';
  const nixGuiInstallCommand = 'nix profile install github:FileUni/nixpkgs-fileuni#fileuni-gui';
  const nixGuiRunCommand = 'nix run --refresh github:FileUni/nixpkgs-fileuni#fileuni-gui';
  const ikuaiInstallSteps = [t.ikuai.step1, t.ikuai.step2, t.ikuai.step3];

  const desktopTargets = [
    { id: 'desktop-windows-x64', name: 'Windows x64', note: 'exe.zip' },
    { id: 'desktop-macos-arm64', name: 'macOS Apple Silicon', note: 'dmg' },
    { id: 'desktop-macos-x64', name: 'macOS Intel', note: 'dmg' },
    { id: 'desktop-linux-x64', name: 'Linux x64', note: 'zip' },
    { id: 'desktop-linux-arm64', name: 'Linux ARM64', note: 'zip' },
  ];

  const packageManagerCommands = [
    {
      title: t.packageManagerCommands.npmCliRun.title,
      command: npmInstallCommand,
      note: t.packageManagerCommands.npmCliRun.note,
    },
    {
      title: t.packageManagerCommands.npmCliGlobal.title,
      command: npmGlobalInstallCommand,
      note: t.packageManagerCommands.npmCliGlobal.note,
    },
    {
      title: t.packageManagerCommands.npmGuiRun.title,
      command: npmGuiInstallCommand,
      note: t.packageManagerCommands.npmGuiRun.note,
    },
    {
      title: t.packageManagerCommands.npmGuiGlobal.title,
      command: npmGuiGlobalInstallCommand,
      note: t.packageManagerCommands.npmGuiGlobal.note,
    },
    {
      title: t.packageManagerCommands.homebrewCli.title,
      command: homebrewInstallCommand,
      note: t.packageManagerCommands.homebrewCli.note,
    },
    {
      title: t.packageManagerCommands.homebrewGui.title,
      command: homebrewGuiInstallCommand,
      note: t.packageManagerCommands.homebrewGui.note,
    },
    {
      title: t.packageManagerCommands.scoopCli.title,
      command: scoopInstallCommand,
      note: t.packageManagerCommands.scoopCli.note,
    },
    {
      title: t.packageManagerCommands.scoopGui.title,
      command: scoopGuiInstallCommand,
      note: t.packageManagerCommands.scoopGui.note,
    },
    {
      title: t.packageManagerCommands.nixCli.title,
      command: nixInstallCommand,
      note: t.packageManagerCommands.nixCli.note,
    },
    {
      title: t.packageManagerCommands.nixCliRun.title,
      command: nixRunCommand,
      note: t.packageManagerCommands.nixCliRun.note,
    },
    {
      title: t.packageManagerCommands.nixGui.title,
      command: nixGuiInstallCommand,
      note: t.packageManagerCommands.nixGui.note,
    },
    {
      title: t.packageManagerCommands.nixGuiRun.title,
      command: nixGuiRunCommand,
      note: t.packageManagerCommands.nixGuiRun.note,
    },
  ];

  const appTargets = [
    { id: 'app-android-arm64', name: 'Android ARM64', note: 'APK', isRecommended: true },
    { id: 'app-android-x64', name: 'Android x64', note: 'APK' },
    { id: 'app-android-armv7', name: 'Android ARMv7', note: 'APK' },
    { id: 'app-ios-arm64', name: 'iPhone / iPad', note: 'IPA / TestFlight' },
  ];

  const serverTargets = [

    { id: 'cli-windows-x64', group: 'windows', name: 'Windows x64', note: 'exe.zip' },
    { id: 'cli-windows-x86', group: 'windows', name: 'Windows x86', note: 'exe.zip' },

    { id: 'cli-linux-x64', group: 'linux', name: 'Linux x64 (glibc)', note: 'zip' },
    { id: 'cli-linux-x64-musl', group: 'linux', name: 'Linux x64 (musl)', note: 'zip' },
    { id: 'cli-linux-arm64', group: 'linux', name: 'Linux ARM64 (glibc)', note: 'zip' },
    { id: 'cli-linux-arm64-musl', group: 'linux', name: 'Linux ARM64 (musl)', note: 'zip' },
    { id: 'cli-linux-x86-gnu', group: 'linux', name: 'Linux x86 (glibc)', note: 'zip' },
    { id: 'cli-linux-x86-musl', group: 'linux', name: 'Linux x86 (musl)', note: 'zip' },
    { id: 'cli-linux-arm-gnu', group: 'linux', name: 'Linux ARM (glibc)', note: 'zip' },
    { id: 'cli-linux-armv7-musl', group: 'linux', name: 'Linux ARMv7 (musl)', note: 'zip' },
    { id: 'cli-linux-riscv64gc-gnu', group: 'linux', name: 'Linux RISC-V 64', note: 'zip' },
    { id: 'cli-linux-powerpc64le-gnu', group: 'linux', name: 'Linux PowerPC 64 LE', note: 'zip' },

    { id: 'cli-macos-arm64', group: 'macos', name: 'macOS Apple Silicon', note: 'zip' },
    { id: 'cli-macos-x64', group: 'macos', name: 'macOS Intel', note: 'zip' },

    { id: 'cli-freebsd-x64', group: 'freebsd', name: 'FreeBSD x64', note: 'zip' },

    { id: 'cli-openwrt-x64', group: 'openwrt', name: 'OpenWrt x86_64', note: 'ipk' },
    { id: 'cli-openwrt-arm64', group: 'openwrt', name: 'OpenWrt ARM64', note: 'ipk' },
    { id: 'cli-openwrt-x86', group: 'openwrt', name: 'OpenWrt x86 (32-bit)', note: 'ipk' },
    { id: 'cli-openwrt-armv7', group: 'openwrt', name: 'OpenWrt ARMv7', note: 'ipk' },
    { id: 'luci-openwrt-all', group: 'openwrt', name: 'OpenWrt LuCI App', note: 'ipk' },

    { id: 'cli-ikuai-x64', group: 'ikuai', name: 'iKuai x86_64', note: 'ipkg' },
    { id: 'cli-ikuai-arm64', group: 'ikuai', name: 'iKuai ARM64', note: 'ipkg' },
    { id: 'cli-ikuai-x86', group: 'ikuai', name: 'iKuai x86 (32-bit)', note: 'ipkg' },
    { id: 'cli-ikuai-armv7', group: 'ikuai', name: 'iKuai ARMv7', note: 'ipkg' },

    { id: 'cli-android-arm64', group: 'android', name: 'Android ARM64 (CLI)', note: 'zip' },
    { id: 'cli-android-armv7', group: 'android', name: 'Android ARMv7 (CLI)', note: 'zip' },
    { id: 'cli-android-x64', group: 'android', name: 'Android x86_64 (CLI)', note: 'zip' },
  ];

  return (
    <div className="w-full">
      {}
      <div className="scrollbar-hide overflow-x-auto pb-4 -mx-4 px-4 sm:mx-0 sm:px-0">
        <div className="flex min-w-max gap-3 p-1">
          {tabs.map((tab) => {
            const Icon = tab.icon;
            const isActive = activeTab === tab.id;
            return (
              <button
                type="button"
                key={tab.id}
                onClick={() => handleTabClick(tab.id)}
                className={cn(
                  "group relative flex flex-col items-start gap-1 rounded-2xl border px-5 py-4 text-left transition-all duration-300",
                  "min-w-[160px] md:min-w-[200px]",
                  isActive
                    ? "border-primary bg-primary/5 shadow-[0_0_20px_-10px_rgba(var(--primary),0.3)] ring-1 ring-primary/20"
                    : "border-border bg-background hover:border-primary/30 hover:bg-muted/30"
                )}
              >
                <div className={cn(
                  "mb-2 rounded-lg p-2 transition-colors",
                  isActive ? "bg-primary text-primary-foreground" : "bg-muted text-muted-foreground group-hover:bg-primary/10 group-hover:text-primary"
                )}>
                  <Icon size={24} strokeWidth={2} />
                </div>
                <span className={cn("font-bold text-sm", isActive ? "text-primary" : "text-foreground")}>
                  {tab.label}
                </span>
                {tab.featured && (
                  <span className="inline-flex items-center rounded-full bg-emerald-500 px-2.5 py-1 text-[10px] font-black uppercase tracking-[0.18em] text-white shadow-sm">
                  {t.recommendedLabel}
                  </span>
                )}
                <span className="text-sm font-medium text-muted-foreground uppercase tracking-wider">
                  {tab.sub}
                </span>

                {isActive && (
                  <div className="absolute inset-x-0 -bottom-[17px] hidden sm:flex justify-center">
                    <div className="h-[2px] w-12 rounded-t-full bg-primary"></div>
                  </div>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {}
      <div
        key={activeTab}
        className="mt-8 min-h-[400px] animate-in fade-in slide-in-from-bottom-2 duration-500"
      >

        {}
        {activeTab === 'online' && (
          <div className="space-y-8">
            <div className="grid gap-8 lg:grid-cols-2">
              <div className="space-y-6">
                <div className="flex items-center gap-3">
                  <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-slate-900 text-slate-100 dark:bg-slate-800">
                    <Terminal size={20} />
                  </div>
                  <h2 className="text-xl font-bold">{t.install.unix}</h2>
                </div>
                <div className="space-y-4">
                  <div className="p-4 rounded-xl border bg-muted/10 text-sm leading-relaxed mb-2">
                     <p className="flex items-center gap-2 font-bold text-primary">
                        <Info size={16} />
                         {t.online.unixIntro}
                      </p>
                      <p className="mt-2 text-sm text-muted-foreground leading-relaxed">
                        {t.online.unixDesc}
                       </p>
                    </div>
                    <InstallCommandBlock title={t.stable} command={unixInstallCommand} copyLabel={t.copyLabel} copiedLabel={t.copiedLabel} />
                    <InstallCommandBlock title={t.install.unixPre} command={unixPreInstallCommand} copyLabel={t.copyLabel} copiedLabel={t.copiedLabel} />
                </div>
              </div>

              <div className="space-y-6">
                <div className="flex items-center gap-3">
                  <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-blue-600 text-white">
                    <Monitor size={20} />
                  </div>
                  <h2 className="text-xl font-bold">{t.install.windows}</h2>
                </div>
                <div className="space-y-4">
                  <div className="p-4 rounded-xl border bg-muted/10 text-sm leading-relaxed mb-2">
                    <p className="flex items-center gap-2 font-bold text-primary">
                      <Info size={16} />
                      {t.online.windowsIntro}
                    </p>
                    <p className="mt-2 text-sm text-muted-foreground leading-relaxed">
                      {t.online.windowsDesc}
                    </p>
                  </div>
                  <InstallCommandBlock title={t.stable} command={windowsInstallCommand} copyLabel={t.copyLabel} copiedLabel={t.copiedLabel} />
                  <InstallCommandBlock title={t.install.windowsPre} command={windowsPreInstallCommand} copyLabel={t.copyLabel} copiedLabel={t.copiedLabel} />

                  <div className="p-6 rounded-2xl border bg-muted/20">
                    <div className="mb-4 rounded-2xl border border-dashed border-border bg-muted/5 p-6 text-center">
                      <div className="mb-4 flex justify-center text-blue-500/40">
                        <LayoutGrid size={40} />
                      </div>
                      <h3 className="font-bold text-lg mb-2">{t.online.desktopRecommendedTitle}</h3>
                      <p className="text-sm text-muted-foreground leading-relaxed mb-6">
                        {t.online.desktopRecommendedDesc}
                      </p>
                      <button
                        type="button"
                        onClick={() => handleTabClick('desktop')}
                        className="inline-flex items-center gap-2 px-6 py-2.5 bg-primary text-white rounded-xl font-bold text-sm shadow-lg shadow-primary/20 hover:bg-primary/90 transition-all"
                      >
                        {t.online.desktopRecommendedCta}
                        <ChevronRight size={16} />
                      </button>
                    </div>

                     <h4 className="font-bold flex items-center gap-2 mb-3">
                        <Server size={18} className="text-primary" />
                        {t.online.manualGuide}
                     </h4>
                     <p className="text-sm text-muted-foreground leading-relaxed mb-4">
                       {t.online.noScriptGuide}
                     </p>
                     <div className="space-y-3 pt-2 border-t border-border/50">
                        <p className="text-sm font-medium">
                          {t.service.note}
                        </p>
                        <a
                          href={serviceGuideUrl}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="inline-flex items-center gap-1.5 text-primary font-bold text-sm hover:underline"
                        >
                          {t.service.link}
                        </a>
                     </div>
                  </div>
                </div>
              </div>
            </div>

            {}
            <div className="rounded-3xl border border-primary/20 bg-primary/5 p-8">
              <div className="flex flex-col md:flex-row items-start md:items-center gap-6">
                <div className="rounded-2xl bg-[#CB3837]/10 p-4 text-[#CB3837] shrink-0">
                  <svg xmlns="http://www.w3.org/2000/svg" width="40" height="40" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true"><path d="M1.763 0C.786 0 0 .786 0 1.763v20.474C0 23.214.786 24 1.763 24h20.474c.977 0 1.763-.786 1.763-1.763V1.763C24 .786 23.214 0 22.237 0zM5.13 5.323l13.837.019-.009 13.836h-3.464l.01-10.382h-3.456L12.04 19.17H5.113z"/></svg>
                </div>
                <div className="flex-1">
                  <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                    <div>
                      <h3 className="text-2xl font-bold">{t.packageManagersTitle}</h3>
                       <p className="mt-2 text-muted-foreground leading-relaxed">
                        {t.packageManagersDesc}
                       </p>
                     </div>
                     <div className="flex flex-wrap gap-2">
                       <a href="https://www.npmjs.com/package/fileuni" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-2 rounded-full border border-primary/20 bg-primary/10 px-4 py-1.5 text-sm font-black text-primary hover:bg-primary/20 transition-colors shrink-0">
                        <ExternalLink size={14} /> npm CLI
                      </a>
                      <a href="https://www.npmjs.com/package/fileuni-gui" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-2 rounded-full border border-primary/20 bg-primary/10 px-4 py-1.5 text-sm font-black text-primary hover:bg-primary/20 transition-colors shrink-0">
                        <ExternalLink size={14} /> npm GUI
                      </a>
                      <a href="https://github.com/FileUni/homebrew-fileuni" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-2 rounded-full border border-primary/20 bg-primary/10 px-4 py-1.5 text-sm font-black text-primary hover:bg-primary/20 transition-colors shrink-0">
                        <ExternalLink size={14} /> Homebrew
                      </a>
                      <a href="https://github.com/FileUni/scoop-fileuni" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-2 rounded-full border border-primary/20 bg-primary/10 px-4 py-1.5 text-sm font-black text-primary hover:bg-primary/20 transition-colors shrink-0">
                        <ExternalLink size={14} /> Scoop
                      </a>
                      <a href="https://github.com/FileUni/nixpkgs-fileuni" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-2 rounded-full border border-primary/20 bg-primary/10 px-4 py-1.5 text-sm font-black text-primary hover:bg-primary/20 transition-colors shrink-0">
                        <ExternalLink size={14} /> Nix
                      </a>
                    </div>
                  </div>
                </div>
              </div>

              <div className="mt-6 grid gap-4 md:grid-cols-2 lg:grid-cols-3 xl:grid-cols-4">
                {packageManagerCommands.map((item) => (
                  <div key={`${item.title}-${item.command}`} className="space-y-3">
                    <InstallCommandBlock
                      title={item.title}
                      command={item.command}
                      copyLabel={t.copyLabel}
                      copiedLabel={t.copiedLabel}
                    />
                    <p className="text-xs text-muted-foreground px-1">
                      {item.note}
                    </p>
                  </div>
                ))}
              </div>
            </div>
          </div>
        )}

        {}
        {activeTab === 'desktop' && (
          <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {desktopTargets.map((target) => (
                <ReleaseCard
                  key={target.id}
                  title={target.name}
                  note={target.note}
                  targetId={target.id}
                  catalog={catalog}
                  t={t}
                />
            ))}
          </div>
        )}

        {}
        {activeTab === 'app' && (
          <div className="space-y-6">
            <div className="p-4 rounded-xl border border-primary/20 bg-primary/5 text-sm font-medium leading-relaxed flex items-start gap-3">
              <Info size={18} className="text-primary shrink-0 mt-0.5" />
              <p>{t.app.note}</p>
            </div>
            <div className="rounded-2xl border border-border bg-muted/20 p-6">
              <div className="mb-4 flex items-center gap-2">
                <Info size={18} className="text-primary" />
                <h3 className="text-lg font-bold">{t.app.installTitle}</h3>
              </div>
              <div className="grid gap-4 lg:grid-cols-3">
                <div className="rounded-xl border border-border bg-background/70 p-4">
                  <div className="mb-2 text-sm font-black uppercase tracking-wider text-primary">{t.app.androidTitle}</div>
                  <p className="text-sm leading-relaxed text-muted-foreground">{t.app.androidNote}</p>
                </div>
                <div className="rounded-xl border border-border bg-background/70 p-4">
                  <div className="mb-2 text-sm font-black uppercase tracking-wider text-primary">{t.app.iosTitle}</div>
                  <p className="text-sm leading-relaxed text-muted-foreground">{t.app.iosNote}</p>
                </div>
                <div className="rounded-xl border border-border bg-background/70 p-4">
                  <div className="mb-2 text-sm font-black uppercase tracking-wider text-primary">{t.app.distributionTitle}</div>
                  <p className="text-sm leading-relaxed text-muted-foreground">{t.app.distributionNote}</p>
                </div>
              </div>
            </div>
            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {appTargets.map((target) => (
                <ReleaseCard
                  key={target.id}
                  title={target.name}
                  note={target.note}
                  targetId={target.id}
                  catalog={catalog}
                  {...(target.isRecommended !== undefined ? { isRecommended: target.isRecommended } : {})}
                  t={t}
                />
              ))}
            </div>
          </div>
        )}

        {}
        {activeTab === 'cli' && (
          <div className="space-y-8">
            <div className="rounded-2xl border border-emerald-500/20 bg-emerald-500/5 p-5">
              <div className="mb-2 inline-flex items-center rounded-full bg-emerald-500 px-3 py-1 text-[10px] font-black uppercase tracking-[0.18em] text-white">
                {t.service.recommendedTitle}
              </div>
              <p className="text-sm font-medium leading-relaxed text-muted-foreground">
                {t.service.recommendedNote}
              </p>
            </div>

            {}
            <div className="flex flex-wrap gap-3 border-b border-border pb-6">
              {cliOsTabs.map((os) => {
                const Icon = os.icon;
                const isActive = activeCliOs === os.id;
                return (
                  <button
                    type="button"
                    key={os.id}
                    onClick={() => handleSubTabClick(os.id)}
                    className={cn(
                      "flex items-center gap-2.5 rounded-2xl px-6 py-3.5 text-base font-black transition-all duration-200",
                      isActive
                        ? "bg-primary text-primary-foreground shadow-md scale-[1.02] ring-2 ring-primary/20"
                        : "bg-muted/50 text-muted-foreground hover:bg-primary/10 hover:text-primary hover:scale-[1.02]"
                    )}
                  >
                    <Icon size={20} strokeWidth={2.5} />
                    {os.label}
                  </button>
                );
              })}
            </div>

            {activeCliOs === 'android' && (
              <div className="p-4 rounded-xl bg-amber-500/10 border border-amber-500/20 text-amber-700 dark:text-amber-400 text-sm font-bold flex items-center gap-2 mb-2">
                <Bot size={18} />
                {t.app.warning}
              </div>
            )}

            {activeCliOs === 'linux' && (
              <div className="rounded-2xl border border-primary/20 bg-primary/5 p-5">
                <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
                  <div>
                    <h3 className="text-base font-bold">{t.service.guideTitle}</h3>
                    <p className="mt-1 text-sm text-muted-foreground">{t.service.guideNote}</p>
                  </div>
                  <a
                    href={serviceGuideUrl}
                    target="_blank"
                    rel="noopener noreferrer"
                    className="inline-flex items-center gap-1.5 text-sm font-bold text-primary hover:underline"
                  >
                    {t.service.link}
                  </a>
                </div>
              </div>
            )}

            {activeCliOs === 'openwrt' && (
              <div className="space-y-5">
                <div className="rounded-2xl border border-primary/20 bg-primary/5 p-5 space-y-4">
                  <div>
                    <h3 className="text-base font-bold">{t.openwrt.notesTitle}</h3>
                    <p className="mt-1 text-sm text-muted-foreground leading-relaxed">
                      {t.openwrt.notesDesc}
                    </p>
                  </div>
                  <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
                    <div className="space-y-3 rounded-2xl border border-border bg-background/70 p-4">
                      <div>
                        <h4 className="text-sm font-black uppercase tracking-[0.18em] text-primary">{t.openwrt.oneLineTitle}</h4>
                        <p className="mt-2 text-sm text-muted-foreground leading-relaxed">
                          {t.openwrt.oneLineDesc}
                        </p>
                      </div>
                      <InstallCommandBlock title={t.openwrt.cliOnlyTitle} command={openwrtCliInstallCommand} copyLabel={t.copyLabel} copiedLabel={t.copiedLabel} />
                      <p className="text-xs leading-relaxed text-muted-foreground">
                        {t.openwrt.cliOnlyNote}
                      </p>
                      <InstallCommandBlock title={t.openwrt.cliLuciTitle} command={openwrtLuciInstallCommand} copyLabel={t.copyLabel} copiedLabel={t.copiedLabel} />
                      <p className="text-xs leading-relaxed text-muted-foreground">
                        {t.openwrt.cliLuciNote}
                      </p>
                    </div>
                    <div className="space-y-3 rounded-2xl border border-border bg-background/70 p-4">
                      <p className="text-sm text-muted-foreground leading-relaxed">
                        {t.openwrt.manualIntro1}
                      </p>
                      <p className="text-sm text-muted-foreground leading-relaxed">
                        {t.openwrt.manualIntro2}
                      </p>
                      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between pt-1">
                        <p className="text-sm text-muted-foreground leading-relaxed">
                          {t.openwrt.releasePrompt}
                        </p>
                        <a
                          href={catalog.releasesUrl}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="inline-flex items-center gap-1.5 text-sm font-bold text-primary hover:underline shrink-0"
                        >
                          {t.openwrt.releaseCta}
                          <ChevronRight size={16} />
                        </a>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            )}

            {activeCliOs === 'ikuai' && (
              <div className="space-y-5">
                <div className="rounded-2xl border border-primary/20 bg-primary/5 p-5 space-y-4">
                  <div>
                    <h3 className="text-base font-bold">{t.ikuai.notesTitle}</h3>
                    <p className="mt-1 text-sm text-muted-foreground leading-relaxed">
                      {t.ikuai.notesDesc}
                    </p>
                  </div>
                  <div className="grid gap-4 xl:grid-cols-[minmax(0,1fr)_minmax(0,1fr)]">
                    <div className="space-y-3 rounded-2xl border border-border bg-background/70 p-4">
                      <div>
                        <h4 className="text-sm font-black uppercase tracking-[0.18em] text-primary">{t.ikuai.installFlowTitle}</h4>
                        <p className="mt-2 text-sm text-muted-foreground leading-relaxed">
                          {t.ikuai.installFlowDesc}
                        </p>
                      </div>
                      <div className="space-y-3">
                        {ikuaiInstallSteps.map((step, index) => (
                          <div key={step} className="flex items-start gap-3 rounded-xl border border-border bg-muted/20 p-3">
                            <span className="mt-0.5 inline-flex h-6 w-6 shrink-0 items-center justify-center rounded-full bg-primary text-xs font-black text-primary-foreground">
                              {index + 1}
                            </span>
                            <p className="text-sm leading-relaxed text-muted-foreground">{step}</p>
                          </div>
                        ))}
                      </div>
                    </div>
                    <div className="space-y-3 rounded-2xl border border-border bg-background/70 p-4">
                      <div>
                        <h4 className="text-sm font-black uppercase tracking-[0.18em] text-primary">{t.ikuai.accessTitle}</h4>
                        <p className="mt-2 text-sm text-muted-foreground leading-relaxed">
                          {t.ikuai.accessDesc}
                        </p>
                      </div>
                      <p className="text-sm text-muted-foreground leading-relaxed">
                        {t.ikuai.manualIntro}
                      </p>
                      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between pt-1">
                        <p className="text-sm text-muted-foreground leading-relaxed">
                          {t.ikuai.releasePrompt}
                        </p>
                        <a
                          href={catalog.releasesUrl}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="inline-flex items-center gap-1.5 text-sm font-bold text-primary hover:underline shrink-0"
                        >
                          {t.ikuai.releaseCta}
                          <ChevronRight size={16} />
                        </a>
                      </div>
                    </div>
                  </div>
                </div>
              </div>
            )}

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              {serverTargets
                .filter((t) => t.group === activeCliOs)
                .map((target) => (
                  <ReleaseCard
                    key={target.id}
                    title={target.name}
                    note={target.note}
                    targetId={target.id}
                    catalog={catalog}
                    t={t}
                  />
                ))}
            </div>
          </div>
        )}

        {}
        {activeTab === 'docker' && (
          <div className="grid gap-8">
            <div className="rounded-3xl border border-primary/20 bg-primary/5 p-8">
              <div className="flex flex-col md:flex-row items-start md:items-center gap-6">
                <div className="rounded-2xl bg-primary/10 p-4 text-primary shrink-0">
                  <Box size={40} />
                </div>
                <div className="flex-1">
                  <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                    <h3 className="text-2xl font-bold">{t.docker.hubTitle}</h3>
                    <a href="https://hub.docker.com/r/fileuni/fileuni" target="_blank" rel="noopener noreferrer" className="inline-flex items-center gap-2 rounded-full border border-primary/20 bg-primary/10 px-4 py-1.5 text-sm font-black text-primary hover:bg-primary/20 transition-colors">
                      <ExternalLink size={14} /> hub.docker.com
                    </a>
                  </div>
                  <p className="mt-3 text-muted-foreground leading-relaxed">
                      {t.docker.hubDesc}
                  </p>
                </div>
              </div>
            </div>

            <div className="grid gap-6 lg:grid-cols-3">
              <div className="rounded-2xl border bg-card p-6 shadow-sm">
                <div className="flex items-center gap-2 mb-4">
                  <span className="h-2 w-2 rounded-full bg-emerald-500"></span>
                  <h4 className="font-black text-sm uppercase tracking-wider">{t.docker.alpineTitle}</h4>
                </div>
                <code className="text-primary font-mono text-sm block mb-3">:alpine</code>
                <p className="text-sm text-muted-foreground leading-relaxed">
                    {t.docker.alpineDesc}
                </p>
              </div>

              <div className="rounded-2xl border bg-card p-6 shadow-sm">
                <div className="flex items-center gap-2 mb-4">
                  <span className="h-2 w-2 rounded-full bg-blue-500"></span>
                  <h4 className="font-black text-sm uppercase tracking-wider">{t.docker.alpineUpxTitle}</h4>
                </div>
                <code className="text-primary font-mono text-sm block mb-3">:alpine-upx</code>
                <p className="text-sm text-muted-foreground leading-relaxed">
                    {t.docker.alpineUpxDesc}
                </p>
              </div>

              <div className="rounded-2xl border bg-card p-6 shadow-sm">
                <div className="flex items-center gap-2 mb-4">
                  <span className="h-2 w-2 rounded-full bg-amber-500"></span>
                  <h4 className="font-black text-sm uppercase tracking-wider">{t.docker.debianTitle}</h4>
                </div>
                <code className="text-primary font-mono text-sm block mb-3">:debian</code>
                <p className="text-sm text-muted-foreground leading-relaxed">
                    {t.docker.debianDesc}
                </p>
              </div>
            </div>

            <div className="space-y-8">
              <div className="space-y-6">
                <div className="flex items-center gap-3">
                  <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-slate-900 text-white dark:bg-slate-800">
                    <Terminal size={16} />
                  </div>
                  <h3 className="text-lg font-bold">{t.docker.runTitle}</h3>
                </div>

                <div className="p-6 rounded-2xl border bg-muted/20">
                  <p className="text-sm font-bold mb-4 flex items-center gap-2">
                    <Info size={16} className="text-primary" />
                    {t.docker.runDesc}
                  </p>
                  <InstallCommandBlock
                    title={t.docker.singleLineTitle}
                    command={dockerRunCommand}
                    copyLabel={t.copyLabel}
                    copiedLabel={t.copiedLabel}
                  />
                </div>
              </div>

              <div className="space-y-6">
                <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
                  <div className="flex items-center gap-3">
                    <div className="flex h-8 w-8 items-center justify-center rounded-lg bg-blue-600 text-white">
                      <LayoutGrid size={16} />
                    </div>
                  <h3 className="text-lg font-bold">{t.docker.composeTitle}</h3>
                  </div>

                  <div className="flex p-1 bg-muted rounded-xl border">
                    <button
                      type="button"
                      onClick={() => setDockerComposeType('standalone')}
                      className={cn(
                        "px-4 py-1.5 text-sm font-bold rounded-lg transition-all",
                        dockerComposeType === 'standalone' ? "bg-card text-primary shadow-sm" : "text-muted-foreground hover:text-foreground"
                      )}
                    >
                      {t.docker.standalone}
                    </button>
                    <button
                      type="button"
                      onClick={() => setDockerComposeType('fullstack')}
                      className={cn(
                        "px-4 py-1.5 text-sm font-bold rounded-lg transition-all",
                        dockerComposeType === 'fullstack' ? "bg-card text-primary shadow-sm" : "text-muted-foreground hover:text-foreground"
                      )}
                    >
                      {t.docker.fullstack}
                    </button>
                  </div>
                </div>

                <div className="p-6 rounded-2xl border bg-muted/20">
                  <InstallCommandBlock
                    title="docker-compose.yml"
                    command={dockerComposeType === 'standalone' ? composeStandalone : composeFullStack}
                    copyLabel={t.copyLabel}
                    copiedLabel={t.copiedLabel}
                  />
                  {dockerComposeType === 'fullstack' && (
                    <p className="mt-4 text-sm text-muted-foreground leading-relaxed italic">
                      {t.docker.fullstackNote}
                    </p>
                  )}
                </div>
              </div>
            </div>
          </div>
        )}

        {}
        {activeTab === 'pve' && (
          <div className="grid gap-6">
            <div className="rounded-3xl border border-primary/20 bg-primary/5 p-8">
              <div className="flex flex-col md:flex-row items-start md:items-center gap-6">
                <div className="rounded-2xl bg-primary/10 p-4 text-primary">
                  <HardDrive size={40} />
                </div>
                <div className="flex-1">
                  <h3 className="text-2xl font-bold">{t.pve.title}</h3>
                  <p className="mt-2 text-muted-foreground leading-relaxed">
                    {t.pve.desc}
                  </p>
                  <p className="mt-3 text-xs text-muted-foreground font-mono opacity-60">
                    {t.pve.ref}
                  </p>
                </div>
              </div>
            </div>

            <div className="grid gap-4 sm:grid-cols-2 lg:grid-cols-3">
              <ReleaseCard
                title="Debian CT Template"
                note="LXC / CT"
                targetId="cli-linux-pve-ct-debian"
                catalog={catalog}
                t={t}
              />
            </div>

            <div className="mt-4 p-6 rounded-2xl border bg-muted/20">
               <h4 className="font-bold flex items-center gap-2 mb-3">
                  <Info size={16} className="text-primary" />
                  {t.pve.howToUse}
                </h4>
               <ol className="list-decimal list-inside space-y-2 text-sm text-muted-foreground leading-relaxed">
                  <li>{t.pve.steps[0]}</li>
                  <li>{t.pve.steps[1]}</li>
                  <li>{t.pve.steps[2]}</li>
                  <li>{t.pve.steps[3]}</li>
               </ol>
            </div>
          </div>
        )}
      </div>
    </div>
  );
}
