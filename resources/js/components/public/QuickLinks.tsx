import type { ReactNode } from 'react';
import ForwardArrow from '../ForwardArrow';

export default function QuickLinks({ links }: { links: ReactNode[] }) {
    return (
        <ul className="my-5 text-sm font-medium">
            {links.map((link, index) => (
                <li
                    key={index}
                    className="relative flex items-center gap-3 py-2 before:absolute before:inset-y-0 before:start-[6px] before:border-s before:border-line first:before:top-1/2 last:before:bottom-1/2"
                >
                    <span
                        aria-hidden="true"
                        className="relative grid size-3.5 shrink-0 place-items-center rounded-full border border-line bg-canvas ring-4 ring-surface"
                    >
                        <span className="size-1.5 rounded-full bg-line" />
                    </span>
                    <span className="inline-flex items-center gap-1.5 underline underline-offset-4 hover:text-strong">
                        {link}
                        <ForwardArrow className="size-3.5" />
                    </span>
                </li>
            ))}
        </ul>
    );
}
