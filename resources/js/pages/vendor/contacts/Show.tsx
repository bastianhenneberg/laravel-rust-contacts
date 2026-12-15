import { Link, useForm, usePage } from '@inertiajs/react';
import { type ReactNode, useState } from 'react';

import { Alert, AlertDescription, AlertTitle } from '@/components/ui/alert';
import { Badge } from '@/components/ui/badge';
import { Button } from '@/components/ui/button';
import {
    Dialog,
    DialogContent,
    DialogDescription,
    DialogFooter,
    DialogHeader,
    DialogTitle,
} from '@/components/ui/dialog';
import { Field, FieldError, FieldLabel } from '@/components/ui/field';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import {
    type ContactsAddress,
    type ContactsBlockReason,
    type ContactsEmailBlock,
    type ContactsExports,
    type PageProps,
} from '@/wayfinder/pages';

import {
    birthdayText,
    ConfirmDialog,
    countryName,
    isWebPage,
    PageHeader,
    Section,
    StaleNotice,
} from '../../../vendor/contacts/frame';
import { useTranslation } from '../../../vendor/contacts/i18n';

export default function Show({
    contact,
    email_blocks,
    contact_links,
    possible_duplicates,
    edit,
    destroy,
    merge,
    export: exports,
    email_blocks_action,
    index,
}: PageProps<'vendor/contacts/Show'>) {
    const { t, locale } = useTranslation();
    const page = usePage<{ errors?: Record<string, string> }>();
    const errors = page.props.errors ?? {};
    const isPerson = contact.kind === 'individual';

    return (
        <div className="grid gap-8">
            <PageHeader
                title={contact.display_name}
                description={
                    <span className="flex flex-wrap items-center gap-2">
                        <Badge variant="outline">{t(`contacts.kinds.${contact.kind}`)}</Badge>
                        {contact.job_title && <span className="wrap-anywhere">{contact.job_title}</span>}
                        <Link href={index} className="underline-offset-4 hover:underline">
                            {t('contacts.show.back')}
                        </Link>
                    </span>
                }
                actions={
                    <>
                        {edit && (
                            <Button asChild>
                                <Link href={edit}>{t('contacts.show.edit')}</Link>
                            </Button>
                        )}
                        {merge && (
                            <Button variant="outline" asChild>
                                <Link href={merge}>{t('contacts.show.merge')}</Link>
                            </Button>
                        )}
                        {exports && <ExportButton exports={exports} />}
                        {destroy && (
                            <DeleteButton action={destroy} name={contact.display_name} version={contact.version} />
                        )}
                    </>
                }
            />

            <StaleNotice message={errors.version} reload={page.url} />

            {(errors.id ?? errors.format) && (
                <Alert variant="destructive">
                    <AlertTitle>{t('contacts.export.refused')}</AlertTitle>
                    <AlertDescription>{errors.id ?? errors.format}</AlertDescription>
                </Alert>
            )}

            {possible_duplicates.length > 0 && (
                <Alert>
                    <AlertTitle>{t('contacts.duplicates.title')}</AlertTitle>
                    <AlertDescription>
                        <p>{t('contacts.duplicates.description')}</p>
                        <ul className="mt-2 grid gap-1">
                            {possible_duplicates.map((duplicate) => (
                                <li key={`${duplicate.id}-${duplicate.shares}`} className="flex flex-wrap gap-x-3">
                                    <Link href={duplicate.href} className="font-medium underline underline-offset-4">
                                        <bdi>{duplicate.display_name}</bdi>
                                    </Link>
                                    <span>{t('contacts.duplicates.shares', { value: duplicate.shares })}</span>
                                    {duplicate.merge && (
                                        <Link href={duplicate.merge} className="underline underline-offset-4">
                                            {t('contacts.duplicates.merge')}
                                        </Link>
                                    )}
                                </li>
                            ))}
                        </ul>
                    </AlertDescription>
                </Alert>
            )}

            {contact_links.length > 0 && (
                <Section title={t('contacts.show.links')}>
                    <div className="flex flex-wrap gap-2">
                        {contact_links.map((link) => (
                            <Badge key={link.href} variant="secondary" asChild>
                                <Link href={link.href}>{link.label}</Link>
                            </Badge>
                        ))}
                    </div>
                </Section>
            )}

            <div className="grid gap-8 md:grid-cols-2">
                <Section title={t('contacts.show.emails')}>
                    <List
                        items={contact.emails.map((email, at) => {
                            const block = email_blocks.find((blocked) => blocked.address === email.address);
                            return {
                                key: String(at),
                                kind: t(`contacts.email_kinds.${email.kind}`),
                                value: (
                                    <span className="flex flex-wrap items-center gap-2">
                                        <a
                                            href={`mailto:${email.address}`}
                                            className="wrap-anywhere underline-offset-4 hover:underline"
                                            aria-label={t('contacts.show.write', { address: email.address })}
                                        >
                                            {email.address}
                                        </a>
                                        {block && <Blocked block={block} />}
                                        {email_blocks_action &&
                                            (block ? (
                                                <UnblockButton action={email_blocks_action} address={email.address} />
                                            ) : (
                                                <BlockButton action={email_blocks_action} address={email.address} />
                                            ))}
                                    </span>
                                ),
                            };
                        })}
                    />
                </Section>
                <Section title={t('contacts.show.phones')}>
                    <List
                        items={contact.phones.map((phone, at) => ({
                            key: String(at),
                            kind: t(`contacts.phone_kinds.${phone.kind}`),
                            value: (
                                <a
                                    href={phone.uri}
                                    className="whitespace-nowrap underline-offset-4 hover:underline"
                                    aria-label={t('contacts.show.call', { number: phone.display })}
                                >
                                    {phone.display}
                                </a>
                            ),
                        }))}
                    />
                </Section>
                <Section title={t('contacts.show.urls')}>
                    <List
                        items={contact.urls.map((url, at) => ({
                            key: String(at),
                            kind: at === 0 ? t('contacts.show.website') : '',
                            value: isWebPage(url) ? (
                                <a
                                    href={url}
                                    target="_blank"
                                    rel="noopener noreferrer nofollow"
                                    className="wrap-anywhere underline-offset-4 hover:underline"
                                >
                                    {url}
                                </a>
                            ) : (
                                <span className="wrap-anywhere">{url}</span>
                            ),
                        }))}
                    />
                </Section>
                {isPerson && (
                    <Section title={t('contacts.show.person')}>
                        <List
                            items={[
                                ...(contact.birthday
                                    ? [
                                          {
                                              key: 'birthday',
                                              kind: t('contacts.show.birthday'),
                                              value: birthdayText(locale, contact.birthday),
                                          },
                                      ]
                                    : []),
                                ...(contact.job_title
                                    ? [
                                          {
                                              key: 'job_title',
                                              kind: t('contacts.show.job_title'),
                                              value: contact.job_title,
                                          },
                                      ]
                                    : []),
                            ]}
                        />
                    </Section>
                )}
                <Section title={t('contacts.show.addresses')}>
                    <List
                        items={contact.addresses.map((address, at) => ({
                            key: String(at),
                            kind: address.label ?? t(`contacts.address_kinds.${address.kind}`),
                            value: <PostalAddress address={address} country={countryName(locale, address.country)} />,
                        }))}
                    />
                </Section>
                <Section title={isPerson ? t('contacts.show.organizations') : t('contacts.show.people')}>
                    <List
                        items={contact.affiliations.map((place) => ({
                            key: String(place.id),
                            kind: place.function ?? '',
                            value: (
                                <Link href={place.href} className="underline-offset-4 hover:underline">
                                    <bdi>{place.display_name}</bdi>
                                </Link>
                            ),
                        }))}
                    />
                    {contact.affiliation_count > contact.affiliations.length && (
                        <p className="text-sm text-muted-foreground">
                            {t('contacts.show.more_people', {
                                shown: contact.affiliations.length,
                                count: contact.affiliation_count,
                            })}
                        </p>
                    )}
                </Section>
            </div>

            {contact.note && (
                <Section title={t('contacts.show.note')}>
                    <p className="text-sm whitespace-pre-line wrap-anywhere">{contact.note}</p>
                </Section>
            )}
        </div>
    );
}

