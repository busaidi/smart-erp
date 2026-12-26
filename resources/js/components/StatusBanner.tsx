import { usePage } from '@inertiajs/react';

import type { SharedProps } from '../types';
import { CheckIcon } from './Icons';

export default function StatusBanner() {
    const { status } = usePage<SharedProps>().props;

    if (typeof status !== 'string' || status === '') {
        return null;
    }

    return (
        <div
            role="status"
            className="mb-6 flex items-start gap-2.5 rounded-md border border-emerald-200 bg-emerald-50 px-4 py-3 text-sm font-semibold text-emerald-800"
        >
            <CheckIcon className="mt-0.5 h-4 w-4 shrink-0" />
            <span>{status}</span>
        </div>
    );
}
