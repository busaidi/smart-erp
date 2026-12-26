import type { ReactNode } from 'react';
import { RustArtwork } from './RustArtwork';

export default function StarterCard({ children, form = false }: { children: ReactNode; form?: boolean }) {
    return (
        <div
            className={`group flex w-full flex-col-reverse overflow-hidden rounded-lg bg-surface shadow-panel lg:flex-row ${form ? 'max-w-md lg:max-w-4xl' : ''}`}
        >
            <div
                className={`z-10 min-w-0 flex-1 rounded-b-lg border border-line p-6 text-[13px] leading-5 lg:rounded-e-none lg:rounded-s-lg lg:flex lg:flex-col lg:justify-center lg:items-stretch lg:[&>a]:self-start ${form ? 'sm:p-9 lg:px-12' : 'lg:px-20 lg:pt-14 lg:pb-10'}`}
            >
                {children}
            </div>
            <div
                aria-hidden="true"
                className={`relative -mb-px w-full shrink-0 overflow-hidden lg:mb-0 lg:-ms-px lg:aspect-auto ${form ? 'aspect-[3/1] lg:w-[438px]' : 'aspect-[16/10] sm:aspect-[5/2] lg:w-[46%]'}`}
            >
                <RustArtwork />
                <div className="pointer-events-none absolute inset-x-0 bottom-0 z-20 h-14 bg-linear-to-t from-black/35 via-black/10 to-transparent lg:inset-x-auto lg:inset-y-0 lg:start-0 lg:h-auto lg:w-16 lg:bg-linear-to-r rtl:lg:bg-linear-to-l" />
                <div className="pointer-events-none absolute inset-0 z-20 shadow-[inset_0_0_0_1px_rgba(26,26,0,0.16),inset_0_0_32px_rgba(0,0,0,0.28)]" />
            </div>
        </div>
    );
}
