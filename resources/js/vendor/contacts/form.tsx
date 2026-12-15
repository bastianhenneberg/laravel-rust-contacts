import { Link, useForm, usePage } from '@inertiajs/react';
import { type FormEvent, type ReactNode, useId, useState } from 'react';

import { Button } from '@/components/ui/button';
import { Field, FieldDescription, FieldError, FieldLabel } from '@/components/ui/field';
import { Input } from '@/components/ui/input';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '@/components/ui/select';
import { Textarea } from '@/components/ui/textarea';
import {
    type ContactsAddressKind,
    type ContactsChoices,
    type ContactsEmailKind,
    type ContactsFields,
    type ContactsKind,
    type ContactsPhoneKind,
} from '@/wayfinder/pages';

import { birthdayParts, countryName, FormFooter, FormSection, StaleNotice } from './frame';
import { type MessageKey, useTranslation } from './i18n';

const KINDS: ContactsKind[] = ['individual', 'org'];
const EMAIL_KINDS: ContactsEmailKind[] = ['work', 'home', 'other'];
const PHONE_KINDS: ContactsPhoneKind[] = ['work', 'mobile', 'home', 'fax', 'other'];
const ADDRESS_KINDS: ContactsAddressKind[] = ['main', 'billing', 'delivery', 'other'];

interface WrittenAddress {
    kind: ContactsAddressKind;
    label: string;
    street: string;
    extended: string;
    postal_code: string;
    locality: string;
    region: string;
    country: string;
}

/**
 * The contact as the form holds it: what `WrittenContact` reads, with the version a change is made on. The birthday
 * is held in its parts beside it, and joined into one value when the form is sent.
 */
interface Written {
    version?: number;
    kind: ContactsKind;
    given_name: string;
    family_name: string;
    name: string;
    job_title: string;
    emails: { address: string; kind: ContactsEmailKind }[];
    phones: { number: string; kind: ContactsPhoneKind }[];
    urls: { url: string }[];
    addresses: WrittenAddress[];
    note: string;
}

/**
 * The birthday the form's parts make, as the server reads it: `1985-04-12`, `--04-12` without the year, or nothing
 * when all are empty. A part left out makes a value the server refuses, so the reader hears what is missing.
 */
type BirthdayParts = ReturnType<typeof birthdayParts>;

function birthdayOf({ day, month, year }: BirthdayParts): string {
    if (!day && !month && !year) {
        return '';
    }
    const two = (part: string) => part.trim().padStart(2, '0');
    // The year as typed: 85 is no year of a birthday, and the server asks for four digits instead of taking it as 0085.
    return `${year.trim() || '-'}-${two(month)}-${two(day)}`;
}

function written(contact: ContactsFields | null, version: number | undefined): Written {
    return {
        ...(version === undefined ? {} : { version }),
        kind: contact?.kind ?? 'individual',
        given_name: contact?.given_name ?? '',
        family_name: contact?.family_name ?? '',
        name: contact?.name ?? '',
        job_title: contact?.job_title ?? '',
        emails: contact?.emails.map(({ address, kind }) => ({ address, kind })) ?? [],
        phones: contact?.phones.map(({ display, kind }) => ({ number: display, kind })) ?? [],
        urls: contact?.urls.map((url) => ({ url })) ?? [],
        addresses:
            contact?.addresses.map((address) => ({
                kind: address.kind,
                label: address.label ?? '',
                street: address.street,
                extended: address.extended ?? '',
                postal_code: address.postal_code ?? '',
                locality: address.locality,
                region: address.region ?? '',
                country: address.country,
            })) ?? [],
        note: contact?.note ?? '',
    };
}

