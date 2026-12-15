import { Head, router } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useEffect, useId, useRef } from 'react';

import { Alert, AlertAction, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { FieldDescription, FieldGroup } from '@/components/ui/field';

import { useTranslation } from './i18n';

// The frame of the address book's pages: a header across the full width, form sections with their title and
// explanation on the left and the fields on the right, and the few pieces the pages share.

export function PageHeader({
    title,
    description,
    actions,
}: {
    title: string;
    description?: ReactNode;
    actions?: ReactNode;
}) {
    return (
        <header className="flex flex-wrap items-end justify-between gap-4">
            <Head title={title} />
            <div className="grid min-w-0 gap-1">
                <h1 className="text-xl font-semibold wrap-anywhere">{title}</h1>
                {description && <div className="text-sm text-muted-foreground">{description}</div>}
            </div>
            {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
        </header>
    );
}

export function FormSection({
    title,
    description,
    children,
}: {
    title: string;
    description?: string;
    children: ReactNode;
}) {
    const id = useId();

    return (
        <section
            aria-labelledby={id}
            className="grid gap-x-10 gap-y-4 border-t pt-8 md:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]"
        >
            <div className="grid content-start gap-1">
                <h2 id={id} className="text-base font-medium">
                    {title}
                </h2>
                {description && <FieldDescription>{description}</FieldDescription>}
            </div>
            <FieldGroup>{children}</FieldGroup>
        </section>
    );
}

/** The buttons below a form's last section. */
export function FormFooter({ children }: { children: ReactNode }) {
    return <div className="flex flex-wrap items-center justify-end gap-3 border-t pt-6">{children}</div>;
}

/** A part of a page below its header, with a title. */
export function Section({ title, children }: { title: string; children: ReactNode }) {
    const id = useId();

    return (
        <section aria-labelledby={id} className="grid content-start gap-3">
            <h2 id={id} className="text-base font-medium">
                {title}
            </h2>
            {children}
        </section>
    );
}

/**
 * Says that someone else changed the contact since the page was read, and loads it as it is now. The pages send with
 * their scroll kept, and the button that sent sits far below, so the notice brings itself into view and takes the focus.
 */
export function StaleNotice({ message, reload }: { message?: string; reload: string }) {
    const { t } = useTranslation();
    const notice = useRef<HTMLDivElement>(null);

    useEffect(() => {
        if (message) {
            notice.current?.scrollIntoView({ block: 'center' });
            notice.current?.focus({ preventScroll: true });
        }
    }, [message]);

    if (!message) {
        return null;
    }

    return (
        <Alert ref={notice} tabIndex={-1} variant="destructive">
            <AlertTitle>{t('contacts.stale.title')}</AlertTitle>
            <AlertDescription>{message}</AlertDescription>
            <AlertAction>
                <Button type="button" variant="outline" onClick={() => router.visit(reload, { preserveState: false })}>
                    {t('contacts.stale.reload')}
                </Button>
            </AlertAction>
        </Alert>
    );
}

// Asks before a change that can't be undone, as a form of its own so Enter confirms. The dialog renders in a portal,
// yet React bubbles its submit along the component tree to any form the dialog sits in, so it stops there. Once
// confirmed it doesn't hand the focus back to the button that opened it: that would scroll away from what the answer
// shows, a notice of a conflict at the top of the page.
export function ConfirmDialog({
    open,
    title,
    description,
    confirm,
    processing,
    onCancel,
    onConfirm,
}: {
    open: boolean;
    title: string;
    description: string;
    confirm: string;
    processing: boolean;
    onCancel: () => void;
    onConfirm: () => void;
}) {
    const { t } = useTranslation();
    const confirmed = useRef(false);

    function submit(event: FormEvent) {
        event.preventDefault();
        event.stopPropagation();
        confirmed.current = true;
        onConfirm();
    }

    function closed(event: Event) {
        if (confirmed.current) {
            event.preventDefault();
        }
        confirmed.current = false;
    }

    return (
        <Dialog open={open} onOpenChange={(isOpen) => !isOpen && !processing && onCancel()}>
            <DialogContent onCloseAutoFocus={closed}>
                <form onSubmit={submit} className="flex flex-col gap-6">
                    <DialogHeader>
                        <DialogTitle>{title}</DialogTitle>
                        <DialogDescription>{description}</DialogDescription>
                    </DialogHeader>
                    <DialogFooter>
                        <Button type="button" variant="outline" onClick={onCancel}>
                            {t('contacts.cancel')}
                        </Button>
                        <Button type="submit" variant="destructive" disabled={processing}>
                            {confirm}
                        </Button>
                    </DialogFooter>
                </form>
            </DialogContent>
        </Dialog>
    );
}

/** A country's name in the reader's language, from its code of ISO 3166-1. */
export function countryName(locale: string, code: string): string {
    try {
        return new Intl.DisplayNames([locale], { type: 'region' }).of(code) ?? code;
    } catch {
        return code;
    }
}

/** A birthday as the server writes it, `1985-04-12` or `--04-12`, as its day, month and year when known. */
export function birthdayParts(birthday: string | null): { day: string; month: string; year: string } {
    const match = /^(\d{4}|-)-(\d{2})-(\d{2})$/.exec(birthday ?? '');
    if (!match) {
        return { day: '', month: '', year: '' };
    }
    return { day: String(Number(match[3])), month: String(Number(match[2])), year: match[1] === '-' ? '' : match[1] };
}

/** A birthday in the reader's language: "12 April 1985", or "12 April" without the year. */
export function birthdayText(locale: string, birthday: string): string {
    const { day, month, year } = birthdayParts(birthday);
    if (!day) {
        return birthday;
    }
    // Without the year, a leap year carries the 29th of February.
    const date = new Date(Date.UTC(year ? Number(year) : 2000, Number(month) - 1, Number(day)));
    if (year) {
        date.setUTCFullYear(Number(year));
    }
    const shown: Intl.DateTimeFormatOptions = year
        ? { dateStyle: 'long', timeZone: 'UTC' }
        : { day: 'numeric', month: 'long', timeZone: 'UTC' };
    return new Intl.DateTimeFormat(locale, shown).format(date);
}

/**
 * Whether a web address is a page a link may lead to. The server sends only `http` and `https` addresses; a page
 * checks again, so that nothing else, such as `javascript:`, ever becomes a link's target.
 */
export function isWebPage(url: string): boolean {
    return /^https?:\/\//i.test(url);
}
