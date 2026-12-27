import { cp, mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { spawn } from 'node:child_process';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(__dirname, '..');
const buildRoot = path.join(projectRoot, '.build');
const frontendSourceRoot = path.join(buildRoot, 'frontends-src');
const outputRoot = path.join(buildRoot, 'assets');
const syncedTypesRoot = path.join(projectRoot, '.synced-frontends-types');
const githubRepo = 'https://github.com/FileUni/frontends';

const frontendSourceMode = process.env.OFFICIALDEMO_FRONTENDS_SOURCE ?? 'github-main';
const frontendRef = process.env.OFFICIALDEMO_FRONTENDS_REF ?? 'main';
const localFrontendPath = process.env.OFFICIALDEMO_FRONTENDS_LOCAL_PATH
  ?? path.resolve(projectRoot, '../frontends');

const run = (command, args, cwd) => {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, {
      cwd,
      stdio: 'inherit',
      env: process.env,
    });

    child.on('exit', (code) => {
      if (code === 0) {
        resolve();
        return;
      }
      reject(new Error(`${command} ${args.join(' ')} failed with code ${code ?? -1}`));
    });
  });
};

const ensureBuildRoot = async () => {
  await mkdir(buildRoot, { recursive: true });
};

const prepareGithubFrontend = async (mode) => {
  await ensureBuildRoot();
  await rm(frontendSourceRoot, { recursive: true, force: true });

  if (mode === 'github-main') {
    await run('git', ['clone', '--depth', '1', '--branch', 'main', githubRepo, frontendSourceRoot], projectRoot);
    return frontendSourceRoot;
  }

  await run('git', ['clone', githubRepo, frontendSourceRoot], projectRoot);
  await run('git', ['checkout', frontendRef], frontendSourceRoot);
  return frontendSourceRoot;
};

const syncTypes = async (frontendRoot) => {
  await rm(syncedTypesRoot, { recursive: true, force: true });
  await mkdir(syncedTypesRoot, { recursive: true });
  await cp(path.join(frontendRoot, 'src/types/api.ts'), path.join(syncedTypesRoot, 'api.ts'));
  await cp(path.join(frontendRoot, 'src/types/aplayer.d.ts'), path.join(syncedTypesRoot, 'aplayer.d.ts'));
};

const rewriteSharedDependencyForRemoteBuild = async (frontendRoot) => {
  const packageJsonPath = path.join(frontendRoot, 'package.json');
  const packageJson = JSON.parse(await readFile(packageJsonPath, 'utf8'));
  if (packageJson.dependencies?.['@fileuni/ts-shared'] === 'file:../ts_shared') {
    packageJson.dependencies['@fileuni/ts-shared'] = 'github:FileUni/ts_shared#main';
    await writeFile(packageJsonPath, `${JSON.stringify(packageJson, null, 2)}\n`);
  }
  await rm(path.join(frontendRoot, 'bun.lock'), { force: true });
  await rm(path.join(frontendRoot, 'bun.lockb'), { force: true });
};

const resolveFrontendRoot = async () => {
  if (frontendSourceMode === 'local-workspace') {
    return localFrontendPath;
  }
  if (frontendSourceMode === 'github-main' || frontendSourceMode === 'github-ref') {
    return prepareGithubFrontend(frontendSourceMode);
  }
  throw new Error(`Unsupported OFFICIALDEMO_FRONTENDS_SOURCE: ${frontendSourceMode}`);
};

const build = async () => {
  const frontendRoot = await resolveFrontendRoot();

  console.log(`[OfficialDemo] Using frontends source mode: ${frontendSourceMode}`);
  console.log(`[OfficialDemo] Using frontends source path: ${frontendRoot}`);

  if (frontendSourceMode !== 'local-workspace') {
    await rewriteSharedDependencyForRemoteBuild(frontendRoot);
  }

  await syncTypes(frontendRoot);
  await run('bun', ['install'], frontendRoot);
  await run('bun', ['run', 'build'], frontendRoot);

  await rm(outputRoot, { recursive: true, force: true });
  await mkdir(outputRoot, { recursive: true });
  await cp(path.join(frontendRoot, 'dist'), outputRoot, { recursive: true });
  await cp(path.join(projectRoot, 'public'), outputRoot, { recursive: true });

  console.log(`[OfficialDemo] Runtime assets written to ${outputRoot}`);
};

await build();
