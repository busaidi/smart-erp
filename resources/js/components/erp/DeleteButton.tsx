import { router } from '@inertiajs/react';
import { useState } from 'react';

import { TrashIcon } from '../Icons';
import { iconButtonClass } from './styles';
import { usePermission } from './AccessLink';

interface Props {
    action: string;
    label: string;
    confirmMessage?: string;
}

export default function DeleteButton({ action, label, confirmMessage }: Props) {
    const [processing, setProcessing] = useState(false);
    const module = action.split('/')[1];
    const operation = action.includes('/items/') ? 'update' : 'delete';
    if (!usePermission(`${module}.${operation}`)) return null;

    const handleClick = () => {
        if (confirmMessage && !window.confirm(confirmMessage)) {
            return;
        }

        router.delete(action, {
            preserveScroll: true,
            onStart: () => setProcessing(true),
            onFinish: () => setProcessing(false),
        });
    };

    return (
        <button
            type="button"
            onClick={handleClick}
            disabled={processing}
            aria-label={label}
            title={label}
            className={`${iconButtonClass} hover:border-red-200 hover:bg-red-50 hover:text-red-600 focus-visible:ring-red-500/30 disabled:cursor-not-allowed disabled:opacity-50`}
        >
            <TrashIcon className="h-4 w-4" />
        </button>
    );
}
