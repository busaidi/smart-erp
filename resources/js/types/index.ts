export type Locale = 'ar' | 'en';

export interface User {
    role: string;
    disabled: boolean;
    id: number;
    name: string;
    email: string;
    email_verified_at: string | null;
    created_at: string;
    updated_at: string;
}

export interface SharedProps {
    permissions: string[];
    name: string;
    locale: Locale;
    status: string | null;
    auth: {
        user: User | null;
    };
    [key: string]: unknown;
}
