import type { ReactNode } from 'react';

export type StatTone = 'orange' | 'emerald' | 'amber' | 'sky' | 'violet' | 'neutral';

const tones: Record<StatTone, string> = {
    orange: 'text-ink',
    emerald: 'text-muted',
    amber: 'text-muted',
    sky: 'text-muted',
    violet: 'text-muted',
    neutral: 'text-muted',
};

interface Props {
    label: string;
    value: ReactNode;
    hint?: ReactNode;
    icon?: ReactNode;
    tone?: StatTone;
}

export function StatGrid({ children }: { children: ReactNode }) {
    return (
        <div className="flex flex-wrap gap-px overflow-hidden rounded-lg border border-line bg-divider shadow-panel [&>*]:min-w-0 [&>*]:grow [&>*]:basis-[calc(50%-1px)] [&>a]:focus-visible:-outline-offset-2 lg:[&>*]:basis-[calc(25%-1px)]">
            {children}
        </div>
    );
}

export default function StatCard({ label, value, hint, icon, tone = 'orange' }: Props) {
    return (
        <div className="min-w-0 bg-surface p-3 wrap-anywhere transition-colors sm:p-5 in-[a]:h-full in-[a:hover]:bg-soft">
            <div className="flex items-center justify-between gap-1.5">
                <p className="text-[13px] font-medium text-muted">{label}</p>
                {icon && (
                    <span
                        className={`hidden size-6 shrink-0 sm:flex items-center justify-center rounded-md ${tones[tone]}`}
                    >
                        {icon}
                    </span>
                )}
            </div>
            <p className="mt-1.5 text-lg leading-snug font-medium tracking-tight text-ink tabular-nums sm:text-[22px]">
                {value}
            </p>
            {hint && <p className="mt-1 text-xs leading-5 text-muted">{hint}</p>}
        </div>
    );
}
