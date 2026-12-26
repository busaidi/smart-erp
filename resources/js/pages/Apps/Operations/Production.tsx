import { Actions, Editor, RecordCard, Workspace, amount, text, units, useLabels } from './Workspace';

export interface Project {
    id: number;
    name: string;
    cost_center: string;
    budget: string;
    remaining: string;
    tasks: { id: number; title: string; estimate: string; done: boolean }[];
}
export function Projects({ rows }: { rows: Project[] }) {
    const { t, money } = useLabels();
    const tasks = rows.flatMap((r) => r.tasks);
    return (
        <Workspace
            path="projects"
            rows={rows}
            title={t('المشاريع', 'Projects')}
            description={t(
                'تابع المهام وقارن تكلفتها التقديرية بميزانية كل مشروع.',
                'Track tasks and compare estimates with each project budget.',
            )}
            create={t('إضافة مشروع', 'Add project')}
            fields={[
                text('name', t('اسم المشروع', 'Project name')),
                text('cost_center', t('مركز التكلفة', 'Cost centre'), 80),
                amount('budget', t('الميزانية (ر.ع.)', 'Budget (OMR)')),
            ]}
            stats={[
                [t('المشاريع', 'Projects'), rows.length],
                [t('المهام المفتوحة', 'Open tasks'), tasks.filter((r) => !r.done).length],
                [t('المهام المنجزة', 'Completed tasks'), tasks.filter((r) => r.done).length],
            ]}
            search={(r) => [r.name, r.cost_center, ...r.tasks.map((x) => x.title)].join(' ')}
        >
            {(r, edit) => (
                <RecordCard
                    title={r.name}
                    tag={r.cost_center}
                    details={[
                        [t('الميزانية', 'Budget'), money(r.budget)],
                        [
                            t('المتبقي بعد التقديرات', 'Unallocated budget'),
                            <span className={r.remaining.startsWith('-') ? 'text-red-600' : ''}>
                                {money(r.remaining)}
                            </span>,
                        ],
                        [
                            t('المهام المنجزة', 'Tasks completed'),
                            <bdi>
                                {r.tasks.filter((x) => x.done).length} / {r.tasks.length}
                            </bdi>,
                        ],
                    ]}
                >
                    {r.tasks.length > 0 && (
                        <ul className="divide-y divide-divider">
                            {r.tasks.map((x) => (
                                <li key={x.id} className="flex flex-wrap items-center gap-3 py-2 text-sm">
                                    <span className="grow">{x.title}</span>
                                    {money(x.estimate)}
                                    {x.done ? (
                                        <span className="font-medium text-emerald-700 dark:text-emerald-300">
                                            {t('منجزة', 'Done')}
                                        </span>
                                    ) : edit ? (
                                        <Editor
                                            path="projects"
                                            values={{ id: r.id, task_id: x.id }}
                                            submit={t('إتمام المهمة', 'Complete task')}
                                        />
                                    ) : (
                                        t('مفتوحة', 'Open')
                                    )}
                                </li>
                            ))}
                        </ul>
                    )}
                    {edit && (
                        <Actions>
                            <Editor
                                path="projects"
                                values={{ id: r.id }}
                                fields={[
                                    text('title', t('المهمة', 'Task')),
                                    amount('estimate', t('التكلفة المقدّرة (ر.ع.)', 'Estimated cost (OMR)')),
                                ]}
                                submit={t('إضافة مهمة', 'Add task')}
                            />
                        </Actions>
                    )}
                </RecordCard>
            )}
        </Workspace>
    );
}

export interface Order {
    id: number;
    product: string;
    planned: number;
    finished: number | null;
    waste: number | null;
    materials: { material: string; per_unit: string; total: string }[];
}
export function Manufacturing({ rows }: { rows: Order[] }) {
    const { t } = useLabels();
    return (
        <Workspace
            path="manufacturing"
            rows={rows}
            title={t('التصنيع', 'Manufacturing')}
            description={t(
                'خطّط للمواد وسجّل ناتج الدفعة. يُحسب الفرق بين المخطط والسليم كهدر عند الإقفال، دون تحريك المخزون.',
                'Plan materials and record batch output. Closing records the shortfall as waste without moving stock.',
            )}
            create={t('إنشاء أمر إنتاج', 'New production order')}
            fields={[text('product', t('المنتج', 'Product')), units('planned', t('الوحدات المخططة', 'Planned units'))]}
            stats={[
                [t('أوامر مفتوحة', 'Open orders'), rows.filter((r) => r.finished === null).length],
                [t('أوامر مكتملة', 'Completed orders'), rows.filter((r) => r.finished !== null).length],
                [t('وحدات الهدر', 'Waste units'), rows.reduce((s, r) => s + (r.waste ?? 0), 0)],
            ]}
            search={(r) => [r.product, ...r.materials.map((m) => m.material)].join(' ')}
        >
            {(r, edit) => (
                <RecordCard
                    title={r.product + ' #' + r.id}
                    tag={r.finished === null ? t('مفتوح', 'Open') : t('مكتمل', 'Completed')}
                    details={[
                        [t('المخطط', 'Planned'), r.planned],
                        [t('السليم', 'Good units'), r.finished ?? '—'],
                        [t('الهدر', 'Waste'), r.waste ?? '—'],
                    ]}
                >
                    <h3 className="text-sm font-semibold">{t('قائمة المواد', 'Bill of materials')}</h3>
                    {r.materials.length === 0 ? (
                        <p className="text-sm text-muted">
                            {t(
                                'أضف مادة واحدة على الأقل قبل الإقفال.',
                                'At least one material is needed to close the order.',
                            )}
                        </p>
                    ) : (
                        <ul className="divide-y divide-divider">
                            {r.materials.map((m) => (
                                <li key={m.material} className="flex flex-wrap justify-between gap-2 py-2 text-sm">
                                    <bdi>{m.material}</bdi>
                                    <bdi dir="ltr">
                                        {m.per_unit} × {r.planned} = {m.total}
                                    </bdi>
                                </li>
                            ))}
                        </ul>
                    )}
                    {edit && r.finished === null && (
                        <>
                            <Actions>
                                <Editor
                                    path="manufacturing"
                                    values={{ id: r.id }}
                                    fields={[
                                        text('material', t('المادة ووحدة القياس', 'Material and unit')),
                                        amount('per_unit', t('الكمية لكل وحدة', 'Quantity per unit'), 0.001),
                                    ]}
                                    submit={t('إضافة مادة', 'Add material')}
                                />
                            </Actions>
                            {r.materials.length > 0 && (
                                <Actions>
                                    <Editor
                                        path="manufacturing"
                                        values={{ id: r.id }}
                                        fields={[
                                            units('finished', t('عدد الوحدات السليمة', 'Good units'), 0, r.planned),
                                        ]}
                                        submit={t('إقفال أمر الإنتاج', 'Close production order')}
                                    />
                                </Actions>
                            )}
                        </>
                    )}
                </RecordCard>
            )}
        </Workspace>
    );
}