/** Entries of a contact, each with what it is for. */
function Blocked({ block }: { block: ContactsEmailBlock }) {
    const { t, locale } = useTranslation();
    const since = new Intl.DateTimeFormat(locale, { dateStyle: 'medium' }).format(new Date(block.since));

    return (
        <Badge variant="destructive" className="h-auto whitespace-normal">
            {t('contacts.show.blocked', { reason: t(`contacts.block_reasons.${block.reason}`), since })}
        </Badge>
    );
}

const BLOCK_REASONS: ContactsBlockReason[] = ['complaint', 'bounce', 'sending_failure', 'other'];

/** Blocks mail to `address`, with the reason the reader picks. */
function BlockButton({ action, address }: { action: string; address: string }) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const form = useForm<{ address: string; reason: ContactsBlockReason }>({ address, reason: 'complaint' });
    const reasonId = `block-reason-${address}`;

    return (
        <>
            <Button
                size="sm"
                variant="outline"
                onClick={() => setOpen(true)}
                aria-label={t('contacts.block.open', { address })}
            >
                {t('contacts.block.button')}
            </Button>
            <Dialog open={open} onOpenChange={setOpen}>
                <DialogContent>
                    <form
                        className="grid gap-4"
                        onSubmit={(event) => {
                            event.preventDefault();
                            event.stopPropagation();
                            form.post(action, { preserveScroll: true, onSuccess: () => setOpen(false) });
                        }}
                    >
                        <DialogHeader>
                            <DialogTitle>{t('contacts.block.title', { address })}</DialogTitle>
                            <DialogDescription>{t('contacts.block.description')}</DialogDescription>
                        </DialogHeader>
                        <Field data-invalid={form.errors.reason ? true : undefined}>
                            <FieldLabel htmlFor={reasonId}>{t('contacts.block.reason')}</FieldLabel>
                            <Select
                                value={form.data.reason}
                                onValueChange={(reason) => form.setData('reason', reason as ContactsBlockReason)}
                            >
                                <SelectTrigger id={reasonId} className="w-full">
                                    <SelectValue />
                                </SelectTrigger>
                                <SelectContent>
                                    {BLOCK_REASONS.map((reason) => (
                                        <SelectItem key={reason} value={reason}>
                                            {t(`contacts.block_reasons.${reason}`)}
                                        </SelectItem>
                                    ))}
                                </SelectContent>
                            </Select>
                            <FieldError>{form.errors.reason ?? form.errors.address}</FieldError>
                        </Field>
                        <DialogFooter>
                            <Button type="button" variant="outline" onClick={() => setOpen(false)}>
                                {t('contacts.cancel')}
                            </Button>
                            <Button type="submit" variant="destructive" disabled={form.processing}>
                                {t('contacts.block.confirm')}
                            </Button>
                        </DialogFooter>
                    </form>
                </DialogContent>
            </Dialog>
        </>
    );
}

