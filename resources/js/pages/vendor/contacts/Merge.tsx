import { Link, router, useForm, usePage } from '@inertiajs/react';
import { type ReactNode, useEffect, useId, useRef, useState } from 'react';

import { Alert, AlertDescription } from '@/components/ui/alert';
import { Button } from '@/components/ui/button';
import { Field, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { type ContactsAddress, type ContactsEmail, type ContactsPhone, type PageProps } from '@/wayfinder/pages';

import {
    birthdayText,
    ConfirmDialog,
    countryName,
    PageHeader,
    Section,
    StaleNotice,
} from '../../../vendor/contacts/frame';
import { useTranslation } from '../../../vendor/contacts/i18n';

export default function Merge({
    contact,
    search,
    candidates,
    from,
    preview,
    swap,
    action,
    back,
}: PageProps<'vendor/contacts/Merge'>) {
    const { t } = useTranslation();
    const page = usePage<{ errors?: Record<string, string> }>();
    const errors = page.props.errors ?? {};

    return (
        <div className="grid gap-8">
            <PageHeader
                title={t('contacts.merge.title', { name: contact.display_name })}
                description={t('contacts.merge.description')}
                actions={
                    <Button variant="outline" asChild>
                        <Link href={back}>{t('contacts.merge.back')}</Link>
                    </Button>
                }
            />

            <StaleNotice message={errors.version} reload={page.url} />
            {errors.from && (
                <Alert variant="destructive">
                    <AlertDescription>{errors.from}</AlertDescription>
                </Alert>
            )}

            <Finder search={search} from={from?.id ?? null}>
                {search.trim() !== '' &&
                    (candidates.length === 0 ? (
                        <p className="text-sm text-muted-foreground">{t('contacts.merge.nothing')}</p>
                    ) : (
                        <ul aria-label={t('contacts.merge.found')} className="grid gap-2">
                            {candidates.map((candidate) => (
                                <li
                                    key={candidate.id}
                                    className="flex flex-wrap items-center justify-between gap-3 rounded-lg border bg-card p-3 text-card-foreground"
                                >
                                    <span className="grid min-w-0">
                                        <bdi className="font-medium wrap-anywhere">{candidate.display_name}</bdi>
                                        <span className="text-sm text-muted-foreground wrap-anywhere">
                                            {[candidate.email, candidate.phone?.display, ...candidate.organizations]
                                                .filter(Boolean)
                                                .join(' · ')}
                                        </span>
                                    </span>
                                    <Button
                                        variant={candidate.id === from?.id ? 'default' : 'outline'}
                                        size="sm"
                                        asChild
                                    >
                                        <Link
                                            href={candidate.choose}
                                            preserveScroll
                                            aria-current={candidate.id === from?.id ? 'true' : undefined}
                                        >
                                            {t('contacts.merge.choose', { name: candidate.display_name })}
                                        </Link>
                                    </Button>
                                </li>
                            ))}
                        </ul>
                    ))}
            </Finder>

            {from && preview && (
                <>
                    <div className="grid gap-6 md:grid-cols-2">
                        <Section title={t('contacts.merge.stays')}>
                            <Summary title={contact.display_name} {...contact} />
                        </Section>
                        <Section title={t('contacts.merge.goes')}>
                            <Summary title={from.display_name} {...from} />
                        </Section>
                    </div>
                    {swap && (
                        <div>
                            <Button variant="outline" asChild>
                                <Link href={swap}>{t('contacts.merge.swap')}</Link>
                            </Button>
                        </div>
                    )}
                    <Section title={t('contacts.merge.result')}>
                        <Summary title={preview.display_name} {...preview} />
                    </Section>
                    <Confirm
                        action={action}
                        stays={contact.display_name}
                        goes={from.display_name}
                        written={{ version: contact.version, from: from.id, from_version: from.version }}
                    />
                </>
            )}
        </div>
    );
}

/** Searches for the other contact as one types, asking the server once the typing pauses. */
function Finder({ search, from, children }: { search: string; from: number | null; children: ReactNode }) {
    const { t } = useTranslation();
    const id = useId();
    const [typed, setTyped] = useState(search);
    const waiting = useRef<ReturnType<typeof setTimeout>>(undefined);

    useEffect(() => () => clearTimeout(waiting.current), []);

    function type(value: string) {
        setTyped(value);
        clearTimeout(waiting.current);
        waiting.current = setTimeout(() => {
            router.get(
                location.pathname,
                { search: value.trim(), ...(from === null ? {} : { from }) },
                { preserveState: true, preserveScroll: true, replace: true },
            );
        }, 300);
    }

    return (
        <div className="grid gap-4">
            <Field className="sm:w-64">
                <FieldLabel htmlFor={id}>{t('contacts.merge.search')}</FieldLabel>
                <Input id={id} type="search" value={typed} onChange={(event) => type(event.target.value)} />
            </Field>
            {children}
        </div>
    );
}

/** What a contact holds, as the merge compares it. */
function Summary({
    title,
    job_title,
    birthday,
    emails,
    phones,
    urls,
    addresses,
    note,
}: {
    title: string;
    job_title: string | null;
    birthday: string | null;
    emails: ContactsEmail[];
    phones: ContactsPhone[];
    urls: string[];
    addresses: ContactsAddress[];
    note: string | null;
}) {
    const { t, locale } = useTranslation();
    const lines = [
        ...(job_title ? [`${t('contacts.show.job_title')}: ${job_title}`] : []),
        ...(birthday ? [`${t('contacts.show.birthday')}: ${birthdayText(locale, birthday)}`] : []),
        ...emails.map((email) => `${email.address} (${t(`contacts.email_kinds.${email.kind}`)})`),
        ...phones.map((phone) => `${phone.display} (${t(`contacts.phone_kinds.${phone.kind}`)})`),
        ...urls,
        ...addresses.map(
            (address) =>
                `${[address.street, address.extended, [address.postal_code, address.locality].filter(Boolean).join(' '), countryName(locale, address.country)].filter(Boolean).join(', ')} (${address.label ?? t(`contacts.address_kinds.${address.kind}`)})`,
        ),
    ];

    return (
        <div className="grid gap-2 rounded-lg border bg-card p-4 text-sm text-card-foreground">
            <bdi className="text-base font-medium wrap-anywhere">{title}</bdi>
            {lines.length > 0 && (
                <ul className="grid gap-1">
                    {lines.map((line, at) => (
                        <li key={at} className="wrap-anywhere">
                            {line}
                        </li>
                    ))}
                </ul>
            )}
            {note && <p className="whitespace-pre-line text-muted-foreground wrap-anywhere">{note}</p>}
        </div>
    );
}

function Confirm({
    action,
    stays,
    goes,
    written,
}: {
    action: string;
    stays: string;
    goes: string;
    written: { version: number; from: number; from_version: number };
}) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const form = useForm(written);

    return (
        <div className="flex justify-end border-t pt-6">
            <Button onClick={() => setOpen(true)}>{t('contacts.merge.confirm')}</Button>
            <ConfirmDialog
                open={open}
                title={t('contacts.merge.dialog_title', { from: goes, into: stays })}
                description={t('contacts.merge.dialog_description', { from: goes, into: stays })}
                confirm={t('contacts.merge.confirm')}
                processing={form.processing}
                onCancel={() => setOpen(false)}
                onConfirm={() => form.post(action, { onFinish: () => setOpen(false) })}
            />
        </div>
    );
}
