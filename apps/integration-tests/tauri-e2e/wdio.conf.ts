import os from 'node:os';
import http from 'node:http';
import path from 'node:path';
import process from 'node:process';
import { spawn, spawnSync } from 'node:child_process';
import { fileURLToPath } from 'node:url';

const __dirname = fileURLToPath(new URL('.', import.meta.url));
const workspaceRoot = path.resolve(__dirname, '..', '..', '..');
const frontendDir = path.resolve(workspaceRoot, 'frontends');
const runtimeRoot = process.env.FILEUNI_TAURI_E2E_RUNTIME_ROOT
  ? path.resolve(process.env.FILEUNI_TAURI_E2E_RUNTIME_ROOT)
  : path.resolve(__dirname, '.runtime');
const runtimeHome = path.join(runtimeRoot, 'home');
const runtimeConfigHome = process.platform === 'win32'
  ? path.join(runtimeRoot, 'AppData', 'Roaming')
  : path.join(runtimeHome, '.config');
const runtimeDataHome = process.platform === 'win32'
  ? path.join(runtimeRoot, 'AppData', 'Local')
  : path.join(runtimeHome, '.local', 'share');
const defaultRuntimeDir = path.join(runtimeConfigHome, 'fileuni');

const isWindows = process.platform === 'win32';
const tauriBinaryName = isWindows ? 'fileuni-gui.exe' : 'fileuni-gui';
const tauriBinaryCandidates = [
  path.resolve(workspaceRoot, 'target', 'debug', tauriBinaryName),
  path.resolve(workspaceRoot, 'apps', 'gui', 'target', 'debug', tauriBinaryName),
];
const tauriBinaryPath = process.env.FILEUNI_TAURI_E2E_APP
  ? path.resolve(process.env.FILEUNI_TAURI_E2E_APP)
  : tauriBinaryCandidates.find((candidate) => {
      const result = spawnSync(isWindows ? 'cmd' : 'test', isWindows ? ['/C', 'if', 'exist', candidate, 'exit', '0', 'else', 'exit', '1'] : ['-x', candidate], {
        stdio: 'ignore',
        shell: false,
      });
      return result.status === 0;
    }) ?? tauriBinaryCandidates[0];
const tauriCapabilities = [{
  'tauri:options': {
    application: tauriBinaryPath,
  },
}] as const;

let tauriDriverProcess: ReturnType<typeof spawn> | null = null;
let frontendServerProcess: ReturnType<typeof spawn> | null = null;
let shuttingDown = false;

async function waitForWebDriverReady(timeoutMs = 15000): Promise<void> {
  const deadline = Date.now() + timeoutMs;

  while (Date.now() < deadline) {
    const ready = await new Promise<boolean>((resolve) => {
      const request = http.get('http://127.0.0.1:4444/status', (response) => {
        response.resume();
        resolve((response.statusCode ?? 0) >= 200 && (response.statusCode ?? 0) < 500);
      });
      request.on('error', () => resolve(false));
      request.setTimeout(2000, () => {
        request.destroy();
        resolve(false);
      });
    });

    if (ready) {
      return;
    }

    await new Promise((resolve) => setTimeout(resolve, 250));
  }

  throw new Error('tauri-driver did not become ready at http://127.0.0.1:4444 within 15s');
}

function ensureDirectory(dir: string): void {
  spawnSync(isWindows ? 'cmd' : 'mkdir', isWindows ? ['/C', 'mkdir', dir] : ['-p', dir], {
    stdio: 'ignore',
    shell: false,
  });
}

function runOrExit(command: string, args: string[], cwd: string, env?: NodeJS.ProcessEnv): void {
  const result = spawnSync(command, args, {
    cwd,
    env: env ? { ...process.env, ...env } : process.env,
    stdio: 'inherit',
    shell: isWindows,
  });
  if (result.status !== 0) {
    throw new Error(`command failed: ${command} ${args.join(' ')}`);
  }
}

function buildEnv(): NodeJS.ProcessEnv {
  return {
    ...(process.env.RUSTUP_TOOLCHAIN ? { RUSTUP_TOOLCHAIN: process.env.RUSTUP_TOOLCHAIN } : {}),
    HOME: runtimeHome,
    XDG_CONFIG_HOME: runtimeConfigHome,
    XDG_DATA_HOME: runtimeDataHome,
    APPDATA: runtimeConfigHome,
    LOCALAPPDATA: runtimeDataHome,
    FILEUNI_DEV_SYNC_OPENAPI: '0',
    ...(process.platform === 'linux'
      ? {
          GDK_BACKEND: 'x11',
          LIBGL_ALWAYS_SOFTWARE: '1',
          WEBKIT_DISABLE_DMABUF_RENDERER: '1',
          WEBKIT_DISABLE_COMPOSITING_MODE: '1',
          NO_AT_BRIDGE: '1',
        }
      : {}),
  };
}