/** The form of a contact: a new one when `contact` is none, else the contact at `version`. */
export function ContactForm({
    contact,
    version,
    kindLocked = false,
    choices,
    action,
    cancel,
}: {
    contact: ContactsFields | null;
    version?: number;
    kindLocked?: boolean;
    choices: ContactsChoices;
    action: string;
    cancel: string;
}) {
    const { t, locale } = useTranslation();
    const form = useForm<Written>(written(contact, version));
    const [birthday, setBirthday] = useState<BirthdayParts>(birthdayParts(contact?.birthday ?? null));
    const { data, setData, processing } = form;
    const errors = form.errors as Record<string, string | undefined>;
    const isPerson = data.kind === 'individual';
    const id = useId();
    const page = usePage();

    function submit(event: FormEvent) {
        event.preventDefault();
        // The names of the other kind go empty, so a contact whose kind changed doesn't keep them; only a person has a
        // birthday and a job title.
        form.transform((written) => {
            const sent = { ...written, urls: written.urls.map(({ url }) => url) };
            return written.kind === 'individual'
                ? { ...sent, name: '', birthday: birthdayOf(birthday) }
                : { ...sent, given_name: '', family_name: '', job_title: '', birthday: '' };
        });
        if (version === undefined) {
            form.post(action, { preserveScroll: true });
        } else {
            form.put(action, { preserveScroll: true });
        }
    }

    function change<K extends 'emails' | 'phones' | 'urls' | 'addresses'>(
        list: K,
        at: number,
        item: Partial<Written[K][number]>,
    ) {
        setData((written) => ({
            ...written,
            [list]: written[list].map((entry, index) => (index === at ? { ...entry, ...item } : entry)),
        }));
    }

    function remove(list: 'emails' | 'phones' | 'urls' | 'addresses', at: number) {
        setData((written) => ({ ...written, [list]: written[list].filter((_, index) => index !== at) }));
    }

    return (
        <form onSubmit={submit} className="grid gap-8" noValidate>
            <StaleNotice message={errors.version} reload={page.url} />

            <FormSection title={t('contacts.form.identity')} description={t('contacts.form.identity_description')}>
                <Field data-invalid={errors.kind ? true : undefined}>
                    <FieldLabel htmlFor={`${id}-kind`}>{t('contacts.form.kind')}</FieldLabel>
                    <Select
                        value={data.kind}
                        onValueChange={(kind) => setData('kind', kind as ContactsKind)}
                        disabled={kindLocked}
                    >
                        <SelectTrigger id={`${id}-kind`} className="w-full sm:w-64" aria-invalid={invalid(errors.kind)}>
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {KINDS.map((kind) => (
                                <SelectItem key={kind} value={kind}>
                                    {t(`contacts.kinds.${kind}`)}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    {kindLocked && <FieldDescription>{t('contacts.form.kind_locked')}</FieldDescription>}
                    <FieldError>{errors.kind}</FieldError>
                </Field>
                {isPerson ? (
                    <div className="grid gap-4 sm:grid-cols-2">
                        <TextField
                            id={`${id}-given-name`}
                            label={t('contacts.form.given_name')}
                            value={data.given_name}
                            onChange={(value) => setData('given_name', value)}
                            error={errors.given_name}
                            autoComplete="given-name"
                        />
                        <TextField
                            id={`${id}-family-name`}
                            label={t('contacts.form.family_name')}
                            value={data.family_name}
                            onChange={(value) => setData('family_name', value)}
                            error={errors.family_name}
                            autoComplete="family-name"
                        />
                    </div>
                ) : (
                    <TextField
                        id={`${id}-name`}
                        label={t('contacts.form.name')}
                        value={data.name}
                        onChange={(value) => setData('name', value)}
                        error={errors.name}
                        autoComplete="organization"
                    />
                )}
            </FormSection>

            {isPerson && (
                <FormSection title={t('contacts.form.person')} description={t('contacts.form.person_description')}>
                    <TextField
                        id={`${id}-job-title`}
                        label={t('contacts.form.job_title')}
                        value={data.job_title}
                        onChange={(value) => setData('job_title', value)}
                        error={errors.job_title}
                        autoComplete="organization-title"
                    />
                    <BirthdayFields
                        id={`${id}-birthday`}
                        birthday={birthday}
                        onChange={(part, value) => setBirthday((parts) => ({ ...parts, [part]: value }))}
                        error={errors.birthday}
                    />
                </FormSection>
            )}

            <FormSection title={t('contacts.form.emails')} description={t('contacts.form.emails_description')}>
                {data.emails.map((email, at) => {
                    const item = t('contacts.form.email', { position: at + 1 });
                    return (
                        <Row key={at} item={item} onRemove={() => remove('emails', at)}>
                            <TextField
                                id={`${id}-email-${at}`}
                                label={item}
                                type="email"
                                value={email.address}
                                onChange={(address) => change('emails', at, { address })}
                                error={errors[`emails.${at}.address`] ?? errors[`emails.${at}`]}
                                autoComplete="email"
                            />
                            <KindField
                                id={`${id}-email-kind-${at}`}
                                kinds={EMAIL_KINDS}
                                words="contacts.email_kinds"
                                of={item}
                                value={email.kind}
                                onChange={(kind) => change('emails', at, { kind })}
                                error={errors[`emails.${at}.kind`]}
                            />
                        </Row>
                    );
                })}
                <FieldError>{errors.emails}</FieldError>
                <AddButton onClick={() => setData('emails', [...data.emails, { address: '', kind: 'work' }])}>
                    {t('contacts.form.add_email')}
                </AddButton>
            </FormSection>

            <FormSection
                title={t('contacts.form.phones')}
                description={t('contacts.form.phones_description', {
                    country: countryName(locale, choices.default_country),
                })}
            >
                {data.phones.map((phone, at) => {
                    const item = t('contacts.form.phone', { position: at + 1 });
                    return (
                        <Row key={at} item={item} onRemove={() => remove('phones', at)}>
                            <TextField
                                id={`${id}-phone-${at}`}
                                label={item}
                                type="tel"
                                value={phone.number}
                                onChange={(number) => change('phones', at, { number })}
                                error={errors[`phones.${at}.number`] ?? errors[`phones.${at}`]}
                                autoComplete="tel"
                            />
                            <KindField
                                id={`${id}-phone-kind-${at}`}
                                kinds={PHONE_KINDS}
                                words="contacts.phone_kinds"
                                of={item}
                                value={phone.kind}
                                onChange={(kind) => change('phones', at, { kind })}
                                error={errors[`phones.${at}.kind`]}
                            />
                        </Row>
                    );
                })}
                <FieldError>{errors.phones}</FieldError>
                <AddButton onClick={() => setData('phones', [...data.phones, { number: '', kind: 'work' }])}>
                    {t('contacts.form.add_phone')}
                </AddButton>
            </FormSection>

            <FormSection title={t('contacts.form.urls')} description={t('contacts.form.urls_description')}>
                {data.urls.map(({ url }, at) => {
                    const item = t('contacts.form.url', { position: at + 1 });
                    return (
                        <Row key={at} item={item} onRemove={() => remove('urls', at)}>
                            <TextField
                                id={`${id}-url-${at}`}
                                label={item}
                                type="url"
                                value={url}
                                onChange={(changed) => change('urls', at, { url: changed })}
                                error={errors[`urls.${at}`]}
                                autoComplete="url"
                            />
                        </Row>
                    );
                })}
                <FieldError>{errors.urls}</FieldError>
                <AddButton onClick={() => setData('urls', [...data.urls, { url: '' }])}>
                    {t('contacts.form.add_url')}
                </AddButton>
            </FormSection>

            <FormSection title={t('contacts.form.addresses')} description={t('contacts.form.addresses_description')}>
                {data.addresses.map((address, at) => (
                    <AddressFields
                        key={at}
                        id={`${id}-address-${at}`}
                        item={t('contacts.form.address', { position: at + 1 })}
                        address={address}
                        countries={choices.countries}
                        errors={(field) => errors[`addresses.${at}.${field}`]}
                        onChange={(changed) => change('addresses', at, changed)}
                        onRemove={() => remove('addresses', at)}
                    />
                ))}
                <FieldError>{errors.addresses}</FieldError>
                <AddButton
                    onClick={() =>
                        setData('addresses', [
                            ...data.addresses,
                            {
                                kind: data.addresses.length === 0 ? 'main' : 'billing',
                                label: '',
                                street: '',
                                extended: '',
                                postal_code: '',
                                locality: '',
                                region: '',
                                country: choices.default_country,
                            },
                        ])
                    }
                >
                    {t('contacts.form.add_address')}
                </AddButton>
            </FormSection>

            <FormSection title={t('contacts.form.note')} description={t('contacts.form.note_description')}>
                <Field data-invalid={errors.note ? true : undefined}>
                    <FieldLabel htmlFor={`${id}-note`}>{t('contacts.form.note')}</FieldLabel>
                    <Textarea
                        id={`${id}-note`}
                        value={data.note}
                        onChange={(event) => setData('note', event.target.value)}
                        rows={5}
                        aria-invalid={invalid(errors.note)}
                    />
                    <FieldError>{errors.note}</FieldError>
                </Field>
            </FormSection>

            <FormFooter>
                <Button variant="outline" asChild>
                    <Link href={cancel}>{t('contacts.cancel')}</Link>
                </Button>
                <Button type="submit" disabled={processing}>
                    {version === undefined ? t('contacts.form.store') : t('contacts.form.save')}
                </Button>
            </FormFooter>
        </form>
    );
}

function invalid(error: string | undefined) {
    return error ? true : undefined;
}

function TextField({
    id,
    label,
    value,
    onChange,
    error,
    type = 'text',
    autoComplete,
}: {
    id: string;
    label: string;
    value: string;
    onChange: (value: string) => void;
    error?: string;
    type?: 'text' | 'email' | 'tel' | 'url';
    autoComplete?: string;
}) {
    return (
        <Field data-invalid={invalid(error)} className="min-w-0">
            <FieldLabel htmlFor={id}>{label}</FieldLabel>
            <Input
                id={id}
                type={type}
                value={value}
                onChange={(event) => onChange(event.target.value)}
                autoComplete={autoComplete}
                aria-invalid={invalid(error)}
            />
            <FieldError>{error}</FieldError>
        </Field>
    );
}

function KindField<K extends string>({
    id,
    kinds,
    words,
    of,
    value,
    onChange,
    error,
}: {
    id: string;
    kinds: K[];
    words: 'contacts.email_kinds' | 'contacts.phone_kinds' | 'contacts.address_kinds';
    /** The entry whose type it is, which names the field for a screen reader. */
    of: string;
    value: K;
    onChange: (kind: K) => void;
    error?: string;
}) {
    const { t } = useTranslation();

    return (
        <Field data-invalid={invalid(error)} className="sm:w-44">
            <FieldLabel htmlFor={id}>{t('contacts.form.type')}</FieldLabel>
            <Select value={value} onValueChange={(kind) => onChange(kind as K)}>
                <SelectTrigger
                    id={id}
                    className="w-full"
                    aria-label={t('contacts.form.type_of', { item: of })}
                    aria-invalid={invalid(error)}
                >
                    <SelectValue />
                </SelectTrigger>
                <SelectContent>
                    {kinds.map((kind) => (
                        <SelectItem key={kind} value={kind}>
                            {t(`${words}.${kind}` as MessageKey)}
                        </SelectItem>
                    ))}
                </SelectContent>
            </Select>
            <FieldError>{error}</FieldError>
        </Field>
    );
}

/** A birthday in three fields: the day, the month by its name, and the year, which may stay empty. */
function BirthdayFields({
    id,
    birthday: { day, month, year },
    onChange,
    error,
}: {
    id: string;
    birthday: BirthdayParts;
    onChange: (part: keyof BirthdayParts, value: string) => void;
    error?: string;
}) {
    const { t, locale } = useTranslation();
    const months = Array.from({ length: 12 }, (_, at) => ({
        value: String(at + 1),
        name: new Intl.DateTimeFormat(locale, { month: 'long', timeZone: 'UTC' }).format(
            new Date(Date.UTC(2000, at, 1)),
        ),
    }));

    return (
        <fieldset className="grid gap-3" data-invalid={invalid(error)}>
            <legend className="mb-3 text-sm font-medium">{t('contacts.form.birthday')}</legend>
            <div className="grid grid-cols-[minmax(0,1fr)_minmax(0,2fr)_minmax(0,1.4fr)] gap-3 sm:grid-cols-[6rem_12rem_7rem]">
                <Field data-invalid={invalid(error)} className="min-w-0">
                    <FieldLabel htmlFor={`${id}-day`}>{t('contacts.form.birthday_day')}</FieldLabel>
                    <Input
                        id={`${id}-day`}
                        inputMode="numeric"
                        maxLength={2}
                        value={day}
                        onChange={(event) => onChange('day', event.target.value)}
                        autoComplete="bday-day"
                        aria-invalid={invalid(error)}
                    />
                </Field>
                <Field data-invalid={invalid(error)} className="min-w-0">
                    <FieldLabel htmlFor={`${id}-month`}>{t('contacts.form.birthday_month')}</FieldLabel>
                    <Select value={month} onValueChange={(chosen) => onChange('month', chosen)}>
                        <SelectTrigger id={`${id}-month`} className="w-full" aria-invalid={invalid(error)}>
                            <SelectValue placeholder={t('contacts.form.birthday_month_none')} />
                        </SelectTrigger>
                        <SelectContent>
                            {months.map(({ value, name }) => (
                                <SelectItem key={value} value={value}>
                                    {name}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                </Field>
                <Field data-invalid={invalid(error)} className="min-w-0">
                    <FieldLabel htmlFor={`${id}-year`}>{t('contacts.form.birthday_year')}</FieldLabel>
                    <Input
                        id={`${id}-year`}
                        inputMode="numeric"
                        maxLength={4}
                        value={year}
                        onChange={(event) => onChange('year', event.target.value)}
                        autoComplete="bday-year"
                        aria-invalid={invalid(error)}
                    />
                </Field>
            </div>
            <FieldDescription>{t('contacts.form.birthday_description')}</FieldDescription>
            <FieldError>{error}</FieldError>
        </fieldset>
    );
}

/** One entry of a list, with the button that removes it. */
function Row({ item, onRemove, children }: { item: string; onRemove: () => void; children: ReactNode }) {
    const { t } = useTranslation();

    return (
        <div className="grid items-end gap-3 sm:grid-cols-[minmax(0,1fr)_auto_auto]">
            {children}
            <Button type="button" variant="outline" onClick={onRemove} aria-label={t('contacts.form.remove', { item })}>
                {t('contacts.form.remove_short')}
            </Button>
        </div>
    );
}

function AddButton({ onClick, children }: { onClick: () => void; children: ReactNode }) {
    return (
        <div>
            <Button type="button" variant="outline" onClick={onClick}>
                {children}
            </Button>
        </div>
    );
}

function AddressFields({
    id,
    item,
    address,
    countries,
    errors,
    onChange,
    onRemove,
}: {
    id: string;
    item: string;
    address: WrittenAddress;
    countries: string[];
    errors: (field: keyof WrittenAddress) => string | undefined;
    onChange: (address: Partial<WrittenAddress>) => void;
    onRemove: () => void;
}) {
    const { t, locale } = useTranslation();
    const named = countries
        .map((code) => ({ code, name: countryName(locale, code) }))
        .sort((one, other) => one.name.localeCompare(other.name, locale));
    const text = (
        field: Exclude<keyof WrittenAddress, 'kind' | 'country'>,
        label: MessageKey,
        autoComplete: string,
    ) => (
        <TextField
            id={`${id}-${field}`}
            label={t(label)}
            value={address[field]}
            onChange={(value) => onChange({ [field]: value })}
            error={errors(field)}
            autoComplete={autoComplete}
        />
    );

    return (
        <fieldset className="grid gap-4 rounded-lg border p-4">
            <legend className="px-1 text-sm font-medium">{item}</legend>
            <div className="grid items-end gap-4 sm:grid-cols-2">
                <KindField
                    id={`${id}-kind`}
                    kinds={ADDRESS_KINDS}
                    words="contacts.address_kinds"
                    of={item}
                    value={address.kind}
                    onChange={(kind) => onChange({ kind })}
                    error={errors('kind')}
                />
                {text('label', 'contacts.form.label', 'off')}
            </div>
            {text('street', 'contacts.form.street', 'address-line1')}
            {text('extended', 'contacts.form.extended', 'address-line2')}
            <div className="grid gap-4 sm:grid-cols-[minmax(0,1fr)_minmax(0,2fr)]">
                {text('postal_code', 'contacts.form.postal_code', 'postal-code')}
                {text('locality', 'contacts.form.locality', 'address-level2')}
            </div>
            <div className="grid gap-4 sm:grid-cols-2">
                {text('region', 'contacts.form.region', 'address-level1')}
                <Field data-invalid={invalid(errors('country'))} className="min-w-0">
                    <FieldLabel htmlFor={`${id}-country`}>{t('contacts.form.country')}</FieldLabel>
                    <Select value={address.country} onValueChange={(country) => onChange({ country })}>
                        <SelectTrigger
                            id={`${id}-country`}
                            className="w-full"
                            aria-invalid={invalid(errors('country'))}
                        >
                            <SelectValue />
                        </SelectTrigger>
                        <SelectContent>
                            {named.map(({ code, name }) => (
                                <SelectItem key={code} value={code}>
                                    {name}
                                </SelectItem>
                            ))}
                        </SelectContent>
                    </Select>
                    <FieldError>{errors('country')}</FieldError>
                </Field>
            </div>
            <div>
                <Button type="button" variant="outline" onClick={onRemove}>
                    {t('contacts.form.remove', { item })}
                </Button>
            </div>
        </fieldset>
    );
}
