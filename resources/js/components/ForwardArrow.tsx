import { useLocale } from '../i18n';
import { ArrowLeftIcon, ArrowRightIcon } from './Icons';

interface Props {
    className?: string;
}

export default function ForwardArrow({ className = 'h-4 w-4' }: Props) {
    const locale = useLocale();

    return locale === 'ar' ? <ArrowLeftIcon className={className} /> : <ArrowRightIcon className={className} />;
}
