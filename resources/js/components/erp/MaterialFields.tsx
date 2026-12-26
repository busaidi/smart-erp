import { usePage } from '@inertiajs/react';
import { useState } from 'react';
import { useLocale } from '../../i18n';
import { fieldClass, subtleCardClass } from './styles';
import { TaxPicker, live, type Tax } from './TaxPicker';
export type Vendor = { vendor: number; code: string; description: string };
type Profile = {
    sale: string;
    purchase: string;
    code: string;
    pack_barcode: string;
    sales: number[];
    purchases: number[];
    vendors: Vendor[];
};
export default function MaterialFields({ creating }: { creating: boolean }) {
    const {
        material: { profile, taxes, vendors, today },
        errors,
    } = usePage<{ material: { profile: Profile | null; taxes: Tax[]; vendors: [number, string][]; today: string } }>()
        .props;
    const ar = useLocale() === 'ar',
        t = (a: string, b: string) => (ar ? a : b);
    const options = (side: string) => taxes.filter((v) => v.side === side && v.scope !== 'services' && live(v, today));
    const defaults = (side: string) =>
        options(side)
            .filter((v) => creating && v.preferred && live(v, today))
            .map((v) => v.id);
    const [p, set] = useState<Profile>(
        profile ?? {
            sale: '',
            purchase: '',
            code: '',
            pack_barcode: '',
            sales: defaults('sale'),
            purchases: defaults('purchase'),
            vendors: [],
        },
    );
    const [tab, choose] = useState(0);
    const update = (change: Partial<Profile>) => set({ ...p, ...change });
    const vendor = (i: number, v: Partial<Vendor>) =>
        update({ vendors: p.vendors.map((r, j) => (i === j ? { ...r, ...v } : r)) });
    const input = (key: 'sale' | 'purchase' | 'code' | 'pack_barcode', caption: string) => (
        <label className="block">
            {caption}
            <input
                data-material={key}
                className={fieldClass}
                maxLength={key === 'sale' || key === 'purchase' ? 1000 : 80}
                value={p[key] ?? ''}
                onChange={(e) => update({ [key]: e.target.value })}
            />
        </label>
    );
    return (
        <section className={`${subtleCardClass} space-y-4 text-sm`}>
            <input type="hidden" name="profile" value={JSON.stringify({ ...p, pack_barcode: p.pack_barcode ?? '' })} />
            {input('pack_barcode', t('باركود العبوة (اختياري)', 'Pack barcode (optional)'))}
            <div className="flex flex-wrap gap-2 border-b border-divider">
                {[t('المبيعات', 'Sales'), t('المشتريات', 'Purchases'), t('الموردون', 'Suppliers')].map((s, i) => (
                    <button
                        key={s}
                        type="button"
                        aria-pressed={i === tab}
                        onClick={() => choose(i)}
                        className={`px-3 py-2 ${i === tab ? 'border-b-2 border-ink font-bold' : 'text-muted'}`}
                    >
                        {s}
                    </button>
                ))}
            </div>
            {tab === 0 ? (
                <>
                    {input('sale', t('وصف المبيعات', 'Sales description'))}
                    <TaxPicker
                        title={t('ضرائب المبيعات', 'Sales taxes')}
                        taxes={options('sale')}
                        ids={p.sales}
                        change={(sales) => update({ sales })}
                    />
                </>
            ) : tab === 1 ? (
                <>
                    {input('code', t('كود المشتريات', 'Purchase code'))}
                    {input('purchase', t('وصف المشتريات', 'Purchase description'))}
                    <TaxPicker
                        title={t('ضرائب المشتريات', 'Purchase taxes')}
                        taxes={options('purchase')}
                        ids={p.purchases}
                        change={(purchases) => update({ purchases })}
                    />
                </>
            ) : (
                <>
                    {p.vendors.map((v, i) => (
                        <div key={i} className="grid items-end gap-2 sm:grid-cols-2">
                            <label>
                                {t('المورد', 'Supplier')}
                                <select
                                    className={fieldClass}
                                    value={v.vendor}
                                    onChange={(e) => vendor(i, { vendor: Number(e.target.value) })}
                                >
                                    {vendors.map(([id, name]) => (
                                        <option key={id} value={id}>
                                            {name}
                                        </option>
                                    ))}
                                </select>
                            </label>
                            <label>
                                {t('كود المورد للمادة', 'Vendor item code')}
                                <input
                                    required
                                    className={fieldClass}
                                    value={v.code}
                                    onChange={(e) => vendor(i, { code: e.target.value })}
                                />
                            </label>
                            <label>
                                {t('وصف المورد', 'Vendor description')}
                                <input
                                    className={fieldClass}
                                    value={v.description}
                                    onChange={(e) => vendor(i, { description: e.target.value })}
                                />
                            </label>
                            <button
                                type="button"
                                className="p-3 text-red-700"
                                onClick={() => update({ vendors: p.vendors.filter((_, j) => j !== i) })}
                            >
                                {t('إزالة', 'Remove')}
                            </button>
                        </div>
                    ))}
                    <button
                        type="button"
                        className="underline"
                        disabled={vendors.length === p.vendors.length}
                        onClick={() =>
                            update({
                                vendors: [
                                    ...p.vendors,
                                    {
                                        vendor:
                                            vendors.find(([id]) => !p.vendors.some((v) => v.vendor === id))?.[0] ?? 0,
                                        code: '',
                                        description: '',
                                    },
                                ],
                            })
                        }
                    >
                        {vendors.length
                            ? t('＋ إضافة كود مورد', '＋ Add supplier code')
                            : t('أضف مورّدًا في الجهات أولًا', 'Add a supplier in Entities first')}
                    </button>
                </>
            )}
            {!!errors.profile && (
                <p role="alert" className="text-red-700">
                    {String(errors.profile)}
                </p>
            )}
        </section>
    );
}
