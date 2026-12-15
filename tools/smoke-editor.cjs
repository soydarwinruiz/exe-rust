// SPDX-License-Identifier: AGPL-3.0-or-later
// Exercise the actual installed WebView2. CDP is enabled only in the disposable CI runner.
const { chromium } = require('playwright-core');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

async function connect() {
    const deadline = Date.now() + 90000;
    let lastError;
    while (Date.now() < deadline) {
        try { return await chromium.connectOverCDP('http://127.0.0.1:9222', { timeout: 4000 }); }
        catch (e) { lastError = e; await new Promise(r => setTimeout(r, 1000)); }
    }
    throw lastError || new Error('WebView2 debugging endpoint was not ready');
}

async function ready(page) {
    await page.waitForFunction(() => {
        const app = window.eXeLearning?.app;
        return app?.project?._yjsBridge?.documentManager?._initialized === true
            && app?.capabilities?.storage?.remote === false
            && document.querySelector('#load-screen-main')?.getAttribute('data-visible') === 'false'
            && !document.querySelector('#import-progress-overlay');
    }, undefined, { timeout: 120000 });
}
async function openProject(page, file) {
    await page.locator('#dropdownFile').click();
    const chooserPromise = page.waitForEvent('filechooser', { timeout: 15000 });
    await page.locator('#navbar-button-open-offline').click();
    const chooser = await chooserPromise;
    await chooser.setFiles(file);
    const modal = page.locator('#modalSessionLogout');
    if (await modal.waitFor({ state: 'visible', timeout: 4000 }).then(() => true, () => false)) {
        await modal.locator('button.session-logout-without-save').click();
        await modal.waitFor({ state: 'hidden', timeout: 10000 });
    }
    await ready(page);
}
async function main() {
    const result = path.resolve(process.argv[2] || 'roundtrip.elpx');
    const marker = 'EXE-RUST-WEBVIEW-ROUNDTRIP-20261215';
    const browser = await connect();
    let page;
    try {
        const context = browser.contexts()[0];
        assert(context, 'Missing WebView2 context');
        const deadline = Date.now() + 30000;
        while (!page && Date.now() < deadline) {
            page = context.pages().find(p => /^https?:\/\/tauri\.localhost/.test(p.url()) || p.url().startsWith('tauri://'));
            if (!page) await new Promise(r => setTimeout(r, 500));
        }
        assert(page, 'No packaged editor page');
        page.on('pageerror', e => console.error('[editor page error]', e.message));
        await ready(page);
        console.log('PASS: packaged editor ready');
        assert.equal(await page.evaluate(() => typeof window.electronAPI), 'undefined');
        assert.equal(await page.evaluate(() => typeof window.__TAURI__), 'undefined');
        await page.evaluate(name => {
            const b = window.eXeLearning.app.project._yjsBridge;
            b.documentManager.getMetadata().set('author', name);
            const page = b.structureBinding.addPage(name, null);
            if (!page) throw Error('New page not created');
        }, marker);
        await page.waitForFunction(() => window.eXeLearning.app.project._yjsBridge.documentManager.isDirty === true);
        console.log('PASS: edit marked dirty');
        const downloadPromise = page.waitForEvent('download', { timeout: 90000 });
        await page.locator('#head-top-save-button').click();
        const download = await downloadPromise;
        await download.saveAs(result);
        assert(fs.statSync(result).size > 100, 'ELPX download was empty');
        console.log('PASS: ELPX downloaded');
        await page.waitForFunction(() => window.eXeLearning.app.project._yjsBridge.documentManager.isDirty === false, undefined, { timeout: 30000 });
        await page.evaluate(() => window.eXeLearning.app.project._yjsBridge.documentManager.getMetadata().set('author', 'NOT THE SAVED AUTHOR'));
        await openProject(page, result);
        await page.waitForFunction(name => {
            const manager = window.eXeLearning?.app?.project?._yjsBridge?.documentManager;
            return manager?.getMetadata()?.get('author') === name;
        }, marker, { timeout: 90000 });
        await ready(page);
        const nav = await page.evaluate(() => window.eXeLearning.app.project._yjsBridge.documentManager.getDoc().getArray('navigation').toJSON());
        assert(JSON.stringify(nav).includes(marker), 'New page was not restored');
        console.log('PASS: packaged editor booted, saved ELPX and restored modified author + page through file chooser.');
        await page.screenshot({path: path.join(path.dirname(result),'editor-smoke.png')}).catch(e => console.warn(e.message));
    } catch (e) {
        if (page) await page.screenshot({path: path.join(path.dirname(result),'editor-failure.png')}).catch(() => {});
        throw e;
    } finally {
        await browser.close().catch(() => {});
    }
}
main().catch(e => { console.error(e); process.exitCode = 1; });
