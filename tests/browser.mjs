import { checkOperations } from './operations.mjs';
import { chromium } from 'playwright-core';
import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { join } from 'node:path';
import { once } from 'node:events';
import { randomUUID } from 'node:crypto';
import { createServer } from 'node:net';

const { APP_BASE_PATH: cwd, APP_URL: baseURL, PGDATABASE } = process.env;
assert.match(PGDATABASE, /^erp_test_[0-9a-f]{16}$/);
assert.equal(baseURL, 'http://127.0.0.1:8098');
const probe = createServer();
await new Promise((resolve, reject) =>
    probe.once('error', reject).listen(8098, '127.0.0.1', () => probe.close(resolve)),
);
const exe = join(cwd, 'browser-erp.exe');
const server = spawn(exe, [], { cwd, stdio: 'ignore' });
const stopped = once(server, 'exit');
let browser, page;
const failures = [];
try {
    browser = await chromium.launch({ channel: 'chrome', headless: true });
    page = await browser.newPage({ baseURL, viewport: { width: 1366, height: 900 } });
    page.setDefaultTimeout(5500);
    page.on('pageerror', (e) => failures.push(e.message));
    page.on('console', (message) => {
        if (['warning', 'error'].includes(message.type()))
            failures.push([message.type(), message.location().url, message.text().slice(0, 200)]);
    });
    page.on('response', (r) => {
        if (r.status() >= 400) failures.push(`${r.status()} ${new URL(r.url()).pathname}`);
    });
    page.on('dialog', (d) => d.accept());
    const field = (name) => page.locator(`[name="${name}"]:visible`).first();
    const fill = async (fields) => {
        for (const [name, value] of Object.entries(fields)) await field(name).fill(value);
    };
    const visit = async (path) => {
        const r = await page.goto(path);
        assert.equal(r.status(), 200, path);
        await page.locator('#app').waitFor();
    };
    const submit = async (name) =>
        field(name).locator('xpath=ancestor::form').locator('button:not([type="button"])').last().click();
    const text = (s) => page.getByText(s, { exact: false }).first().waitFor();
    const checkBrand = async () => {
        await page.waitForFunction(() => document.title.endsWith(' · Smart ERP'));
        assert.equal((await page.title()).split('Smart ERP').length, 2);
        await page
            .getByRole('link', { name: /^Smart ERP — / })
            .first()
            .waitFor();
        assert.doesNotMatch(await page.locator('body').innerText(), /Laravel Rust|\{appName\}/);
    };
    const capture = async (label) => {
        if (!process.env.ERP_UI_CAPTURE) return;
        await page.evaluate(() => document.fonts.ready);
        await page.screenshot({
            path: join(process.env.ERP_UI_CAPTURE, label.replaceAll('/', '-') + '.png'),
            animations: 'disabled',
        });
    };
    for (const path of [
        '/',
        '/about',
        '/contact',
        '/login',
        '/forgot-password',
        '/reset-password/expired',
        '/register',
    ]) {
        await visit(path);
        await checkBrand();
    }
    await visit('/login');
    await fill({ email: 'admin@example.test', password: 'admin' });
    await submit('password');
    await page.waitForURL('**/dashboard');
    await page.locator('a[href="/admin"]').first().waitFor();
    console.log('Signed in with the seeded administrator');
    await checkOperations(page);
    await visit('/dashboard');
    const profileButton = page.locator('header button[aria-expanded]').filter({ hasText: 'Admin' });
    await profileButton.click();
    await page.keyboard.press('Escape');
    assert.equal(await profileButton.getAttribute('aria-expanded'), 'false');
    await profileButton.click();
    await page.locator('header a[href="/profile"]').click();
    await page.waitForURL('**/profile');
    await fill({ name: 'Admin Updated' });
    await submit('name');
    await page.getByRole('status').waitFor();
    await visit('/profile');
    assert.equal(await field('name').inputValue(), 'Admin Updated');
    await page.setViewportSize({ width: 390, height: 844 });
    await profileButton.click();
    const accountLink = page.locator('header a[href="/security"]');
    await accountLink.waitFor();
    const menuBox = await accountLink.boundingBox();
    assert.ok(menuBox.x >= 0 && menuBox.x + menuBox.width <= 390);
    await capture('account-menu-ar-mobile');
    await page.locator('footer bdi').click();
    assert.equal(await profileButton.getAttribute('aria-expanded'), 'false');
    await page.getByRole('button', { name: 'English', exact: true }).click();
    await page.waitForFunction(() => document.documentElement.dir === 'ltr');
    assert.equal(await page.locator('main [lang="en"]').getAttribute('aria-pressed'), 'true');
    await page.getByRole('button', { name: 'العربية', exact: true }).click();
    await page.waitForFunction(() => document.documentElement.dir === 'rtl');
    await page.setViewportSize({ width: 1366, height: 900 });
    await fill({ name: 'Admin' });
    await submit('name');
    await page.getByRole('button', { name: 'Admin', exact: true }).waitFor();
    console.log('Profile, account menu and language switch verified');
    await visit('/employees/create');
    await fill({
        name: 'QA Employee',
        job_title: 'Analyst',
        department: 'Operations',
        salary: '500.000',
        hire_date: '2025-01-01',
    });
    await submit('hire_date');
    await text('QA Employee');
    await page.locator('a[href="/employees/payroll"]').first().click();
    await fill({ contract: 'QA-1', starts: '2025-01-01', leave_days: '12' });
    await field('user_id').selectOption('1');
    await submit('contract');
    await fill({ shift_name: 'Morning', minutes: '490', extra_minutes: '10' });
    await submit('shift_name');
    await text('Morning');
    await fill({ allowance: '25', extra: '10.125', deduction: '5', advance: '50', withholding: '20' });
    await submit('allowance');
    await text('460.125');
    await page.locator('button[value="review"]').click();
    await page.locator('button[value="approve"]').click();
    await page.locator('strong').filter({ hasText: 'معتمد' }).first().waitFor();
    await visit('/payslips');
    await text('460.125');
    console.log('Contract, attendance, payroll, personal payslip verified');
    await visit('/entities/create');
    await fill({ name: 'QA Customer', code: 'QA-01', email: 'sales.purchasing.department@examplecompany.test' });
    await field('kind').selectOption('both');
    await submit('name');
    await text('QA Customer');
    await visit('/inventory/create');
    await fill({ name: 'QA Stock', unit: 'pc', quantity: '10', unit_cost: '6', reorder_level: '2' });
    await submit('unit_cost');
    await text('QA Stock');
    await visit('/entities/create');
    await fill({ name: 'QA Supplier', code: 'QA-02' });
    await field('kind').selectOption('both');
    await submit('name');
    await text('QA Supplier');
    for (const width of [390, 768, 1366]) {
        await page.setViewportSize({ width, height: 900 });
        let dashboard;
        for (const path of [
            '/dashboard',
            '/pos',
            '/crm',
            '/assets',
            '/projects',
            '/manufacturing',
            '/currencies',
            '/',
            '/profile',
            '/admin/settings',
            '/admin/settings/policies',
            '/entities/create',
            '/entities/2/edit',
            '/employees/create',
            '/employees/1/edit',
            '/inventory/create',
            '/inventory/1/edit',
            '/accounting/accounts/create',
            '/accounting/entries/create',
            '/sales/create',
            '/purchases/create',
        ]) {
            await visit(path);
            const content = page
                .locator(path === '/admin/settings' ? 'main .grid:has(> form)' : 'main .shadow-panel')
                .first();
            await content.waitFor();
            if (path.startsWith('/entities/')) {
                await page.evaluate(() => document.fonts.ready);
                assert.equal(await page.evaluate(() => window.scrollY), 0, `Initial scroll on ${path} at ${width}px`);
            }
            const bounds = await content.evaluate((el) => {
                const { left, width } = el.getBoundingClientRect();
                return { left: Math.round(left), width: Math.round(width) };
            });
            if (path === '/dashboard') dashboard = bounds;
            else assert.deepEqual(bounds, dashboard, `Content alignment on ${path} at ${width}px`);
        }
        console.log('Dashboard, home, profile, settings and forms aligned at', width, dashboard);
    }
    await visit('/sales/create');
    await field('entity_id').selectOption('1');
    await fill({ order_number: 'QA-SO', order_date: '2026-01-01' });
    await submit('order_date');
    await page.waitForURL('**/sales/1');
    const priceForm = page.locator('form[action$="/prices"]');
    await priceForm.locator('..').locator('summary').click();
    await fill({ list_name: 'QA retail', price: '10' });
    await submit('price');
    await text('QA retail ·');
    await visit('/work');
    const policyForm = page.locator('form[action="/admin/sales-policy"]');
    await policyForm.locator('[name=customer]').selectOption('1');
    await policyForm.locator('[name=list_name]').selectOption('QA retail');
    await policyForm.locator('[name=quote]').selectOption('yes');
    await policyForm.locator('[name=reason]').fill('QA contract');
    await policyForm.locator('button[value=save]').click();
    await text('العرض مطلوب حاليًا');
    await visit('/sales/1');
    assert.equal(await field('unit_price').isEditable(), false);
    assert.equal(Number(await field('unit_price').inputValue()), 10);
    await text('عرض سعر مطابق مطلوب');
    await field('quantity').fill('2');
    await submit('unit_price');
    await text('20.000');
    const click = async (name) => page.getByRole('button', { name, exact: true }).first().click();
    const confirmOrder = page.getByRole('button', { name: 'تأكيد الطلب', exact: true });
    const quoteForm = page.locator('form[action="/sales/1/proposals"]');
    await quoteForm.waitFor();
    assert.equal(await confirmOrder.count(), 0);
    await quoteForm.locator('[name=reference]').fill('QA-Q');
    await quoteForm.locator('button').click();
    await text('QA-Q');
    assert.equal(await confirmOrder.count(), 0);
    await click('اعتماد العرض وتحويله إلى أمر');
    await page.getByRole('button', { name: 'تنفيذ الطلب', exact: true }).first().waitFor();
    assert.equal(await priceForm.count(), 0);
    const invoice = page
        .locator('details')
        .filter({ has: page.locator('input[name="kind"][value="invoice"]') })
        .last();
    await invoice.locator('summary').first().click();
    await invoice.locator('input[name="quantity"]').fill('2');
    await invoice.locator('button').last().click();
    await invoice.waitFor({ state: 'detached' });
    assert.equal(await page.getByRole('button', { name: 'إلغاء الطلب', exact: true }).count(), 0);
    await click('تنفيذ الطلب');
    await text('المنفّذ 2');
    await visit('/work');
    await policyForm.locator('[name=customer]').selectOption('1');
    await policyForm.locator('[name=reason]').fill('QA reset');
    await policyForm.locator('button[value=remove]').click();
    await text('العرض اختياري حاليًا');
    console.log('Sales policy, required price and quote, removal verified');
    await visit('/purchases/create');
    await field('entity_id').selectOption('1');
    await fill({ order_number: 'QA-PO', order_date: '2026-01-01' });
    await submit('order_date');
    await page.waitForURL('**/purchases/1');
    await field('inventory_item_id').selectOption('1');
    await fill({ quantity: '3', unit_cost: '6' });
    await submit('unit_cost');
    await text('18.000');
    await click('اعتماد الطلب');
    await click('استلام الطلب');
    await text('المنفّذ 3');
    await visit('/reports/activity');
    await page.locator('tr').filter({ hasText: 'QA-SO' }).filter({ hasText: '20.000' }).waitFor();
    await visit('/reports/activity?export=print');
    await text('20.000');
    await page.emulateMedia({ media: 'print' });
    assert.equal(await page.locator('footer').isVisible(), false);
    const pdf = await page.pdf({ format: 'A4' });
    assert.equal(pdf.subarray(0, 4).toString(), '%PDF');
    await page.emulateMedia({ media: 'screen' });
    console.log('PDF generated', pdf.length);
    await visit('/accounting/treasury');
    await text('20.000');
    await visit('/inventory/1');
    await text('11');
    console.log('Customer, inventory, sales, advance invoice, delivery, receipt and balances verified');
    const taxPage = '/accounting/taxes';
    await visit(taxPage);
    for (const [side, code] of [
        ['sale', 'SALE-5'],
        ['purchase', 'PUR-5'],
        ['purchase', 'PUR-0'],
    ]) {
        await page.locator('summary').filter({ hasText: 'تعريف ضريبة' }).click();
        await field('side').selectOption(side);
        if (code === 'PUR-0') {
            await field('category').selectOption('zero');
            await fill({ box_id: '6a', refund_box: '6a' });
        }
        await fill({ code, ar: `ضريبة ${code}`, en: code, label: code, starts: '2025-01-01' });
        await submit('code');
        await page.locator('summary').filter({ hasText: code }).first().waitFor();
    }
    await page.locator('summary').filter({ hasText: 'تغيير وضع' }).click();
    await fill({ reason: 'Disposable QA' });
    await submit('reason');
    await text('ضرائب البنود مفعلة');
    console.log('Tax definitions verified');
    await visit('/inventory/1/edit');
    await page.locator('[data-material="sale"]').fill('Customer description');
    await page.getByLabel('ضرائب المبيعات', { exact: true }).selectOption('1');
    await click('المشتريات');
    await page.locator('[data-material="code"]').fill('00125');
    await page.locator('[data-material="purchase"]').fill('Vendor description');
    await page.getByLabel('ضرائب المشتريات', { exact: true }).selectOption('2');
    await submit('unit');
    await page.waitForURL('**/inventory');
    for (const module of ['purchases', 'sales']) {
        const sale = module === 'sales';
        await visit(`/${module}/create`);
        if (!sale) await page.locator('[data-search]').fill('00125');
        await page.locator('[data-add]').selectOption('1');
        await page.locator('[data-col=price]').fill('100');
        await text(sale ? 'SALE-5' : 'PUR-5');
        await click('نسخ');
        if (!sale) {
            const line = page.locator('[data-line="0"]');
            const other = page.locator('[data-line="1"]');
            await page.setViewportSize({ width: 390, height: 844 });
            assert.ok((await page.title()).length > 0 && page.url().endsWith('/purchases/create'));
            assert.equal(await page.locator('vite-error-overlay').count(), 0);
            await other.locator('[data-col=price]').fill('0');
            await click('طي الكل');
            assert.equal(await page.locator('[data-fields][open]').count(), 0);
            await submit('order_date');
            await other.locator('[role=alert]').first().waitFor();
            assert.equal(await other.locator('[data-fields][open]').count(), 1);
            assert.equal(await line.locator('[data-col=price]').inputValue(), '100');
            assert.equal(await line.locator('[data-fields][open]').count(), 0);
            assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= 392));
            await other.scrollIntoViewIfNeeded();
            await page.screenshot({ path: join(process.env.TEMP, 'erp-order-mobile.png') });
            await other.locator('[data-col=price]').fill('100');
            await other.locator('[role=alert]').waitFor({ state: 'detached' });
            await click('توسيع الكل');
            await page.setViewportSize({ width: 1366, height: 900 });
            await line.getByLabel('الضرائب', { exact: true }).selectOption('3');
            await line.getByText('اختر تصنيف ضريبة قيمة مضافة واحدًا فقط.').waitFor();
            assert.equal(await line.locator('select:invalid').count(), 1);
            await line.getByRole('button', { name: /PUR-5/ }).click();
            await line.getByPlaceholder('سبب تغيير الضريبة').fill('QA zero');
            const orderDate = await field('order_date').inputValue();
            await field('order_date').fill('2024-12-31');
            await line.getByText('PUR-0 غير متاحة في التاريخ المحدد.').waitFor();
            await field('order_date').fill(orderDate);
            await line.locator('[role=alert]').waitFor({ state: 'detached' });
            assert.equal(await line.getByPlaceholder('سبب تغيير الضريبة').inputValue(), 'QA zero');
            assert.equal(await other.getByRole('button', { name: /PUR-5/ }).count(), 1);
        }
        await text(sale ? '210.000' : '205.000');
        assert.equal(await page.locator('input:invalid').count(), 0);
        await submit('order_date');
        await page.waitForURL(`**/${module}/2`);
        if (sale) {
            await priceForm.locator('..').locator('summary').click();
            await priceForm.locator('[name=item_id]').selectOption('1');
            await fill({ list_name: 'QA retail', price: '15' });
            await submit('price');
            await priceForm.locator('li').filter({ hasText: '15.000' }).waitFor();
            await text('210.000');
        }
        await visit(`/${module}/2/edit`);
        await page.locator('[data-line="1"]').waitFor();
        assert.equal(await page.locator('[data-line]').count(), 2);
        await text(sale ? '210.000' : '205.000');
        await submit('order_date');
        await page.waitForURL(`**/${module}/2`);
        await click(sale ? 'تأكيد الطلب' : 'اعتماد الطلب');
        const batch = page.locator('[data-batch]');
        await batch.locator(':scope > summary').click();
        const preview = batch.locator('[data-tax-preview]').first();
        await preview.locator('summary').click();
        assert.match(await preview.innerText(), /100\.000/);
        if (!sale) await batch.getByLabel('رقم فاتورة المورد').fill('BILL-001');
        await batch.locator('button[type=submit],button:not([type])').last().click();
        await batch.waitFor({ state: 'detached' });
        await text(sale ? '210.000' : '205.000');
        await page.locator('summary').filter({ hasText: 'عدد البنود: 2' }).first().click();
        const breakdown = page.locator('[data-issued-tax]').first();
        await breakdown.locator('summary').click();
        assert.match(await breakdown.innerText(), /الأمر المعتمد/);
        assert.match(await breakdown.innerText(), sale ? /SALE-5/ : /PUR-0/);
        if (!sale) {
            await breakdown.evaluate((el) => el.scrollIntoView({ block: 'center' }));
            await page.screenshot({ path: join(process.env.TEMP, 'erp-invoice-breakdown.png') });
        }
        await text(sale ? 'Customer description' : 'Vendor description');
        console.log(module, 'two-line document checked');
    }
    await visit('/accounting/vat');
    await text('10.000');
    await text('5.000');
    const vatRows = page.locator('table').last().locator('tbody tr:visible');
    const allCount = await vatRows.count();
    assert.equal(allCount, 5);
    await page.getByLabel('عرض البنود بلا خانة إقرار فقط').check();
    assert.equal(await vatRows.count(), 1);
    assert.match(await vatRows.innerText(), /بلا خانة إقرار/);
    assert.equal(await page.locator('form:has(input[value=review])').count(), 0);
    await page.emulateMedia({ media: 'print' });
    assert.equal(await vatRows.count(), allCount);
    const vatPdf = await page.pdf({ format: 'A4' });
    assert.ok(vatPdf.length > 5000);
    await page.emulateMedia({ media: 'screen' });
    assert.equal(await vatRows.count(), 1);
    console.log('VAT missing box filter and full-period print verified');
    const exportFile = page.waitForEvent('download');
    await click('Excel');
    const workbook = await exportFile;
    assert.match(workbook.suggestedFilename(), /VAT-.*\.xlsx/);
    const sheet = execFileSync('tar.exe', ['-xOf', await workbook.path(), 'xl/worksheets/sheet1.xml'], {
        encoding: 'utf8',
    });
    for (const [cell, amount] of [
        ['B4', 10],
        ['B5', 5],
        ['B6', 0],
        ['B7', 5],
    ]) {
        const value = sheet.match(new RegExp(`<c [^>]*r="${cell}"[^>]*>\\s*<v>([^<]+)</v>`));
        assert.equal(Number(value?.[1]), amount, cell);
    }
    console.log('VAT workbook totals verified');
    await visit('/purchases/create');
    await page.locator('[data-add]').selectOption('1');
    await page.locator('[data-col=price]').fill('1');
    await page.evaluate(async () => {
        for (let i = 1; i < 100; i++) {
            document.querySelector('[data-line="0"] button').click();
            await new Promise(requestAnimationFrame);
        }
    });
    assert.equal(await page.locator('[data-line]').count(), 100);
    await text('105.000');
    await submit('order_date');
    await page.waitForURL('**/purchases/3', { timeout: 20000 });
    await click('اعتماد الطلب');
    const bulk = page.locator('[data-batch]');
    await bulk.locator(':scope > summary').click();
    await bulk.getByLabel('رقم فاتورة المورد').fill('BILL-100');
    await bulk.getByRole('button', { name: /PUR-5/ }).first().click();
    await bulk.getByLabel('ضرائب الفاتورة', { exact: true }).first().selectOption('3');
    await bulk.getByLabel('سبب التغيير').fill('Invoice override');
    await bulk.getByText('104.950 OMR', { exact: true }).waitFor();
    await bulk.locator('button:not([type])').last().click();
    await bulk.waitFor({ state: 'detached', timeout: 20000 });
    await page.locator('summary').filter({ hasText: 'عدد البنود: 100' }).first().click();
    await page.evaluate(() => {
        window.print = () => {
            window.printed = document.getElementById('trade-print').cloneNode(true);
        };
    });
    await click('طباعة الفاتورة كاملة');
    await page.evaluate(() => document.body.append(window.printed));
    assert.equal(await page.locator('#trade-print [data-issued-tax][open]').count(), 100);
    const printed = await page.pdf({ format: 'A4' });
    assert.ok(printed.toString('latin1').match(/\/Type\s*\/Page\b/g).length > 1);
    console.log('100-line purchase and multi-page PDF verified');
    const sql = (statement) =>
        execFileSync(
            'C:\\Program Files\\PostgreSQL\\18\\bin\\psql.exe',
            ['-X', '-w', '-At', '-v', 'ON_ERROR_STOP=1', '-d', PGDATABASE, '-c', statement],
            { encoding: 'utf8' },
        ).trim();
    assert.equal(sql('select current_database()'), PGDATABASE);
    assert.equal(
        sql("select breakdown->0->'selection'->>'source' from trade_documents where supplier_ref='BILL-100'"),
        'invoice',
    );
    assert.equal(sql("select count(*) from access_events where action='tax.override' and target='purchase:2'"), '1');
    assert.equal(
        sql("select count(*) from purchase_order_items where purchase_order_id=3 and spec->'taxes'->>0='2'"),
        '100',
    );
    assert.equal(
        sql("select count(*) from trade_documents where supplier_ref='BILL-100' and breakdown->0->>'code'='PUR-0'"),
        '1',
    );
    const staff = async (role) => {
        const tab = await browser.newPage({ baseURL, viewport: { width: 390, height: 844 } });
        tab.setDefaultTimeout(8500);
        tab.on('dialog', (d) => d.accept());
        await tab.goto('/register');
        const pw = randomUUID(),
            email = `staff-${role}@example.test`;
        for (const [key, value] of Object.entries({
            name: `QA ${role}`,
            email,
            password: pw,
            password_confirmation: pw,
        }))
            await tab.locator(`input[name=${key}]`).fill(value);
        await tab.locator('input[name=password_confirmation]').press('Enter');
        await tab.waitForURL('**/dashboard');
        const id = sql(`select id from users where email='${email}'`);
        assert.match(id, /^\d+$/);
        execFileSync(exe, ['user:role', id, role], { cwd, stdio: 'pipe' });
        return tab;
    };
    const seller = await staff('sales');
    const buyer = await staff('purchases');
    const accountant = await staff('accounting');
    for (const [tab, module] of [
        [seller, 'sales'],
        [buyer, 'purchases'],
    ]) {
        const res = await tab.goto(`/${module}/create`);
        if (module === 'sales') assert.doesNotMatch(await res.text(), /Vendor description|00125|PUR-5/);
        await tab.locator('[data-add]').selectOption('1');
        await tab.locator('[data-col=price]').fill('3');
        assert.equal(await tab.locator('[data-line] button:disabled').count(), 1);
        assert.ok(await tab.evaluate(() => document.documentElement.scrollWidth <= 392));
    }
    await seller
        .locator('[name=order_date]')
        .locator('xpath=ancestor::form')
        .locator('button:not([type="button"])')
        .last()
        .click();
    await seller.waitForURL('**/sales/3');
    const sessions = [seller, page];
    await Promise.all(
        sessions.map(async (tab, i) => {
            await tab.goto('/sales/3/edit');
            await tab.locator('[data-col=price]').fill(String(i + 4));
        }),
    );
    await Promise.all(
        sessions.map(async (tab) => {
            await Promise.all([
                tab.waitForResponse((res) => res.request().method() === 'PUT' || res.request().method() === 'POST'),
                tab
                    .locator('[name=order_date]')
                    .locator('xpath=ancestor::form')
                    .locator('button:not([type="button"])')
                    .last()
                    .click(),
            ]);
        }),
    );
    await Promise.race(sessions.map((tab) => tab.locator('[role=alert]').first().waitFor()));
    await visit('/sales/3');
    await click('تأكيد الطلب');
    await page.locator('[data-batch]').waitFor();
    await seller.goto('/sales/3');
    await Promise.all(sessions.map((tab) => tab.locator('[data-batch] > summary').click()));
    await Promise.all(
        sessions.map((tab) =>
            Promise.all([
                tab.waitForResponse((res) => res.url().endsWith('/documents') && res.request().method() === 'POST'),
                tab.locator('[data-batch] button:not([type])').last().click(),
            ]),
        ),
    );
    assert.equal(
        sql(
            'select count(*) from trade_documents d join sales_order_items l on d.sale_id=l.id where l.sales_order_id=3',
        ),
        '1',
    );
    sql("update roles set permissions=permissions||',accounting.prepare_vat' where code='accounting'");
    await accountant.goto('/accounting/vat?from=2024-02-01&to=2024-02-29');
    await accountant.locator('[name=reason]').fill('No transactions');
    await accountant.locator('form:has(input[value=review]) button').click();
    await accountant.locator('a[href*="version="]').first().waitFor();
    assert.equal(await accountant.locator('input[value=close]').count(), 0);
    await visit('/accounting/vat?from=2024-02-01&to=2024-02-29');
    await page.locator('form:has(input[value=close]) input[name=reason]').fill('Independent review');
    await page.locator('form:has(input[value=close]) button').click();
    await page.locator('form:has(input[value=reopen]) button').waitFor();
    sql(`insert into accounts(code,name,kind,created_at,updated_at) values('QA-C','Cash','asset',now(),now());
        insert into posting_accounts select 'cash',id from accounts where code='QA-C';
        update company_settings set posting_from=current_date-1;
        insert into treasury_vouchers(reference,kind,entity_id,fund,amount,entry_date,description,actor_id)
        values('QA-allocation','receipt',1,'cash',10,current_date,'Allocation test',1)`);
    const invoiceID = sql('select id from invoice_balances where sale and total=210');
    const payers = [accountant, page];
    await Promise.all(
        payers.map(async (tab) => {
            await tab.goto('/accounting/treasury');
            const form = tab.locator('form:has([name=expected]):has([name=invoice_id])');
            await form.locator('[name=invoice_id]').selectOption(invoiceID);
            await form.locator('[name=amount]').fill('6');
        }),
    );
    await Promise.all(
        payers.map((tab) =>
            Promise.all([
                tab.waitForResponse((r) => r.url().endsWith('/allocations') && r.request().method() === 'POST'),
                tab.locator('form:has([name=expected]):has([name=invoice_id]) button').click(),
            ]),
        ),
    );
    assert.equal(sql('select balance from invoice_balances where sale and total=210'), '204.000');
    console.log('Concurrent allocation against grouped invoice verified');
    // Race two authorized sessions on a separate review-stage run in the disposable company.
    const secondManager = await staff('admin');
    sql(`insert into accounts(code,name,kind,created_at,updated_at)
        select purpose,purpose,kind,now(),now() from (values ('wages','expense'),('wages_due','liability'),
        ('staff_advances','asset'),('withholding','liability')) a(purpose,kind);
        insert into posting_accounts select code,id from accounts where code in ('wages','wages_due','staff_advances','withholding');
        update company_settings set posting_from=date_trunc('month',current_date)-interval '2 months';
        insert into payroll_runs(period,state,reviewer) values(date_trunc('month',current_date)-interval '1 month','review',1);
        insert into payslips(run_id,employee_id,owner_id,employee_name,department,job_title,base,allowance,extra,benefit,deduction,advance,withholding)
        select r.id,s.employee_id,s.owner_id,s.employee_name,s.department,s.job_title,s.base,s.allowance,s.extra,s.benefit,s.deduction,s.advance,s.withholding
        from payroll_runs r cross join payslips s where r.state='review'`);
    const run = sql("select id from payroll_runs where state='review'");
    assert.match(run, /^\d+$/);
    const managers = [page, secondManager];
    for (const action of ['approve', 'pay']) {
        const forms = await Promise.all(
            managers.map(async (tab) => {
                await tab.goto('/employees/payroll');
                const form = tab.locator(`form:has(input[name=run_id][value="${run}"])`);
                if (action === 'pay') await form.locator('select[name=fund]').selectOption('cash');
                await form.locator(`button[value=${action}]`).waitFor();
                return form;
            }),
        );
        await Promise.all(
            managers.map((tab, i) =>
                Promise.all([
                    tab.waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith('/payroll/review')),
                    forms[i].locator(`button[value=${action}]`).click(),
                ]),
            ),
        );
        assert.equal(sql(`select state from payroll_runs where id=${run}`), action === 'approve' ? 'approved' : 'paid');
        assert.equal(
            sql(`select count(*) from access_events where action='payroll.changed' and target='${action}:${run}'`),
            '1',
        );
    }
    assert.equal(sql(`select count(*) from journal_sources where source_kind='payroll' and source_id=${run}`), '1');
    assert.equal(
        sql(`select count(*) from payroll_runs r join treasury_vouchers v on v.id=r.voucher_id
        join journal_sources j on j.source_kind='voucher' and j.source_id=v.id where r.id=${run} and v.amount=460.125`),
        '1',
    );
    assert.equal(sql("select count(*) from treasury_vouchers where reference like 'PAY-%'"), '1');
    await secondManager.close();
    console.log('Concurrent payroll approval and payment verified: one accrual, one voucher, one payment entry');
    for (const [tab, path] of [
        [seller, '/sales/3'],
        [buyer, '/purchases/2'],
        [accountant, '/accounting/vat'],
    ]) {
        for (const lang of ['ar', 'en']) {
            await tab.setViewportSize({ width: 1366, height: 850 });
            await tab.goto(path);
            if (lang === 'en') await tab.getByText('English', { exact: true }).first().click();
            await tab.waitForFunction((code) => document.documentElement.lang.startsWith(code), lang);
            for (const width of [1366, 390]) {
                await tab.setViewportSize({ width, height: 850 });
                await tab.locator('h1').first().waitFor();
                assert.ok(
                    await tab.evaluate(() => document.documentElement.scrollWidth <= innerWidth + 2),
                    `${path} ${lang} ${width}`,
                );
            }
        }
        await tab.close();
    }
    console.log('Department sessions, concurrent edits and billing, independent VAT review verified');
    for (const [width, dir] of [
        [1366, 'rtl'],
        [390, 'rtl'],
        [1366, 'ltr'],
        [390, 'ltr'],
    ]) {
        await page.setViewportSize({ width, height: 850 });
        await page.emulateMedia({ colorScheme: (width === 390) === (dir === 'rtl') ? 'dark' : 'light' });
        if (width === 1366 && dir === 'ltr') {
            await page.getByText('English', { exact: true }).first().click();
            await page.waitForFunction(() => document.documentElement.lang.startsWith('en'));
            await visit('/sales/create');
            await page.locator('[data-add]').selectOption('1');
            await page.locator('[data-col=price]').fill('10');
            await click('Copy');
            await page.setViewportSize({ width: 390, height: 844 });
            const line = page.locator('[data-line="1"]');
            await line.locator('[data-col=quantity]').fill('0');
            await click('Collapse all');
            await submit('order_date');
            await line.getByText('Minimum: 1.').waitFor();
            assert.equal(await page.locator('[data-fields][open]').count(), 1);
            assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= 392));
            await line.locator('[data-col=quantity]').fill('2');
            await line.locator('[role=alert]').waitFor({ state: 'detached' });
            await page.setViewportSize({ width, height: 850 });
        }
        for (const path of [
            '/dashboard',
            '/work',
            '/security',
            '/profile',
            '/accounting/accounts/create',
            '/accounting/entries/create',
            '/admin',
            '/admin/settings',
            '/admin/settings/policies',
            '/employees',
            '/employees/payroll',
            '/payslips',
            '/entities',
            '/entities/2/edit',
            '/sales/1',
            '/sales',
            '/sales/create',
            '/purchases/1',
            '/purchases/create',
            '/purchases',
            '/inventory',
            '/inventory/create',
            '/entities/create',
            '/employees/create',
            '/inventory/1',
            '/accounting',
            '/accounting/treasury',
            '/accounting/taxes',
            '/accounting/vat',
            '/sales/2',
            '/purchases/2',
            '/inventory/1/edit',
            '/reports',
            '/reports/activity',
            '/reports/financial',
        ]) {
            await visit(path);
            await checkBrand();
            await page.locator('h1').first().waitFor();
            await capture(`${dir}-${width}${path}`);
            if (width === 390 && (path === '/sales' || path === '/sales/1')) {
                const table = page.locator('main table').last();
                await table.waitFor();
                assert.ok(await table.evaluate((el) => el.scrollWidth <= el.parentElement.clientWidth), path);
            }
            const state = await page.evaluate(() => [
                document.documentElement.scrollWidth,
                document.documentElement.dir,
                document.body.innerText.includes('NaN'),
            ]);
            if (state[0] > width + 2 || state[1] !== dir || state[2])
                failures.push(`${path} ${width}: ${state.join(',')}`);
            if (
                width === 390 &&
                dir === 'rtl' &&
                ['/employees/payroll', '/sales/1', '/dashboard', '/reports/activity'].includes(path)
            )
                await page.screenshot({
                    path: join(process.env.LOCALAPPDATA, 'Temp', 'opencode', `qa-${path.split('/').at(-1)}.png`),
                });
        }
        console.log('Layout checked', width, failures);
    }
    await page.locator('[aria-controls="mobile-nav"]').click();
    await page.locator('#mobile-nav button[lang="ar"]').click();
    await page.waitForFunction(() => document.documentElement.dir === 'rtl');
    await profileButton.click();
    await page.getByRole('button', { name: 'تسجيل الخروج' }).click();
    await page.waitForURL(baseURL + '/');
    await visit('/profile');
    await page.waitForURL('**/login');
    console.log('Mobile navigation, logout and guest redirect verified');
    assert.deepEqual(failures, []);
} catch (e) {
    if (page)
        console.error(
            page.url(),
            (await page.locator('body').innerText()).slice(-980),
            failures,
            await page.locator('[role=alert]').allTextContents(),
            await page
                .locator(':invalid')
                .evaluateAll((els) => els.map((el) => [el.outerHTML.slice(0, 120), el.validationMessage])),
        );
    throw e;
} finally {
    await browser?.close();
    server.kill();
    await stopped;
}