function prepareRuntimeFixture(): void {
  ensureDirectory(runtimeRoot);
  ensureDirectory(runtimeHome);
  ensureDirectory(runtimeConfigHome);
  ensureDirectory(runtimeDataHome);

  runOrExit('cargo', [
    'run',
    '--locked',
    '-p',
    'fileuni-integration-tests',
    '--bin',
    'fileuni_tauri_runtime_fixture',
    '--',
    defaultRuntimeDir,
  ], workspaceRoot, buildEnv());
}

function buildFrontendAndGui(): void {
  runOrExit('bun', ['install', '--frozen-lockfile'], frontendDir);
  runOrExit('bun', ['run', 'build'], frontendDir, buildEnv());
  runOrExit('cargo', ['build', '--locked', '-p', 'fileuni-gui'], workspaceRoot, buildEnv());
}

function startFrontendServer(): void {
  const command = isWindows ? 'python' : 'python3';
  const args = ['-m', 'http.server', '1420', '--bind', '127.0.0.1', '--directory', path.join(frontendDir, 'dist')];
  frontendServerProcess = spawn(command, args, {
    stdio: ['ignore', 'inherit', 'inherit'],
    env: {
      ...process.env,
      ...buildEnv(),
    },
    shell: false,
  });

  frontendServerProcess.on('error', (error) => {
    console.error('frontend server error:', error);
    process.exit(1);
  });

  frontendServerProcess.on('exit', (code) => {
    if (!shuttingDown && code !== 0) {
      console.error('frontend server exited unexpectedly with code:', code);
      process.exit(1);
    }
  });
}

async function waitForFrontendServerReady(timeoutMs = 30000): Promise<void> {
  const deadline = Date.now() + timeoutMs;

  while (Date.now() < deadline) {
    const ready = await new Promise<boolean>((resolve) => {
      const request = http.get('http://127.0.0.1:1420/', (response) => {
        response.resume();
        resolve((response.statusCode ?? 0) >= 200 && (response.statusCode ?? 0) < 500);
      });
      request.on('error', () => resolve(false));
      request.setTimeout(2000, () => {
        request.destroy();
        resolve(false);
      });
    });

    if (ready) {
      return;
    }

    await new Promise((resolve) => setTimeout(resolve, 250));
  }

  throw new Error('frontend devUrl server did not become ready at http://127.0.0.1:1420 within 30s');
}

function closeFrontendServer(): void {
  frontendServerProcess?.kill();
  frontendServerProcess = null;
}

function closeTauriDriver(): void {
  shuttingDown = true;
  tauriDriverProcess?.kill();
  tauriDriverProcess = null;
  closeFrontendServer();
}

function installShutdownHandlers(): void {
  const cleanup = () => {
    closeTauriDriver();
  };
  process.on('exit', cleanup);
  process.on('SIGINT', cleanup);
  process.on('SIGTERM', cleanup);
  process.on('SIGHUP', cleanup);
}

installShutdownHandlers();

export const config = {
  host: '127.0.0.1',
  port: 4444,
  specs: ['./tests/**/*.spec.ts'],
  maxInstances: 1,
  capabilities: tauriCapabilities,
  reporters: ['spec'],
  framework: 'mocha',
  mochaOpts: {
    ui: 'bdd',
    timeout: 120000,
  },
  onPrepare: async () => {
    prepareRuntimeFixture();
    buildFrontendAndGui();
    startFrontendServer();
    await waitForFrontendServerReady();
  },
  beforeSession: async () => {
    const tauriDriverBinary = process.env.FILEUNI_TAURI_DRIVER
      ?? path.resolve(os.homedir(), '.cargo', 'bin', isWindows ? 'tauri-driver.exe' : 'tauri-driver');

    tauriDriverProcess = spawn(tauriDriverBinary, [], {
      stdio: ['ignore', 'inherit', 'inherit'],
      env: {
        ...process.env,
        ...buildEnv(),
      },
    });

    tauriDriverProcess.on('error', (error) => {
      console.error('tauri-driver error:', error);
      process.exit(1);
    });

    tauriDriverProcess.on('exit', (code) => {
      if (!shuttingDown && code !== 0) {
        console.error('tauri-driver exited unexpectedly with code:', code);
        process.exit(1);
      }
    });

    await waitForWebDriverReady();
  },
  before: async () => {
    await browser.waitUntil(async () => {
      const bodyText = await $('body').getText().catch(() => '');
      if (bodyText.trim().length === 0) {
        return false;
      }

      const bridgeReady = await browser.execute(() => {
        const w = window as unknown as Record<string, unknown>;
        return Boolean(
          w['__TAURI__'] ||
          w['__TAURI_INTERNALS__'] ||
          w['__TAURI_IPC__'] ||
          w['__TAURI_METADATA__'],
        );
      }).catch(() => false);

      return bridgeReady;
    }, {
      timeout: 60000,
      timeoutMsg: 'tauri runtime bridge globals are missing or page stayed blank',
      interval: 250,
    });
  },
  afterSession: () => {
    closeTauriDriver();
  },
};
