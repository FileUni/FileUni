import { existsSync, readdirSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const projectRoot = path.resolve(scriptDir, '..');
const i18nRoot = path.join(projectRoot, 'src/i18n');

function collectJsonFiles(dir, acc = []) {
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const nextPath = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      collectJsonFiles(nextPath, acc);
      continue;
    }
    if (entry.isFile() && entry.name.endsWith('.json')) {
      acc.push(nextPath);
    }
  }
  return acc;
}

function assert(condition, message) {
  if (!condition) {
    throw new Error(message);
  }
}

function assertString(value, message) {
  assert(typeof value === 'string' && value.length > 0, message);
}

function typeOf(value) {
  if (Array.isArray(value)) return 'array';
  if (value === null) return 'null';
  return typeof value;
}

function extractPlaceholders(value) {
  const placeholders = new Set();
  if (typeof value !== 'string') {
    return placeholders;
  }
  for (const match of value.matchAll(/\{\{\s*([a-zA-Z0-9_.-]+)\s*\}\}/g)) {
    placeholders.add(match[1]);
  }
  for (const match of value.matchAll(/(?<!\{)\{([a-zA-Z0-9_.-]+)\}(?!\})/g)) {
    placeholders.add(match[1]);
  }
  return placeholders;
}

function comparePlaceholders(base, target, where) {
  const baseType = typeOf(base);
  if (baseType === 'array') {
    for (let i = 0; i < base.length; i += 1) {
      comparePlaceholders(base[i], target[i], `${where}[${i}]`);
    }
    return;
  }
  if (baseType === 'object') {
    for (const key of Object.keys(base)) {
      comparePlaceholders(base[key], target[key], `${where}.${key}`);
    }
    return;
  }
  if (baseType !== 'string') {
    return;
  }

  const basePlaceholders = [...extractPlaceholders(base)].sort();
  const targetPlaceholders = [...extractPlaceholders(target)].sort();
  assert(
    basePlaceholders.join('|') === targetPlaceholders.join('|'),
    `${where}: placeholder mismatch\nexpected: ${basePlaceholders.join(', ')}\nactual: ${targetPlaceholders.join(', ')}`,
  );
}

function importLocalModule(relativePath) {
  const absolutePath = path.join(projectRoot, relativePath);
  return import(pathToFileURL(absolutePath).href);
}

const localeJsonFiles = existsSync(i18nRoot) ? collectJsonFiles(i18nRoot) : [];
if (localeJsonFiles.length > 0) {
  const listed = localeJsonFiles
    .map((filePath) => path.relative(projectRoot, filePath))
    .sort()
    .join('\n');
  throw new Error(`legacy locale json files remain:\n${listed}`);
}

const [{ SUPPORTED_LANGS }, shared, auth, user, admin, notFound, demo, homePage, homeSections, downloadTabs, appShell] =
  await Promise.all([
    importLocalModule('src/i18n/routing.ts'),
    importLocalModule('src/i18n/shared.ts'),
    importLocalModule('src/i18n/auth.ts'),
    importLocalModule('src/i18n/user.ts'),
    importLocalModule('src/i18n/admin.ts'),
    importLocalModule('src/i18n/not-found-page.ts'),
    importLocalModule('src/i18n/demo-page.ts'),
    importLocalModule('src/i18n/home-page.ts'),
    importLocalModule('src/i18n/home-sections.ts'),
    importLocalModule('src/i18n/download-tabs.ts'),
    importLocalModule('src/i18n/app-shell.ts'),
  ]);

const adminDashboardBaseKeys = Object.keys(admin.adminDashboardTranslationsEn).sort();
const downloadTabsBase = downloadTabs.getDownloadTabsMessages('en');

