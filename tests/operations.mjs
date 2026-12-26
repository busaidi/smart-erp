import assert from 'node:assert/strict';

// Called only in the disposable browser company after signing in as administrator.
export async function checkOperations(page) {
    const visit = async (path) => {
        await page.goto(path);
        await page.locator('main h1').first().waitFor();
    };
    const save = async (fields, button, result) => {
        const submit = page.getByRole('button', { name: button, exact: true });
        const form = page.locator('main form').filter({ has: submit });
        for (const [name, value] of Object.entries(fields)) {
            await form.locator(`input[name="${name}"]:visible`).first().fill(value);
        }
        await submit.click();
        await page.locator('main article').getByText(result, { exact: false }).first().waitFor();
    };
    await visit('/pos');
    await save({ register: 'QA-Till', opening: '10' }, 'فتح وردية', 'QA-Till');
    await save({ reference: 'R-1', amount: '2.5' }, 'إضافة إيصال', '12.500');
    await page.locator('main summary').last().click();
    await save({ amount: '12' }, 'تأكيد الإقفال النهائي', '-0.500');
    await visit('/crm');
    await save(
        { customer: 'QA-Lead', contact: 'internal', owner_name: 'QA', expected: '400' },
        'إضافة فرصة',
        'QA-Lead',
    );
    await save({}, 'تأهيل الفرصة', 'مؤهلة');
    await save({}, 'إغلاق بنجاح', 'ناجحة');
    await visit('/assets');
    await save({ code: 'QA-1', name: 'QA-Desk', cost: '240', months: '12' }, 'تسجيل أصل', '20.000');
    await save({}, 'نقل للصيانة', 'في الصيانة');
    await visit('/projects');
    await save({ name: 'QA-Site', cost_center: 'IT', budget: '52' }, 'إضافة مشروع', 'QA-Site');
    await save({ title: 'QA-Task', estimate: '7.5' }, 'إضافة مهمة', '44.500');
    await save({}, 'إتمام المهمة', 'منجزة');
    await visit('/manufacturing');
    await save({ product: 'QA-Batch', planned: '10' }, 'إنشاء أمر إنتاج', 'QA-Batch');
    await save({ material: 'Cloth (m)', per_unit: '0.5' }, 'إضافة مادة', '5.000');
    await save({ finished: '9' }, 'إقفال أمر الإنتاج', 'مكتمل');
    await visit('/currencies');
    await save({ currency: 'usd', rate: '0.3845' }, 'إضافة سعر صرف', 'USD');
    await page.locator('main article input').fill('10');
    assert.match(await page.locator('main output').innerText(), /3\.845/);
}
