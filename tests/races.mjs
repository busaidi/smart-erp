import { randomUUID } from 'node:crypto';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { chromium } from 'playwright-core';

// Use a fresh, seeded, disposable company with the same layout as tests/browser.mjs.
const { APP_BASE_PATH: cwd, APP_URL: baseURL, PGDATABASE, DATABASE_URL, SERVER_PORT: port } = process.env;
assert.match(PGDATABASE, /^erp_test_[0-9a-f]{16}$/);
assert.equal(new URL(DATABASE_URL).hostname, '127.0.0.1');
assert.equal(new URL(DATABASE_URL).pathname, '/' + PGDATABASE);
assert.equal(process.env.APP_ENV, 'local');
assert.equal(process.env.SERVER_HOST, '127.0.0.1');
assert.ok(['8098', '8099'].includes(port));
assert.equal(baseURL, 'http://127.0.0.1:' + port);
const probe = createServer();
await new Promise((resolve, reject) =>
    probe.once('error', reject).listen(Number(port), '127.0.0.1', () => probe.close(resolve)),
);
const server = spawn(join(cwd, 'browser-erp.exe'), [], { cwd, stdio: 'inherit' });
const stopped = once(server, 'exit');
let browser;
try {
    browser = await chromium.launch(
        process.platform === 'linux' ? { executablePath: '/usr/bin/chromium' } : { channel: 'chrome' },
    );
    const sessions = await Promise.all(
        [1, 2].map(async () => {
            const page = await browser.newPage({ baseURL });
            await page.goto('/login');
            await page.locator('[name=email]').fill('admin@example.test');
            await page.locator('[name=password]').fill('admin');
            await page.locator('[name=password]').press('Enter');
            await page.waitForURL('**/dashboard');
            return page;
        }),
    );
    const post = async (tab, path, data) =>
        tab.evaluate(
            async ({ path, data }) => {
                const token = document.cookie
                    .split('; ')
                    .find((c) => c.startsWith('XSRF-TOKEN='))
                    .slice('XSRF-TOKEN='.length);
                const result = await fetch(path, {
                    method: 'POST',
                    body: JSON.stringify(data),
                    headers: {
                        'X-XSRF-TOKEN': decodeURIComponent(token),
                        'Content-Type': 'application/json',
                        Accept: 'application/json',
                    },
                });
                return {
                    status: result.status,
                    path: new URL(result.url).pathname,
                    redirect: result.redirected,
                };
            },
            { path, data },
        );
    const read = async (path) =>
        sessions[0].evaluate(async (path) => {
            const response = await fetch(path);
            if (!response.ok) throw new Error(path + ' returned ' + response.status);
            const html = new DOMParser().parseFromString(await response.text(), 'text/html');
            return JSON.parse(html.querySelector('script[data-page="app"]').textContent).props;
        }, path);
    const save = async (path, data) => {
        const response = await post(sessions[0], path, data);
        assert.equal(response.status, 200, path);
        assert.ok(response.redirect, path);
        return response.path;
    };
    const race = async (path, data, loser = 422) => {
        const results = await Promise.all(sessions.map((tab) => post(tab, path, data)));
        assert.deepEqual(
            results.map((r) => r.status).sort((a, b) => a - b),
            [200, loser],
            path,
        );
        assert.equal(results.filter((r) => r.redirect).length, 1, path);
    };
    assert.equal((await read('/inventory')).items.length, 0);
    if (process.argv.includes('--finance')) {
        const page = sessions[0];
        const password = 'Test-only-' + randomUUID();
        await save('/admin/users', {
            name: 'Test accountant',
            email: 'qa@example.test',
            password,
            password_confirmation: password,
            roles: ['admin'],
        });
        const other = await browser.newPage({ baseURL });
        await other.goto('/login');
        await other.locator('[name=email]').fill('qa@example.test');
        await other.locator('[name=password]').fill(password);
        await other.locator('[name=password]').press('Enter');
        await other.waitForURL('**/dashboard');
        const settings = await read('/admin/settings');
        for (const [purpose, kind] of settings.purposes)
            await save('/accounting/accounts', { code: purpose, kind, name: purpose });
        const accounts = (await read('/admin/settings')).accounts;
        for (const [purpose] of settings.purposes)
            await save('/admin/settings/accounts', {
                purpose,
                account_id: accounts.find((a) => a.code === purpose).id,
            });
        await save('/inventory', { name: 'Sample', unit: 'pc', quantity: 10, unit_cost: '0', reorder_level: 0 });
        const inventory_item_id = (await read('/inventory')).items[0].id;
        const opening = '/admin/settings/opening';
        await save(opening, { action: 'prepare', backup_owner: 'QA', evidence: 'QA balances' });
        const review = (await read('/admin/settings')).opening.last.id;
        const approval = { action: 'approve', review, evidence: 'QA activation' };
        assert.equal((await post(page, opening, approval)).status, 422);
        assert.equal((await post(other, opening, approval)).status, 200);
        const treasury = '/accounting/treasury';
        const { today, enabled } = await read(treasury);
        assert.ok(enabled);
        await save('/entities', { name: 'QA buyer', kind: 'customer', payment_days: 30 });
        const entity_id = (await read('/entities')).entities[0].id;
        for (const price of ['40', '50']) {
            if (price === '50') {
                await page.goto('/entities/' + entity_id + '/edit');
                await page.locator('[name=payment_days]').fill('0');
                await page.locator('form[action^="/entities/"] button[type=submit]').click();
                await page.waitForURL('**/entities');
            }
            const url = await save('/sales', { order_number: 'AUTO', entity_id, order_date: today });
            await save(url + '/items', { inventory_item_id, quantity: 1, unit_price: price });
            await save(url + '/status', { status: 'confirmed' });
            const line_id = (await read(url)).items[0].id;
            await save(url + '/documents', { kind: 'invoice', quantity: 1, line_id, expected: 0 });
        }
        await page.goto(treasury);
        const voucher = page.locator('form[action="/accounting/treasury"]');
        await voucher.locator('[name=reference]').fill('QA-60');
        await voucher.locator('[name=entity_id]').selectOption(String(entity_id));
        await voucher.locator('[name=fund]').selectOption('bank');
        await voucher.locator('[name=amount]').fill('60');
        await voucher.locator('[name=description]').fill('Test');
        await voucher.locator('fieldset button').first().click();
        const amounts = voucher.locator('fieldset input');
        assert.equal(await amounts.nth(0).inputValue(), '50.000');
        assert.equal(await amounts.nth(1).inputValue(), '10.000');
        await voucher.locator('fieldset button').nth(1).click();
        assert.equal(await amounts.nth(0).inputValue(), '20.000');
        assert.equal(await amounts.nth(1).inputValue(), '40.000');
        await amounts.nth(0).fill('19');
        await voucher.locator('button:not([type])').last().click();
        await page.locator('[id^=voucher-]').first().waitFor({ timeout: 6000 });
        const result = await read(treasury);
        assert.equal(result.vouchers[0].available, 1);
        assert.deepEqual(
            result.allocations.map((a) => Number(a[2])).sort((a, b) => a - b),
            [19, 40],
        );
        const search = page.locator('main details:has(input[type=date])').first();
        await search.locator('summary').click();
        await search.locator('select').selectOption('bank');
        await search.locator('input:not([type])').fill('QA-60');
        await search.locator('input[type=number]').first().fill('60');
        await search.locator('a[href^="#voucher-"]').waitFor({ timeout: 4000 });
        await search.locator('input[type=number]').first().fill('-60');
        assert.equal(await search.locator('a[href^="#voucher-"]').count(), 0);
        assert.equal((await read(treasury)).matches.length, 0);
        console.log('Independent opening, allocation preview, edits and remaining advance verified');
        await page.goto('/sales/create');
        await page.locator('[data-add]').selectOption(String(inventory_item_id));
        await page.locator('[data-col=price]').fill('3.001');
        await page.getByLabel(/جدول أقساط|Installment schedule/).check();
        const tomorrow = new Date(Date.parse(today) + 86400000).toISOString().slice(0, 10);
        const dates = page.getByLabel(/استحقاق القسط|Installment due/);
        await dates.nth(0).fill(today);
        await dates.nth(1).fill(tomorrow);
        await page.locator('form[action="/sales"] button[type=submit]').click();
        await page.waitForURL(/\/sales\/\d+$/, { timeout: 8000 });
        const sale = new URL(page.url()).pathname;
        const line = (await read(sale)).items[0].id;
        await save(sale + '/status', { status: 'confirmed' });
        await save(sale + '/documents', { kind: 'invoice', quantity: 1, line_id: line, expected: 0 });
        const invoice = (await read(sale)).billing.documents[0];
        assert.deepEqual(
            invoice.installments.map((p) => [p.due, Number(p.amount)]),
            [
                [today, 1.501],
                [tomorrow, 1.5],
            ],
        );
        assert.equal((await read(treasury)).installments.length, 2);
        console.log('Installments created in the order editor and reconciled to the invoice and treasury');
    } else {
        const trial = sessions[0];
        await trial.goto('/inventory');
        const sample = trial.locator('[data-valuation]');
        await sample.locator('summary').click();
        const grid = sample.locator('tbody tr');
        await grid.first().waitFor();
        assert.deepEqual(await grid.nth(0).locator('td').allTextContents(), ['72.000', '12.000', '60.000', '0.000']);
        assert.deepEqual(await grid.nth(1).locator('td').allTextContents(), ['68.000', '11.333', '63.333', '0.000']);
        assert.deepEqual(await grid.nth(2).locator('td').allTextContents(), ['64.000', '14.000', '70.000', '0.000']);
        await sample.locator('[data-trial=standard]').fill('5');
        assert.deepEqual(await grid.nth(3).locator('td').allTextContents(), ['60.000', '10.000', '50.000', '20.000']);
        await sample.locator('[data-trial=transfer]').fill('11');
        await sample.locator('[role=alert]').waitFor();
        await sample.locator('[data-trial=transfer]').fill('5');
        await sample.locator('[data-trial=returned]').fill('12');
        assert.deepEqual(await grid.nth(2).locator('td').allTextContents(), ['64.000', '64.000', '120.000', '0.000']);
        for (const width of [390, 768, 1366]) {
            await trial.setViewportSize({ width, height: 844 });
            assert.ok(await trial.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 2));
        }
        assert.equal((await read('/inventory')).items.length, 0);
        console.log('Read-only two-location valuation, returns and landed values verified');
        await save('/entities', { kind: 'both', name: 'QA trading partner' });
        const entity_id = (await read('/entities')).entities[0].id;
        await save('/inventory', {
            name: 'QA goods',
            unit: 'pc',
            quantity: 10,
            unit_cost: '2',
            reorder_level: 0,
        });
        const inventory_item_id = (await read('/inventory')).items[0].id;
        const item = '/inventory/' + inventory_item_id;
        for (const [module, approval, execution, price, expected] of [
            ['sales', 'confirmed', 'fulfilled', 'unit_price', 6],
            ['purchases', 'ordered', 'received', 'unit_cost', 10],
        ]) {
            const url = await save('/' + module, {
                entity_id,
                order_number: 'RACE-' + module,
                order_date: '2026-01-12',
            });
            await save(url + '/items', { inventory_item_id, quantity: 4, [price]: '5' });
            await race(url + '/status', { status: approval });
            assert.equal((await read(url)).order.status, approval);
            await race(url + '/status', { status: execution });
            assert.equal((await read(url)).order.status, execution);
            const state = await read(item);
            assert.equal(state.item.quantity, expected);
            assert.equal(
                state.movements.filter((m) => m.source === (module === 'sales' ? 'sale' : 'purchase')).length,
                1,
            );
            console.log(module, 'simultaneous approval and execution verified');
        }
        await save(item + '/counts', { warehouse_id: 1, counted: 8, reason: 'QA recount' });
        const count_id = (await read(item)).counts[0][0];
        await race(item + '/counts/approve', { count_id }, 404);
        const stock = await read(item);
        assert.equal(stock.item.quantity, 8);
        assert.equal(stock.movements.filter((m) => m.source === 'count').length, 1);
        assert.equal(stock.counts.length, 0);
        console.log('Simultaneous count approval verified');
        await save('/entities', { kind: 'customer', name: 'QA credit', credit_limit: '10' });
        const buyer = (await read('/entities')).entities.find((e) => e.name === 'QA credit').id;
        await save('/admin/settings/policies', { key: 'credit_mode', value: 'block', reason: 'QA limit' });
        await save('/inventory', { name: 'QA other', unit: 'pc', quantity: 10, unit_cost: '2', reorder_level: 0 });
        const requests = [];
        for (const product of (await read('/inventory')).items) {
            const url = await save('/sales', {
                entity_id: buyer,
                order_number: 'LIMIT-' + product.id,
                order_date: '2026-01-12',
            });
            await save(url + '/items', { inventory_item_id: product.id, quantity: 1, unit_price: '8' });
            requests.push(url);
        }
        // Distinct products ensure that only the shared customer's credit serializes these decisions.
        const credit = await Promise.all(
            requests.map((path, i) => post(sessions[i], path + '/status', { status: 'confirmed' })),
        );
        assert.deepEqual(
            credit.map((r) => r.status).sort((a, b) => a - b),
            [200, 422],
        );
        const states = [];
        for (const path of requests) states.push((await read(path)).order.status);
        assert.deepEqual(
            states.sort((a, b) => a.localeCompare(b)),
            ['confirmed', 'draft'],
        );
        console.log('Concurrent commitments against a shared credit limit verified');
        for (const [path, key, prefix] of [
            ['/sales', 'sale_numbers', 'SO'],
            ['/purchases', 'purchase_numbers', 'PO'],
        ]) {
            await save('/admin/settings/policies', { key, value: 'branch_year', reason: 'QA branch numbering' });
            const row = {
                item: inventory_item_id,
                warehouse: 1,
                qty: '1',
                price: '4',
                expenses: '0',
                tag: '',
                spec: { description: 'Goods', discount: '0', fixed: false, taxes: [], reason: '' },
            };
            const created = await Promise.all(
                sessions.map((tab) =>
                    post(tab, path, {
                        order_number: 'AUTO',
                        entity_id,
                        order_date: '2026-01-12',
                        data: JSON.stringify({ revision: '', key: randomUUID(), rebate: '0', rows: [row] }),
                    }),
                ),
            );
            const assigned = [];
            for (const result of created) {
                assert.equal(result.status, 200);
                assert.ok(result.redirect);
                assigned.push((await read(result.path)).order.order_number);
            }
            assert.deepEqual(
                assigned.sort((a, b) => a.localeCompare(b)),
                [prefix + '-B1-2026-0001', prefix + '-B1-2026-0002'],
            );
            console.log(path, 'concurrent branch and year order numbers verified');
        }
        for (const kind of ['asset', 'revenue'])
            await save('/accounting/accounts', { code: 'QA-' + kind, name: 'QA ' + kind, kind });
        const accounts = (await read('/accounting/entries/create')).accounts;
        const journal = async (month) =>
            save('/accounting/entries', {
                entry_date: '2026-' + month + '-01',
                description: 'QA journal',
                revision: 1,
                lines: [
                    { account_id: accounts.find((a) => a.code === 'QA-asset').id, debit: '2' },
                    { account_id: accounts.find((a) => a.code === 'QA-revenue').id, credit: '2' },
                ],
            });
        const close = '/admin/settings/periods';
        const period = { year: 2026, month: 2, action: 'close', reason: 'QA close' };
        const first = await journal('02');
        await race(close, period);
        assert.equal((await post(sessions[0], first + '/post', { revision: 1 })).status, 422);
        assert.equal((await read(first)).entry.status, 'draft');
        const second = await journal('03');
        const [closure, posting] = await Promise.all([
            post(sessions[0], close, { ...period, month: 3 }),
            post(sessions[1], second + '/post', { revision: 1 }),
        ]);
        assert.equal(closure.status, 200);
        assert.ok([200, 422].includes(posting.status));
        assert.equal((await read(second)).entry.status, posting.status === 200 ? 'posted' : 'draft');
        assert.ok(
            (await read('/admin/settings')).periods.some(
                ([year, month, closed]) => year === 2026 && month === 3 && closed,
            ),
        );
        assert.equal((await post(sessions[1], (await journal('03')) + '/post', { revision: 1 })).status, 422);
        console.log('Simultaneous fiscal closure, posting and post-close rejection verified');
    }
} finally {
    await browser?.close();
    server.kill();
    await stopped;
}