for (const lang of SUPPORTED_LANGS) {
  comparePlaceholders(appShell.appShellTranslations.en, appShell.appShellTranslations[lang], `appShell.${lang}`);
  comparePlaceholders(shared.layoutCopy.en, shared.layoutCopy[lang], `layout.${lang}`);
  comparePlaceholders(shared.downloadPageCopy.en, shared.downloadPageCopy[lang], `downloadPage.${lang}`);
  comparePlaceholders(shared.updatePageCopy.en, shared.updatePageCopy[lang], `updatePage.${lang}`);
  comparePlaceholders(shared.marketingPageMeta.download.en, shared.marketingPageMeta.download[lang], `marketingMeta.download.${lang}`);
  comparePlaceholders(shared.marketingPageMeta.update.en, shared.marketingPageMeta.update[lang], `marketingMeta.update.${lang}`);
  comparePlaceholders(homePage.homePageCopy.en, homePage.homePageCopy[lang], `homePage.${lang}`);
  comparePlaceholders(homeSections.featuresPageCopy.en, homeSections.featuresPageCopy[lang], `homeSections.${lang}`);
  comparePlaceholders(demo.demoPageCopy.en, demo.demoPageCopy[lang], `demoPage.${lang}`);
  comparePlaceholders(notFound.getNotFoundPageCopy('en'), notFound.getNotFoundPageCopy(lang), `notFound.${lang}`);
  comparePlaceholders(auth.getAuthFormMessages('login-form', 'en'), auth.getAuthFormMessages('login-form', lang), `auth.login.${lang}`);
  comparePlaceholders(auth.getAuthFormMessages('register-form', 'en'), auth.getAuthFormMessages('register-form', lang), `auth.register.${lang}`);
  comparePlaceholders(auth.getAuthFormMessages('forgot-password-form', 'en'), auth.getAuthFormMessages('forgot-password-form', lang), `auth.forgot.${lang}`);
  comparePlaceholders(auth.getAuthFormMessages('reset-password-form', 'en'), auth.getAuthFormMessages('reset-password-form', lang), `auth.reset.${lang}`);
  comparePlaceholders(auth.getAuthFormMessages('bind-email-form', 'en'), auth.getAuthFormMessages('bind-email-form', lang), `auth.bind.${lang}`);
  comparePlaceholders(auth.getAuthStandaloneMessages('en'), auth.getAuthStandaloneMessages(lang), `auth.standalone.${lang}`);
  comparePlaceholders(user.getUserDashboardCopy('en', 'demo'), user.getUserDashboardCopy(lang, 'demo'), `user.dashboard.${lang}`);
  comparePlaceholders(user.getFeedbackDetailCopy('en'), user.getFeedbackDetailCopy(lang), `user.feedbackDetail.${lang}`);
  comparePlaceholders(user.getFeedbackFormMessages('en'), user.getFeedbackFormMessages(lang), `user.feedbackForm.${lang}`);
  comparePlaceholders(user.getImageUploaderMessages('en'), user.getImageUploaderMessages(lang), `user.imageUploader.${lang}`);
  comparePlaceholders(user.getSettingsFormMessages('en'), user.getSettingsFormMessages(lang), `user.settingsForm.${lang}`);
  comparePlaceholders(admin.getAdminDashboardMessages('en'), admin.getAdminDashboardMessages(lang), `admin.dashboard.${lang}`);
  comparePlaceholders(admin.getAdminUserEditMessages('en'), admin.getAdminUserEditMessages(lang), `admin.userEdit.${lang}`);
  comparePlaceholders(downloadTabs.getDownloadTabsMessages('en'), downloadTabs.getDownloadTabsMessages(lang), `downloadTabs.${lang}`);

  assertString(shared.getLocaleCopy(shared.layoutCopy.nav.home, lang), `layout.nav.home missing for ${lang}`);
  assertString(appShell.appShellTranslations[lang]['nav.dashboard'], `appShell.nav.dashboard missing for ${lang}`);
  assertString(shared.getLocaleCopy(shared.downloadPageCopy, lang).title, `downloadPageCopy.title missing for ${lang}`);
  assertString(shared.getLocaleCopy(shared.updatePageCopy, lang).title, `updatePageCopy.title missing for ${lang}`);
  assertString(shared.marketingPageMeta.download[lang].title, `marketingPageMeta.download.title missing for ${lang}`);
  assertString(shared.marketingPageMeta.update[lang].title, `marketingPageMeta.update.title missing for ${lang}`);
  assertString(homePage.homePageCopy[lang].metaTitle, `homePageCopy.metaTitle missing for ${lang}`);
  assertString(homeSections.featuresPageCopy[lang].hero.badge, `featuresPageCopy.hero.badge missing for ${lang}`);
  assertString(demo.getDemoPageCopy(lang).heroTitle, `demoPageCopy.heroTitle missing for ${lang}`);
  assertString(notFound.getNotFoundPageCopy(lang).title, `notFoundPage.title missing for ${lang}`);

  assertString(auth.getAuthFormMessages('login-form', lang).login, `login-form.login missing for ${lang}`);
  assertString(auth.getAuthFormMessages('register-form', lang).register, `register-form.register missing for ${lang}`);
  assertString(auth.getAuthFormMessages('forgot-password-form', lang).title, `forgot-password-form.title missing for ${lang}`);
  assertString(auth.getAuthFormMessages('reset-password-form', lang).title, `reset-password-form.title missing for ${lang}`);
  assertString(auth.getAuthFormMessages('bind-email-form', lang).title, `bind-email-form.title missing for ${lang}`);
  assertString(auth.getAuthStandaloneMessages(lang).login.title, `auth-standalone.login.title missing for ${lang}`);

  assertString(user.getUserDashboardCopy(lang, 'demo').welcome, `userDashboard.welcome missing for ${lang}`);
  assertString(user.getFeedbackDetailCopy(lang).backToList, `feedbackDetail.backToList missing for ${lang}`);
  assertString(user.getFeedbackFormMessages(lang).title, `feedbackForm.title missing for ${lang}`);
  assertString(user.getImageUploaderMessages(lang).upload, `imageUploader.upload missing for ${lang}`);
  assertString(user.getSettingsFormMessages(lang).title, `settingsForm.title missing for ${lang}`);

  const adminMessages = admin.getAdminDashboardMessages(lang);
  const adminKeys = Object.keys(adminMessages).sort();
  assert(
    adminKeys.join('|') === adminDashboardBaseKeys.join('|'),
    `adminDashboard key mismatch for ${lang}`,
  );
  assertString(admin.getAdminUserEditMessages(lang).updateEmail, `adminUserEdit.updateEmail missing for ${lang}`);

  const tabMessages = downloadTabs.getDownloadTabsMessages(lang);
  assertString(tabMessages.copyLabel, `downloadTabs.copyLabel missing for ${lang}`);
  assertString(tabMessages.tabs.desktop.label, `downloadTabs.tabs.desktop.label missing for ${lang}`);
  assertString(tabMessages.online.unixIntro, `downloadTabs.online.unixIntro missing for ${lang}`);
  assertString(tabMessages.docker.hubTitle, `downloadTabs.docker.hubTitle missing for ${lang}`);
  assertString(tabMessages.pve.title, `downloadTabs.pve.title missing for ${lang}`);
}

assertString(downloadTabsBase.recommendedLabel, 'downloadTabs base recommendedLabel missing');

console.log('i18n module check passed.');
