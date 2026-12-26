import type { ReactNode } from 'react';

import { cardClass } from './styles';

interface Props {
    icon: ReactNode;
    title: string;
    description: string;
    action?: ReactNode;
}

export default function EmptyState({ icon, title, description, action }: Props) {
    return (
        <div className={`${cardClass} flex flex-col items-center justify-center px-6 py-14 text-center`}>
            <span className="flex size-10 items-center justify-center rounded-md border border-line bg-canvas text-body">
                {icon}
            </span>
            <h2 className="mt-4 text-base font-semibold text-ink">{title}</h2>
            <p className="mt-1.5 max-w-md text-sm leading-7 text-muted">{description}</p>
            {action && <div className="mt-5">{action}</div>}
        </div>
    );
}
