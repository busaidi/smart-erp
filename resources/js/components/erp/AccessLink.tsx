import { Link, usePage } from '@inertiajs/react';
import type { ComponentProps } from 'react';
import type { SharedProps } from '../../types';

export function usePermission(key: string) {
    const { permissions } = usePage<SharedProps>().props;
    return permissions?.includes(key) ?? false;
}

export function LinkForModule({ href, children, ...props }: ComponentProps<typeof Link> & { href: string }) {
    const path = href.split('?')[0];
    const module = path === '/reports/financial' ? 'accounting' : path.split('/')[1];
    const action = path.endsWith('/create') ? 'create' : path.endsWith('/edit') ? 'update' : 'view';
    const allowed = usePermission(`${module}.${action}`);
    if (!allowed) return action === 'view' && path !== '/reports/financial' ? <span>{children}</span> : null;
    return (
        <Link href={href} {...props}>
            {children}
        </Link>
    );
}