/** Lifts the block of `address`, after asking. */
function UnblockButton({ action, address }: { action: string; address: string }) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const form = useForm({ address });

    return (
        <>
            <Button
                size="sm"
                variant="outline"
                onClick={() => setOpen(true)}
                aria-label={t('contacts.unblock.open', { address })}
            >
                {t('contacts.unblock.button')}
            </Button>
            <ConfirmDialog
                open={open}
                title={t('contacts.unblock.title', { address })}
                description={form.errors.address ?? t('contacts.unblock.description')}
                confirm={t('contacts.unblock.confirm')}
                processing={form.processing}
                onCancel={() => setOpen(false)}
                onConfirm={() => form.delete(action, { preserveScroll: true, onSuccess: () => setOpen(false) })}
            />
        </>
    );
}

function List({ items }: { items: { key: string; kind: string; value: ReactNode }[] }) {
    const { t } = useTranslation();

    if (items.length === 0) {
        return <p className="text-sm text-muted-foreground">{t('contacts.none')}</p>;
    }

    return (
        <dl className="grid gap-3 rounded-lg border bg-card p-4 text-card-foreground sm:grid-cols-[auto_minmax(0,1fr)] sm:gap-x-6">
            {items.map((item) => (
                <div key={item.key} className="contents">
                    <dt className="text-sm text-muted-foreground">{item.kind}</dt>
                    <dd className="text-sm">{item.value}</dd>
                </div>
            ))}
        </dl>
    );
}

function PostalAddress({ address, country }: { address: ContactsAddress; country: string }) {
    const lines = [
        address.street,
        address.extended,
        [address.postal_code, address.locality].filter(Boolean).join(' '),
        address.region,
        country,
    ].filter(Boolean);

    return (
        <address className="not-italic">
            {lines.map((line, at) => (
                <span key={at} className="block">
                    {line}
                </span>
            ))}
        </address>
    );
}

function DeleteButton({ action, name, version }: { action: string; name: string; version: number }) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);
    const form = useForm({ version });

    return (
        <>
            <Button variant="destructive" onClick={() => setOpen(true)}>
                {t('contacts.show.delete')}
            </Button>
            <ConfirmDialog
                open={open}
                title={t('contacts.delete.title', { name })}
                description={t('contacts.delete.description')}
                confirm={t('contacts.delete.confirm')}
                processing={form.processing}
                onCancel={() => setOpen(false)}
                onConfirm={() => form.delete(action, { onFinish: () => setOpen(false) })}
            />
        </>
    );
}

/**
 * The contact as a file, in the format the reader picks. A plain link: the browser saves what the server names an
 * attachment, and nothing of the contact lands in its cache.
 */
function ExportButton({ exports }: { exports: ContactsExports }) {
    const { t } = useTranslation();
    const [open, setOpen] = useState(false);

    return (
        <>
            <Button variant="outline" onClick={() => setOpen(true)}>
                {t('contacts.show.export')}
            </Button>
            <Dialog open={open} onOpenChange={setOpen}>
                <DialogContent>
                    <DialogHeader>
                        <DialogTitle>{t('contacts.export.title')}</DialogTitle>
                        <DialogDescription>{t('contacts.export.description')}</DialogDescription>
                    </DialogHeader>
                    <DialogFooter>
                        <Button variant="outline" asChild>
                            <a href={exports.jscontact} onClick={() => setOpen(false)}>
                                {t('contacts.export.jscontact')}
                            </a>
                        </Button>
                        <Button asChild>
                            <a href={exports.vcard} onClick={() => setOpen(false)}>
                                {t('contacts.export.vcard')}
                            </a>
                        </Button>
                    </DialogFooter>
                </DialogContent>
            </Dialog>
        </>
    );
}
