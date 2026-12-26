import { Link } from '@inertiajs/react';
import type { ReactNode } from 'react';
import ForwardArrow from '../ForwardArrow';

interface Props {
    backHref: string;
    backLabel: string;
    eyebrow?: string;
    title: string;
    description?: string;
    action?: ReactNode;
}

export default function PageHeader({ backHref, backLabel, eyebrow, title, description, action }: Props) {
    return (
        <header className="flex flex-col gap-4 lg:flex-row lg:items-end lg:justify-between">
            <div className="min-w-0 wrap-anywhere">
                <div className="mb-3 flex flex-wrap items-center gap-x-3 gap-y-1 text-[13px] leading-5 text-muted print:hidden">
                    <Link
                        href={backHref}
                        className="inline-flex items-center gap-1.5 underline-offset-4 hover:text-ink hover:underline"
                    >
                        <ForwardArrow className="size-3.5 rotate-180" />
                        {backLabel}
                    </Link>
                    {eyebrow && (
                        <>
                            <span aria-hidden="true" className="h-px w-5 bg-line" />
                            <span className="text-body">{eyebrow}</span>
                        </>
                    )}
                </div>
                <h1 className="text-2xl leading-snug font-semibold tracking-tight text-ink sm:text-[28px]">{title}</h1>
                {description && <p className="mt-1.5 max-w-2xl text-sm leading-6 text-muted">{description}</p>}
            </div>
            {action && <div className="flex flex-wrap items-center gap-2 lg:max-w-[58%] lg:justify-end">{action}</div>}
        </header>
    );
}
