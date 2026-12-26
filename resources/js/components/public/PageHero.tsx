import type { ReactNode } from 'react';
import { RustArtwork } from '../RustArtwork';

interface Props {
    eyebrow: string;
    title: ReactNode;
    description: string;
    children?: ReactNode;
}

export default function PageHero({ eyebrow, title, description, children }: Props) {
    return (
        <section className="page-container mt-8 sm:mt-12">
            <div className="group flex flex-col-reverse overflow-hidden rounded-lg border border-line bg-surface shadow-panel md:flex-row">
                <div className="min-w-0 flex-1 p-6 sm:p-10 lg:px-14">
                    <p className="mb-4 text-[13px] font-medium text-muted">{eyebrow}</p>
                    <h1 className="text-2xl leading-snug font-semibold tracking-tight sm:text-3xl">{title}</h1>
                    <p className="mt-3 max-w-lg text-sm leading-7 text-body">{description}</p>
                    {children && <div className="mt-6 flex flex-wrap items-center gap-3">{children}</div>}
                </div>
                <div className="relative h-36 overflow-hidden md:h-auto md:w-[40%]" aria-hidden="true">
                    <RustArtwork />
                </div>
            </div>
        </section>
    );
}
