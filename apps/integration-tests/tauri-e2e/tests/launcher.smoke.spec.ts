describe('FileUni Tauri launcher smoke', () => {
  async function waitForLauncherSurface() {
    const runtimeProbe = await $('[data-testid="root-app-runtime"]');
    const launcherTitle = await $('[data-testid="launcher-title"]');
    const setupEntry = await $('[data-testid="launcher-setup-entry"]');

    await runtimeProbe.waitForExist({ timeout: 60000 });

    await browser.waitUntil(async () => {
      if (await launcherTitle.isExisting().catch(() => false)) {
        return true;
      }
      return await setupEntry.isExisting().catch(() => false);
    }, { timeout: 60000, timeoutMsg: 'launcher surface did not appear' });

    const runtime = await runtimeProbe.getAttribute('data-runtime');
    expect(runtime).toBe('tauri');

    return {
      hasLauncherTitle: await launcherTitle.isExisting().catch(() => false),
      launcherTitle,
      setupEntry,
    };
  }

  it('renders launcher shell without white screen', async () => {
    const surface = await waitForLauncherSurface();
    expect(surface.hasLauncherTitle || await surface.setupEntry.isExisting()).toBe(true);

    if (surface.hasLauncherTitle) {
      const runtimeDir = await $('[data-testid="launcher-runtime-dir"]');
      await runtimeDir.waitForExist({ timeout: 60000 });

      const serviceStatus = await $('[data-testid="launcher-service-status"]');
      await serviceStatus.waitForExist({ timeout: 60000 });

      const runtimeDirText = await runtimeDir.getText();
      expect(runtimeDirText.trim().length).toBeGreaterThan(0);
      return;
    }

    await surface.setupEntry.waitForExist({ timeout: 60000 });
  });

  it('opens runtime selector from launcher', async () => {
    const surface = await waitForLauncherSurface();
    const modifyButton = surface.hasLauncherTitle
      ? await $('[data-testid="launcher-modify-runtime-dir"]')
      : await $('[data-testid="launcher-setup-customize"]');
    await modifyButton.waitForClickable({ timeout: 60000 });
    await modifyButton.click();

    const selector = await $('[data-testid="launcher-config-selector"]');
    await selector.waitForExist({ timeout: 60000 });

    const input = await $('[data-testid="launcher-runtime-dir-input"]');
    await input.waitForExist({ timeout: 60000 });

    const cancel = await $('[data-testid="launcher-runtime-dir-cancel"]');
    await cancel.click();

    await selector.waitForExist({ reverse: true, timeout: 60000 });
  });

  it('keeps quick actions usable', async () => {
    const surface = await waitForLauncherSurface();
    if (!surface.hasLauncherTitle) {
      const customize = await $('[data-testid="launcher-setup-customize"]');
      await customize.waitForClickable({ timeout: 60000 });
      await customize.click();
    }

    const configMenu = await $('[data-testid="launcher-config-menu"]');
    await configMenu.waitForClickable({ timeout: 60000 });
    await configMenu.click();

    const editConfig = await $('[data-testid="launcher-edit-config"]');
    await editConfig.waitForExist({ timeout: 60000 });

    const openRuntimeDir = await $('[data-testid="launcher-open-runtime-dir"]');
    await openRuntimeDir.waitForExist({ timeout: 60000 });
  });
});
